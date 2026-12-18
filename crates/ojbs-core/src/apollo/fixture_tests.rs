//! Official schema fixtures (`research/apollo/fixtures.json`) plus round-trip and malformed
//! input tests for the extended Apollo codec.

use std::collections::BTreeMap;

use super::*;
use serde_json::json;
use serde_json::Value as Json;

const FIXTURES_JSON: &str = include_str!("../../../../research/apollo/fixtures.json");

fn from_hex(text: &str) -> Vec<u8> {
    assert!(text.len() % 2 == 0, "hex string must have even length");
    (0..text.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&text[i..i + 2], 16).unwrap())
        .collect()
}

fn fixtures_doc() -> Json {
    serde_json::from_str(FIXTURES_JSON).expect("fixtures.json is valid JSON")
}

fn fixture(name: &str) -> (Vec<u8>, Vec<u8>, Json) {
    let doc = fixtures_doc();
    let list = doc["fixtures"].as_array().expect("fixtures array");
    let entry = list
        .iter()
        .find(|f| f["name"] == name)
        .unwrap_or_else(|| panic!("fixture {name} present in fixtures.json"));
    let any = from_hex(entry["any_hex"].as_str().expect("any_hex"));
    let body = from_hex(entry["body_hex"].as_str().expect("body_hex"));
    (any, body, entry["proto_json_snake_case"].clone())
}

fn assert_any_round_trip(msg: ApolloAnyMessage) {
    let bytes = encode_any_ext(&msg).expect("encodes");
    let decoded = decode_any_ext(&bytes).expect("decodes");
    assert_eq!(decoded, msg, "round trip mismatch for {}", msg.type_name());
    assert_eq!(decoded.type_name(), msg.type_name());
    assert!(!decoded.summary().is_empty());
    assert_eq!(
        decoded.as_waypoint().is_some(),
        matches!(msg, ApolloAnyMessage::Waypoint(_))
    );
    let reencoded = encode_any_ext(&decoded).expect("re-encodes");
    assert_eq!(reencoded, bytes, "encode(decode(bytes)) must be stable");
}

#[test]
fn fixtures_json_has_the_nine_official_entries() {
    let doc = fixtures_doc();
    let list = doc["fixtures"].as_array().unwrap();
    assert_eq!(list.len(), 9);
    for name in [
        DISPLAY_TYPE,
        DISPLAY_BEACON_BEAM_TYPE,
        DISPLAY_BORDER_TYPE,
        DISPLAY_COOLDOWN_TYPE,
        DISPLAY_NOTIFICATION_TYPE,
        DISPLAY_TITLE_TYPE,
        UPDATE_TEAM_MEMBERS_TYPE,
        OVERRIDE_CONFIGURABLE_SETTINGS_TYPE,
        DISPLAY_SPRAY_TYPE,
    ] {
        let (any, body, _) = fixture(name);
        assert!(!any.is_empty() && !body.is_empty());
        // The type_url inside the Any envelope names exactly this fixture's message.
        let (type_url, _value) = parse_any_envelope(&any).expect("envelope parses");
        assert_eq!(type_url, format!("{TYPE_URL_PREFIX}{name}"));
    }
}

#[test]
fn fixture_display_waypoint_decodes_and_reencodes_exact() {
    let (any, body, json) = fixture(DISPLAY_TYPE);
    let decoded = decode_any_ext(&any).unwrap();
    let ApolloAnyMessage::Waypoint(ApolloMessage::Display(wp)) = &decoded else {
        panic!("expected waypoint display");
    };
    assert_eq!(wp.name, json["name"].as_str().unwrap());
    assert_eq!(wp.name, "Rally");
    assert_eq!(wp.location.world, "world");
    assert_eq!((wp.location.x, wp.location.y, wp.location.z), (120, 64, -340));
    assert_eq!(wp.color, Some(0xffff_5500));
    assert_eq!(json["color"]["color"].as_i64(), Some(-43776));
    assert!(wp.prevent_removal && wp.show_beam && wp.highlight_block && !wp.hidden);
    assert_eq!(wp.highlight_block_line_width, 2.5);
    let style = wp.style.as_ref().unwrap();
    assert!(style.show_text && style.show_icons && style.box_borders && style.text_shadow);
    assert!(style.show_distance && !style.only_show_text_when_looking_near);
    assert_eq!(style.text_icon_scale, 1.5);
    assert_eq!(style.label_scale, 0.75);
    assert_eq!(style.box_padding, 4.0);
    assert_eq!(encode_display(wp), body);
    assert_eq!(encode_any_ext(&decoded).unwrap(), any);
    assert_eq!(decode_any(&any).unwrap(), ApolloMessage::Display(wp.clone()));
}

#[test]
fn fixture_display_beacon_beam_decodes_and_reencodes_exact() {
    let (any, body, json) = fixture(DISPLAY_BEACON_BEAM_TYPE);
    let decoded = decode_any_ext(&any).unwrap();
    assert_eq!(decoded.type_name(), DISPLAY_BEACON_BEAM_TYPE);
    let ApolloAnyMessage::Beam(BeamMessage::Display(beam)) = &decoded else {
        panic!("expected beam display");
    };
    assert_eq!(beam.id, json["id"].as_str().unwrap());
    assert_eq!(beam.id, "spawn-beacon");
    assert_eq!(beam.color, Some(0xff00_ffff));
    assert_eq!(json["color"]["color"].as_i64(), Some(-16711681));
    assert_eq!(
        beam.location,
        Some(BlockLocation {
            world: "world".to_string(),
            x: 0,
            y: 60,
            z: 0,
        })
    );
    assert_eq!(json["location"]["y"].as_i64(), Some(60));
    assert_eq!(encode_display_beacon_beam(beam), body);
    assert_eq!(encode_any_ext(&decoded).unwrap(), any);
    // The legacy waypoint-only entry point still reports non-waypoint types as Unsupported.
    assert_eq!(
        decode_any(&any).unwrap(),
        ApolloMessage::Unsupported(DISPLAY_BEACON_BEAM_TYPE.to_string())
    );
    assert!(decoded.summary().contains("spawn-beacon"));
}

#[test]
fn fixture_display_border_decodes_and_reencodes_exact() {
    let (any, body, json) = fixture(DISPLAY_BORDER_TYPE);
    let decoded = decode_any_ext(&any).unwrap();
    let ApolloAnyMessage::Border(BorderMessage::Display(border)) = &decoded else {
        panic!("expected border display");
    };
    assert_eq!(
        *border,
        DisplayBorder {
            id: "pvp-tagged-spawn".to_string(),
            world: "world".to_string(),
            cancel_entry: true,
            cancel_exit: true,
            can_shrink_or_expand: false,
            color: Some(0xffff_0000),
            bounds: Some(Cuboid2D {
                min_x: -50.0,
                min_z: -50.0,
                max_x: 50.0,
                max_z: 50.0,
            }),
            duration_ticks: 1000,
        }
    );
    assert_eq!(border.id, json["id"].as_str().unwrap());
    assert_eq!(json["color"]["color"].as_i64(), Some(-65536));
    assert_eq!(json["duration_ticks"].as_i64(), Some(1000));
    assert_eq!(json["bounds"]["max_x"].as_f64(), Some(50.0));
    assert_eq!(encode_display_border(border), body);
    assert_eq!(encode_any_ext(&decoded).unwrap(), any);
    assert!(decoded.summary().contains("pvp-tagged-spawn"));
}

#[test]
fn fixture_display_cooldown_decodes_and_reencodes_exact() {
    let (any, body, json) = fixture(DISPLAY_COOLDOWN_TYPE);
    let decoded = decode_any_ext(&any).unwrap();
    let ApolloAnyMessage::Cooldown(CooldownMessage::Display(cooldown)) = &decoded else {
        panic!("expected cooldown display");
    };
    assert_eq!(
        *cooldown,
        DisplayCooldown {
            name: "enderpearl-cooldown".to_string(),
            duration: Some(Duration::from_seconds(15)),
            icon: Some(Icon {
                contents: Some(IconContents::ItemStack(ItemStackIcon {
                    item: Some(ItemStackItem::Name("ENDER_PEARL".to_string())),
                    ..Default::default()
                })),
            }),
            style: None,
        }
    );
    assert_eq!(cooldown.name, json["name"].as_str().unwrap());
    assert_eq!(json["duration"].as_str(), Some("15s"));
    assert_eq!(
        json["icon"]["item_stack"]["item_name"].as_str(),
        Some("ENDER_PEARL")
    );
    assert_eq!(encode_display_cooldown(cooldown), body);
    assert_eq!(encode_any_ext(&decoded).unwrap(), any);
}

#[test]
fn fixture_display_notification_decodes_and_reencodes_exact() {
    let (any, body, json) = fixture(DISPLAY_NOTIFICATION_TYPE);
    let decoded = decode_any_ext(&any).unwrap();
    let ApolloAnyMessage::Notification(NotificationMessage::Display(note)) = &decoded else {
        panic!("expected notification display");
    };
    assert!(note.title.is_empty());
    assert!(note.description.is_empty());
    assert!(note.icon.is_none());
    assert_eq!(
        note.resource_location,
        json["resource_location"].as_str().unwrap()
    );
    assert_eq!(note.resource_location, "textures/items/apple_golden.png");
    assert_eq!(note.display_time, Some(Duration::from_seconds(5)));
    assert_eq!(json["display_time"].as_str(), Some("5s"));
    assert_eq!(
        note.title_adventure_json_lines,
        json["title_adventure_json_lines"].as_str().unwrap()
    );
    assert_eq!(
        note.description_adventure_json_lines,
        json["description_adventure_json_lines"].as_str().unwrap()
    );
    assert_eq!(
        note.title_adventure_json_lines,
        r#"{"color":"green","text":"UHC Announcement"}"#
    );
    assert_eq!(encode_display_notification(note), body);
    assert_eq!(encode_any_ext(&decoded).unwrap(), any);
}

#[test]
fn fixture_display_title_decodes_and_reencodes_exact() {
    let (any, body, json) = fixture(DISPLAY_TITLE_TYPE);
    let decoded = decode_any_ext(&any).unwrap();
    let ApolloAnyMessage::Title(TitleMessage::Display(title)) = &decoded else {
        panic!("expected title display");
    };
    assert_eq!(title.title_type, TitleType::Title as i32);
    assert_eq!(title.title_type, 1);
    assert_eq!(json["title_type"].as_str(), Some("TITLE_TYPE_TITLE"));
    assert!(title.message.is_none());
    assert_eq!(title.scale, 1.0);
    assert_eq!(json["scale"].as_f64(), Some(1.0));
    assert_eq!(
        title.fade_in_time,
        Some(Duration {
            seconds: 1,
            nanos: 500_000_000,
        })
    );
    assert_eq!(
        title.display_time,
        Some(Duration {
            seconds: 0,
            nanos: 250_000_000,
        })
    );
    assert_eq!(
        title.fade_out_time,
        Some(Duration {
            seconds: 0,
            nanos: 300_000_000,
        })
    );
    assert_eq!(title.interpolation_scale, 0.0);
    assert_eq!(title.interpolation_rate, 0.0);
    assert_eq!(
        title.adventure_json_message,
        json["adventure_json_message"].as_str().unwrap()
    );
    assert_eq!(
        title.adventure_json_message,
        r#"{"color":"green","text":"Hello, player!","bold":true}"#
    );
    assert_eq!(encode_display_title(title), body);
    assert_eq!(encode_any_ext(&decoded).unwrap(), any);
    assert!(decoded.summary().contains("title"));
}

#[test]
fn fixture_update_team_members_decodes_and_reencodes_exact() {
    let (any, body, json) = fixture(UPDATE_TEAM_MEMBERS_TYPE);
    let decoded = decode_any_ext(&any).unwrap();
    let ApolloAnyMessage::Team(TeamMessage::Update(update)) = &decoded else {
        panic!("expected team update");
    };
    assert_eq!(update.members.len(), 1);
    let member = &update.members[0];
    let uuid = member.player_uuid.unwrap();
    assert_eq!(
        uuid,
        Uuid {
            high64: 0xf176_27d8_1a97_487b,
            low64: 0,
        }
    );
    // Fixture JSON carries the high 64 bits as an unsigned decimal string.
    assert_eq!(
        uuid.high64.to_string(),
        json["members"][0]["player_uuid"]["high64"].as_str().unwrap()
    );
    assert!(member.player_display_name.is_none());
    assert_eq!(
        member.location,
        Some(Location {
            world: "world".to_string(),
            x: 5.5,
            y: 105.0,
            z: -3.25,
        })
    );
    assert_eq!(json["members"][0]["location"]["x"].as_f64(), Some(5.5));
    assert_eq!(member.marker_color, Some(0xffff_ffff)); // Color.color = -1
    assert_eq!(json["members"][0]["marker_color"]["color"].as_i64(), Some(-1));
    assert_eq!(
        member.adventure_json_player_name,
        json["members"][0]["adventure_json_player_name"]
            .as_str()
            .unwrap()
    );
    assert_eq!(
        member.adventure_json_player_name,
        r#"{"color":"white","text":"Steve"}"#
    );
    assert_eq!(encode_update_team_members(update), body);
    assert_eq!(encode_any_ext(&decoded).unwrap(), any);
}

#[test]
fn fixture_override_configurable_settings_decodes_and_round_trips() {
    let (any, body, json) = fixture(OVERRIDE_CONFIGURABLE_SETTINGS_TYPE);
    let decoded = decode_any_ext(&any).unwrap();
    let ApolloAnyMessage::Configurable(ConfigurableMessage::Override(over)) = &decoded else {
        panic!("expected configurable override");
    };
    assert_eq!(over.configurable_settings.len(), 3);
    assert_eq!(
        json["configurable_settings"][0]["apollo_module"].as_str(),
        Some("beam")
    );
    assert_eq!(
        json["configurable_settings"][1]["apollo_module"].as_str(),
        Some("title")
    );
    assert_eq!(
        json["configurable_settings"][2]["apollo_module"].as_str(),
        Some("server_rule")
    );

    let beam = &over.configurable_settings[0];
    assert_eq!(
        beam.target,
        Some(ConfigurableTarget::ApolloModule("beam".to_string()))
    );
    assert!(beam.enable);
    assert!(beam.properties.is_empty());

    let title = &over.configurable_settings[1];
    assert_eq!(
        title.target,
        Some(ConfigurableTarget::ApolloModule("title".to_string()))
    );
    assert!(title.enable);
    assert_eq!(title.properties.len(), 1);
    assert_eq!(
        title.property("clear-title-on-server-switch"),
        Some(&Value::Bool(false))
    );
    assert_eq!(
        json["configurable_settings"][1]["properties"]["clear-title-on-server-switch"].as_bool(),
        Some(false)
    );

    let server_rule = &over.configurable_settings[2];
    assert_eq!(
        server_rule.target,
        Some(ConfigurableTarget::ApolloModule("server_rule".to_string()))
    );
    assert!(server_rule.enable);
    assert_eq!(server_rule.properties.len(), 5);
    assert_eq!(
        server_rule.property("anti-portal-traps"),
        Some(&Value::Bool(true))
    );
    assert_eq!(
        server_rule.property("competitive-game"),
        Some(&Value::Bool(false))
    );
    assert_eq!(
        server_rule.property("brightness"),
        Some(&Value::Number(50.0))
    );
    assert_eq!(
        server_rule.property("max-chat-length"),
        Some(&Value::Number(256.0))
    );
    assert_eq!(
        json["configurable_settings"][2]["properties"]["max-chat-length"].as_f64(),
        Some(256.0)
    );
    assert_eq!(
        server_rule.property("competitive-commands"),
        Some(&Value::List(ListValue {
            values: vec![
                Value::String("/server".to_string()),
                Value::String("/servers".to_string()),
                Value::String("/hub".to_string()),
            ],
        }))
    );
    assert_eq!(
        server_rule.property("competitive-commands").unwrap().as_list(),
        Some(
            [
                Value::String("/server".to_string()),
                Value::String("/servers".to_string()),
                Value::String("/hub".to_string()),
            ]
            .as_slice()
        )
    );

    // Our encoder emits map entries sorted by key (BTreeMap); the fixture emits them in the
    // generator's insertion order (anti-portal-traps, competitive-commands, competitive-game,
    // brightness, max-chat-length). Entries are identical, so the byte length matches while
    // the entry order differs; decode(encode(msg)) == msg and re-decoding gives the same fields.
    let encoded_body = encode_override_configurable_settings(over);
    assert_eq!(decode_override_configurable_settings(&encoded_body).unwrap(), *over);
    assert_eq!(encoded_body.len(), body.len(), "same map entries, only order differs");
    assert_ne!(encoded_body, body, "fixture map entry order is not sorted by key");

    let reencoded = encode_any_ext(&decoded).unwrap();
    assert_eq!(decode_any_ext(&reencoded).unwrap(), decoded);
    assert_eq!(
        reencoded.len(),
        any.len(),
        "same envelope entries, only property map entry order differs"
    );
    assert_ne!(reencoded, any);
    assert!(decoded.summary().contains("count=3"));
}

#[test]
fn fixture_display_spray_decodes_and_reencodes_exact() {
    let (any, body, json) = fixture(DISPLAY_SPRAY_TYPE);
    let decoded = decode_any_ext(&any).unwrap();
    let ApolloAnyMessage::Cosmetic(CosmeticMessage::DisplaySpray(spray)) = &decoded else {
        panic!("expected display spray");
    };
    assert_eq!(
        *spray,
        DisplaySpray {
            spray_id: 1,
            location: Some(BlockLocation {
                world: "world".to_string(),
                x: 10,
                y: 64,
                z: 20,
            }),
            facing: Direction::Up as i32,
            rotation: 0.0,
            duration: Some(Duration::from_seconds(60)),
        }
    );
    assert_eq!(spray.facing, 2);
    assert_eq!(json["spray_id"].as_i64(), Some(1));
    assert_eq!(json["facing"].as_str(), Some("DIRECTION_UP"));
    assert_eq!(json["duration"].as_str(), Some("60s"));
    assert_eq!(json["location"]["y"].as_i64(), Some(64));
    assert_eq!(encode_display_spray(spray), body);
    assert_eq!(encode_any_ext(&decoded).unwrap(), any);
    assert!(decoded.summary().contains("spray id=1"));
}

// ---------------------------------------------------------------------------------------------
// Wire primitives and well-known types
// ---------------------------------------------------------------------------------------------

#[test]
fn value_variants_keep_explicit_oneof_presence_on_the_wire() {
    assert_eq!(encode_value(&Value::Null), vec![0x08, 0x00]);
    assert_eq!(encode_value(&Value::Bool(false)), vec![0x20, 0x00]);
    assert_eq!(encode_value(&Value::Bool(true)), vec![0x20, 0x01]);
    assert_eq!(encode_value(&Value::String(String::new())), vec![0x1a, 0x00]);
    let mut number = vec![0x11];
    number.extend_from_slice(&50.0f64.to_le_bytes());
    assert_eq!(encode_value(&Value::Number(50.0)), number);
    let mut zero = vec![0x11];
    zero.extend_from_slice(&0.0f64.to_le_bytes());
    assert_eq!(encode_value(&Value::Number(0.0)), zero);
    assert_eq!(encode_value(&Value::List(ListValue::default())), vec![0x32, 0x00]);
    assert_eq!(encode_value(&Value::Struct(Struct::default())), vec![0x2a, 0x00]);

    // Round trip every Value kind, including nested Struct/List.
    let mut fields = BTreeMap::new();
    fields.insert("b".to_string(), Value::Bool(true));
    fields.insert("n".to_string(), Value::Null);
    fields.insert(
        "l".to_string(),
        Value::List(ListValue {
            values: vec![
                Value::Number(-3.5),
                Value::String("x".to_string()),
                Value::Struct(Struct {
                    fields: [("inner".to_string(), Value::Number(1.0))]
                        .into_iter()
                        .collect(),
                }),
            ],
        }),
    );
    for value in [
        Value::Null,
        Value::Number(0.0),
        Value::Number(-3.5),
        Value::String(String::new()),
        Value::String("hello".to_string()),
        Value::Bool(false),
        Value::Bool(true),
        Value::List(ListValue::default()),
        Value::Struct(Struct { fields }),
    ] {
        let bytes = encode_value(&value);
        assert_eq!(decode_value(&bytes).unwrap(), value);
        // decode(encode) == msg and encode(decode) is stable.
        assert_eq!(encode_value(&decode_value(&bytes).unwrap()), bytes);
    }

    // Empty Value message decodes as the default (null).
    assert_eq!(decode_value(&[]).unwrap(), Value::Null);
    // Oneof: the last kind field on the wire wins.
    assert_eq!(
        decode_value(&[0x20, 0x01, 0x1a, 0x01, b'x']).unwrap(),
        Value::String("x".to_string())
    );
    assert_eq!(
        decode_value(&[0x1a, 0x01, b'x', 0x20, 0x01]).unwrap(),
        Value::Bool(true)
    );
    // Accessors.
    assert_eq!(Value::Number(2.5).as_f64(), Some(2.5));
    assert_eq!(Value::Bool(true).as_bool(), Some(true));
    assert_eq!(Value::String("s".into()).as_str(), Some("s"));
    assert!(Value::Null.as_list().is_none());
    assert!(Value::Null.as_struct().is_none());
    assert_eq!(Value::default(), Value::Null);
}

#[test]
fn value_serde_matches_plain_json() {
    let plain = json!({
        "flag": false,
        "count": 50.0,
        "name": "hub",
        "nothing": null,
        "items": ["/server", "/hub", 2.0]
    });
    let value: Value = serde_json::from_value(plain.clone()).unwrap();
    let fields = value.as_struct().expect("JSON object becomes Struct");
    assert_eq!(fields.fields.get("flag"), Some(&Value::Bool(false)));
    assert_eq!(fields.fields.get("count"), Some(&Value::Number(50.0)));
    assert_eq!(
        fields.fields.get("name"),
        Some(&Value::String("hub".to_string()))
    );
    assert_eq!(fields.fields.get("nothing"), Some(&Value::Null));
    let list = fields.fields.get("items").unwrap().as_list().unwrap();
    assert_eq!(list.len(), 3);
    assert_eq!(list[2], Value::Number(2.0));

    // Serializing back yields the same plain JSON shape.
    let back = serde_json::to_value(&value).unwrap();
    assert_eq!(back["flag"], json!(false));
    assert_eq!(back["count"], json!(50.0));
    assert_eq!(back["name"], json!("hub"));
    assert!(back["nothing"].is_null());
    assert_eq!(back["items"][0], json!("/server"));

    // Scalars round trip through serde too.
    for (value, expected) in [
        (Value::Null, json!(null)),
        (Value::Bool(true), json!(true)),
        (Value::Number(-3.25), json!(-3.25)),
        (Value::String("s".into()), json!("s")),
    ] {
        assert_eq!(serde_json::to_value(&value).unwrap(), expected);
        assert_eq!(serde_json::from_value::<Value>(expected).unwrap(), value);
    }
}

#[test]
fn value_map_entry_decoding_last_key_wins_and_encoding_is_sorted() {
    // Build two duplicate map entries for field 4 of ConfigurableSettings.
    let mut entry_one = Vec::new();
    put_string(&mut entry_one, 1, "dup");
    put_message(&mut entry_one, 2, &encode_value(&Value::Number(1.0)));
    let mut entry_two = Vec::new();
    put_string(&mut entry_two, 1, "dup");
    put_message(&mut entry_two, 2, &encode_value(&Value::Number(2.0)));
    let mut body = Vec::new();
    put_message(&mut body, 4, &entry_one);
    put_message(&mut body, 4, &entry_two);
    put_string(&mut body, 2, "mod_setting");
    put_bool(&mut body, 3, true);
    let settings = decode_configurable_settings(&body).unwrap();
    assert_eq!(
        settings.target,
        Some(ConfigurableTarget::ApolloModule("mod_setting".to_string()))
    );
    assert_eq!(settings.properties.len(), 1);
    assert_eq!(settings.properties.get("dup"), Some(&Value::Number(2.0)));

    // Sorted key order on encode.
    let mut props = BTreeMap::new();
    props.insert("b".to_string(), Value::Bool(true));
    props.insert("a".to_string(), Value::Null);
    let settings = ConfigurableSettings {
        target: Some(ConfigurableTarget::LunarClientMod("waypoints".to_string())),
        enable: true,
        properties: props,
    };
    let encoded = encode_configurable_settings(&settings);
    let body = decode_configurable_settings(&encoded).unwrap();
    assert_eq!(body, settings);
    // "a" entry precedes "b" entry on the wire.
    let a_key = b"\x0a\x01a";
    let b_key = b"\x0a\x01b";
    let a_pos = encoded.windows(a_key.len()).position(|w| w == a_key).unwrap();
    let b_pos = encoded.windows(b_key.len()).position(|w| w == b_key).unwrap();
    assert!(a_pos < b_pos, "map entries are emitted sorted by key");
    // Oneof target field 1 (lunar_client_mod) carries "waypoints" in full.
    assert_eq!(
        &encoded[..11],
        &[0x0a, 0x09, b'w', b'a', b'y', b'p', b'o', b'i', b'n', b't', b's']
    );
}

#[test]
fn duration_round_trips_and_matches_fixture_bytes() {
    assert_eq!(
        encode_duration(&Duration::from_seconds(15)),
        vec![0x08, 0x0f]
    );
    // 1.5s from the title fixture: seconds = 1, nanos = 500_000_000.
    assert_eq!(
        encode_duration(&Duration::from_millis(1500)),
        from_hex("08011080cab5ee01")
    );
    // 0.3s from the title fixture: seconds omitted, nanos = 300_000_000.
    assert_eq!(
        decode_duration(&from_hex("1080c6868f01")).unwrap(),
        Duration::from_millis(300)
    );

    for duration in [
        Duration::default(),
        Duration::from_seconds(5),
        Duration::from_millis(1500),
        Duration::from_millis(250),
        Duration::from_millis(300),
        Duration::from_seconds(60),
        Duration {
            seconds: -2,
            nanos: -500_000_000,
        },
        Duration {
            seconds: i64::MIN,
            nanos: i32::MIN,
        },
        Duration {
            seconds: i64::MAX,
            nanos: i32::MAX,
        },
    ] {
        let bytes = encode_duration(&duration);
        assert_eq!(decode_duration(&bytes).unwrap(), duration, "{duration:?}");
        assert_eq!(encode_duration(&decode_duration(&bytes).unwrap()), bytes);
    }
    assert_eq!(Duration::from_millis(1500).as_secs_f64(), 1.5);
    assert_eq!(Duration::from_millis(1500).as_millis(), 1500);
    assert_eq!(Duration::from_nanos(2, 250_000_000).as_millis(), 2250);
    // Negative int64 seconds arrive as a ten-byte sign-extended varint (tag 0x08 + 10 bytes).
    let negative = encode_duration(&Duration {
        seconds: -2,
        nanos: 0,
    });
    assert_eq!(negative.len(), 11);
    assert_eq!(negative[0], 0x08);
    assert_eq!(negative[10], 0x01);
}

#[test]
fn uuid_fixed64_and_location_doubles_match_fixture_bytes() {
    let uuid = Uuid {
        high64: 0xf176_27d8_1a97_487b,
        low64: 0,
    };
    let encoded = encode_uuid(&uuid);
    assert_eq!(
        encoded,
        from_hex("097b48971ad82776f1"),
        "high64 is fixed64 field 1; zero low64 is omitted"
    );
    assert_eq!(decode_uuid(&encoded).unwrap(), uuid);
    assert_eq!(Uuid::from_u128(uuid.to_u128()), uuid);
    let both = Uuid {
        high64: 0x0123_4567_89ab_cdef,
        low64: 0xfedc_ba98_7654_3210,
    };
    let encoded = encode_uuid(&both);
    assert_eq!(encoded.len(), 18);
    assert_eq!(encoded[0], 0x09);
    assert_eq!(encoded[9], 0x11);
    assert_eq!(decode_uuid(&encoded).unwrap(), both);

    let location = Location {
        world: "world".to_string(),
        x: 5.5,
        y: 105.0,
        z: -3.25,
    };
    let encoded = encode_location(&location);
    assert_eq!(
        encoded,
        from_hex("0a05776f726c64110000000000001640190000000000405a40210000000000000ac0")
    );
    assert_eq!(decode_location(&encoded).unwrap(), location);
    assert_eq!(location.dimension(), 0);
    assert_eq!(
        Location {
            world: "world_nether".to_string(),
            ..Default::default()
        }
        .dimension(),
        -1
    );
    assert_eq!(decode_location(&[]).unwrap(), Location::default());
    assert_eq!(encode_location(&Location::default()), Vec::<u8>::new());
}

#[test]
fn component_round_trips_with_packed_decorators_and_nested_children() {
    let component = Component {
        content: "Hello".to_string(),
        color: Some(0xff00_ff00),
        decorators: vec![
            TextDecorator::Bold as i32,
            TextDecorator::Italic as i32,
            99, // unknown enum value survives
        ],
        children: vec![
            Component {
                content: "child".to_string(),
                decorators: vec![TextDecorator::Underlined as i32],
                ..Default::default()
            },
            Component::default(),
        ],
    };
    let encoded = encode_component(&component);
    assert_eq!(decode_component(&encoded).unwrap(), component);
    assert_eq!(encode_component(&decode_component(&encoded).unwrap()), encoded);
    // Decorators are packed: field 3 wire 2, length 3, values 2, 5, 99.
    let packed = [0x1a, 0x03, 0x02, 0x05, 0x63];
    assert!(encoded.windows(packed.len()).any(|w| w == packed));
    // Unpacked repeated enum is accepted too.
    let unpacked = vec![0x18, 0x02, 0x18, 0x05];
    assert_eq!(
        decode_component(&unpacked).unwrap().decorators,
        vec![2, 5]
    );
    // A Component with a zero ARGB colour keeps presence as an empty Color message.
    let zero_color = Component {
        color: Some(0),
        ..Default::default()
    };
    let encoded = encode_component(&zero_color);
    assert_eq!(encoded, vec![0x12, 0x00]);
    assert_eq!(decode_component(&encoded).unwrap(), zero_color);
    assert!(decode_component(&[]).unwrap().decorators.is_empty());
}

#[test]
fn icon_oneof_variants_round_trip() {
    let icons = [
        Icon::default(),
        Icon {
            contents: Some(IconContents::ItemStack(ItemStackIcon {
                item: Some(ItemStackItem::Id(0)), // oneof presence keeps 0
                custom_model_data: 12,
                profile: Some(Profile {
                    id: Some(Uuid {
                        high64: 1,
                        low64: 2,
                    }),
                    texture: "tex".to_string(),
                    signature: "sig".to_string(),
                }),
                custom_model_data_object: Some(CustomModelData {
                    floats: vec![1.5, 0.0, -2.0],
                    flags: vec![true, false, true],
                    strings: vec!["a".to_string(), String::new()],
                    colors: vec![-1, 0, 255],
                }),
                potion: "minecraft:healing".to_string(),
            })),
        },
        Icon {
            contents: Some(IconContents::SimpleResourceLocation(
                SimpleResourceLocationIcon {
                    resource_location: "lunar:logo/logo-64x64.png".to_string(),
                    size: 24,
                },
            )),
        },
        Icon {
            contents: Some(IconContents::AdvancedResourceLocation(
                AdvancedResourceLocationIcon {
                    resource_location: "lunar:textures/a.png".to_string(),
                    width: 16.0,
                    height: 16.0,
                    min_u: 0.0,
                    max_u: 1.0,
                    min_v: 0.25,
                    max_v: 0.75,
                },
            )),
        },
        Icon {
            contents: Some(IconContents::ResourceLocation(ResourceLocationIcon {
                resource_location: "minecraft:textures/items/apple.png".to_string(),
            })),
        },
    ];
    for icon in icons {
        let bytes = encode_icon(&icon);
        let decoded = decode_icon(&bytes).unwrap();
        assert_eq!(decoded, icon);
        assert_eq!(encode_icon(&decoded), bytes);
    }
    // Oneof: the last contents field wins.
    let mut body = Vec::new();
    put_message(&mut body, 2, &encode_simple_resource_location_icon(&SimpleResourceLocationIcon {
        resource_location: "first".to_string(),
        size: 1,
    }));
    put_message(&mut body, 4, &encode_resource_location_icon(&ResourceLocationIcon {
        resource_location: "last".to_string(),
    }));
    assert_eq!(
        decode_icon(&body).unwrap().contents,
        Some(IconContents::ResourceLocation(ResourceLocationIcon {
            resource_location: "last".to_string(),
        }))
    );
    // ItemStackIcon item oneof: id then name -> name wins.
    let mut item = Vec::new();
    put_tag(&mut item, 1, 0);
    put_varint(&mut item, 0);
    put_string(&mut item, 2, "ENDER_PEARL");
    assert_eq!(
        decode_item_stack_icon(&item).unwrap().item,
        Some(ItemStackItem::Name("ENDER_PEARL".to_string()))
    );
}

#[test]
fn custom_model_data_packed_fields_decode_both_packed_and_unpacked() {
    let data = CustomModelData {
        floats: vec![0.5, 0.0, -1.25],
        flags: vec![true, false],
        strings: vec!["a".to_string(), String::new()],
        colors: vec![0xff00_00ffu32 as i32, 0],
    };
    let encoded = encode_custom_model_data(&data);
    assert_eq!(decode_custom_model_data(&encoded).unwrap(), data);
    assert_eq!(&encoded[..9], &[0x0a, 0x0c, 0, 0, 0, 0x3f, 0, 0, 0]); // field 1 packed floats, len 12
    // Unpacked encodings are accepted as well.
    let mut unpacked = Vec::new();
    for value in [0.5f32, 0.0, -1.25] {
        put_tag(&mut unpacked, 1, 5);
        unpacked.extend_from_slice(&value.to_le_bytes());
    }
    put_tag(&mut unpacked, 2, 0);
    put_varint(&mut unpacked, 1);
    put_tag(&mut unpacked, 2, 0);
    put_varint(&mut unpacked, 0);
    put_bytes_field(&mut unpacked, 3, b"a");
    put_bytes_field(&mut unpacked, 3, b"");
    put_tag(&mut unpacked, 4, 0);
    put_varint(&mut unpacked, data.colors[0] as i64 as u64);
    put_tag(&mut unpacked, 4, 0);
    put_varint(&mut unpacked, 0);
    assert_eq!(decode_custom_model_data(&unpacked).unwrap(), data);
}

#[test]
fn staff_mods_encode_packed_and_accept_unpacked() {
    let msg = EnableStaffMods {
        staff_mods: vec![
            StaffMod::Xray as i32,
            StaffMod::Bhop as i32,
            StaffMod::Nametags as i32,
        ],
        enabled_by_default: true,
    };
    assert_eq!(
        (StaffMod::Xray as i32, StaffMod::Bhop as i32, StaffMod::Nametags as i32),
        (1, 2, 3)
    );
    let body = encode_enable_staff_mods(&msg);
    assert_eq!(
        body,
        vec![0x0a, 0x03, 0x01, 0x02, 0x03, 0x10, 0x01],
        "field 1 packed enum, field 2 bool"
    );
    assert_eq!(decode_enable_staff_mods(&body).unwrap(), msg);
    let unpacked = vec![0x08, 0x01, 0x08, 0x02, 0x08, 0x03, 0x10, 0x01];
    assert_eq!(decode_enable_staff_mods(&unpacked).unwrap(), msg);

    let disable = DisableStaffMods {
        staff_mods: vec![2, 3],
    };
    let body = encode_disable_staff_mods(&disable);
    assert_eq!(body, vec![0x0a, 0x02, 0x02, 0x03]);
    assert_eq!(decode_disable_staff_mods(&body).unwrap(), disable);

    // Empty repeated field emits nothing; enabled_by_default=false emits nothing either.
    assert!(encode_enable_staff_mods(&EnableStaffMods::default()).is_empty());
    assert!(decode_enable_staff_mods(&[]).unwrap().staff_mods.is_empty());
    // Unknown enum values and negative int32 values keep their zigzag-free varint bits.
    let odd = EnableStaffMods {
        staff_mods: vec![7, -1, i32::MIN],
        enabled_by_default: false,
    };
    let body = encode_enable_staff_mods(&odd);
    assert_eq!(decode_enable_staff_mods(&body).unwrap(), odd);
}

#[test]
fn cosmetic_messages_round_trip_and_handle_oneofs() {
    let uuid = Uuid {
        high64: 0x1122_3344_5566_7788,
        low64: 0x99aa_bbcc_ddee_ff00,
    };

    // Equip with every CosmeticOptions variant.
    let equip = EquipNpcCosmetics {
        npc_uuid: Some(uuid),
        cosmetics: vec![
            Cosmetic {
                id: 434,
                options: None,
            },
            Cosmetic {
                id: 5095,
                options: Some(CosmeticOptions::Pet(PetOptions {
                    flip_shoulder: true,
                })),
            },
            Cosmetic {
                id: 3,
                options: Some(CosmeticOptions::Cloak(CloakOptions {
                    use_cloth_physics: true,
                })),
            },
            Cosmetic {
                id: 4,
                options: Some(CosmeticOptions::Hat(HatOptions {
                    show_over_helmet: true,
                    show_over_skin_layer: true,
                    height_offset: -0.25,
                })),
            },
            Cosmetic {
                id: 5,
                options: Some(CosmeticOptions::Body(BodyOptions {
                    show_over_chestplate: true,
                    show_over_leggings: false,
                    show_over_boots: true,
                })),
            },
            Cosmetic {
                id: 0, // default id omitted
                options: Some(CosmeticOptions::Hat(HatOptions::default())),
            },
        ],
        copy_local_cosmetics: true,
    };
    let body = encode_equip_npc_cosmetics(&equip);
    assert_eq!(decode_equip_npc_cosmetics(&body).unwrap(), equip);
    assert_eq!(encode_equip_npc_cosmetics(&decode_equip_npc_cosmetics(&body).unwrap()), body);

    // Unequip: repeated int32 cosmetic_ids is packed (field 2 wire 2).
    let unequip = UnequipNpcCosmetics {
        npc_uuid: Some(uuid),
        cosmetic_ids: vec![434, 3654],
    };
    let body = encode_unequip_npc_cosmetics(&unequip);
    let packed_at = body
        .windows(2)
        .position(|w| w == [0x12, 0x04])
        .expect("field 2 packed int32 tag + len 4");
    assert_eq!(&body[packed_at + 2..packed_at + 6], &[0xb2, 0x03, 0xc6, 0x1c]);
    assert_eq!(decode_unequip_npc_cosmetics(&body).unwrap(), unequip);
    // Unpacked repeated int32 is accepted too.
    let mut unpacked = Vec::new();
    put_message(&mut unpacked, 1, &encode_uuid(&uuid));
    put_tag(&mut unpacked, 2, 0);
    put_varint(&mut unpacked, 434);
    put_tag(&mut unpacked, 2, 0);
    put_varint(&mut unpacked, 3654);
    assert_eq!(decode_unequip_npc_cosmetics(&unpacked).unwrap(), unequip);

    let reset_npc = ResetNpcCosmetics { npc_uuid: Some(uuid) };
    let body = encode_reset_npc_cosmetics(&reset_npc);
    assert_eq!(decode_reset_npc_cosmetics(&body).unwrap(), reset_npc);

    let start_emote = StartNpcEmote {
        npc_uuid: Some(uuid),
        emote: Some(Emote {
            id: 56,
            metadata: 7,
        }),
    };
    let body = encode_start_npc_emote(&start_emote);
    assert_eq!(decode_start_npc_emote(&body).unwrap(), start_emote);

    let stop_emote = StopNpcEmote { npc_uuid: Some(uuid) };
    let body = encode_stop_npc_emote(&stop_emote);
    assert_eq!(decode_stop_npc_emote(&body).unwrap(), stop_emote);

    let remove_spray = RemoveSpray {
        spray_id: 123,
        location: Some(BlockLocation {
            world: "world".to_string(),
            x: -1,
            y: 64,
            z: 20,
        }),
    };
    let body = encode_remove_spray(&remove_spray);
    assert_eq!(decode_remove_spray(&body).unwrap(), remove_spray);

    // Cosmetic oneof: last option field wins.
    let mut body = Vec::new();
    put_tag(&mut body, 1, 0);
    put_varint(&mut body, 42);
    put_message(&mut body, 2, &encode_hat_options(&HatOptions::default()));
    put_message(
        &mut body,
        5,
        &encode_body_options(&BodyOptions {
            show_over_boots: true,
            ..Default::default()
        }),
    );
    assert_eq!(
        decode_cosmetic(&body).unwrap(),
        Cosmetic {
            id: 42,
            options: Some(CosmeticOptions::Body(BodyOptions {
                show_over_boots: true,
                ..Default::default()
            })),
        }
    );

    // All nine Any-level variants round trip (including the empty resets).
    for message in [
        CosmeticMessage::EquipNpcCosmetics(equip),
        CosmeticMessage::UnequipNpcCosmetics(unequip),
        CosmeticMessage::ResetNpcCosmetics(reset_npc),
        CosmeticMessage::StartNpcEmote(start_emote),
        CosmeticMessage::StopNpcEmote(stop_emote),
        CosmeticMessage::ResetNpcEmotes,
        CosmeticMessage::DisplaySpray(DisplaySpray {
            spray_id: 123,
            location: Some(BlockLocation {
                world: "world".to_string(),
                x: 10,
                y: 64,
                z: 20,
            }),
            facing: Direction::North as i32,
            rotation: 45.0,
            duration: Some(Duration::from_seconds(60)),
        }),
        CosmeticMessage::RemoveSpray(remove_spray),
        CosmeticMessage::ResetSprays,
    ] {
        assert_any_round_trip(ApolloAnyMessage::Cosmetic(message));
    }
    // Empty reset bodies pack with a type_url only (no value field 2).
    let reset = encode_any_ext(&ApolloAnyMessage::Cosmetic(CosmeticMessage::ResetSprays)).unwrap();
    assert_eq!(reset, encode_any_envelope(RESET_SPRAYS_TYPE, &[]));
    let ApolloAnyMessage::Cosmetic(CosmeticMessage::ResetSprays) = decode_any_ext(&reset).unwrap()
    else {
        panic!("expected reset sprays");
    };
    // Direction numeric values.
    assert_eq!(
        [
            Direction::Unspecified,
            Direction::Down,
            Direction::Up,
            Direction::North,
            Direction::South,
            Direction::West,
            Direction::East,
        ]
        .map(|d| d as i32),
        [0, 1, 2, 3, 4, 5, 6]
    );
}

// ---------------------------------------------------------------------------------------------
// Player world / handshake
// ---------------------------------------------------------------------------------------------

#[test]
fn player_world_and_handshake_round_trip() {
    let world = ApolloAnyMessage::PlayerWorld(UpdatePlayerWorld {
        world: "world_the_end".to_string(),
    });
    let bytes = encode_any_ext(&world).unwrap();
    assert_eq!(decode_any_ext(&bytes).unwrap(), world);
    assert_eq!(world.type_name(), UPDATE_PLAYER_WORLD_TYPE);
    assert_eq!(
        decode_update_player_world(&encode_update_player_world(&UpdatePlayerWorld {
            world: "world".to_string(),
        }))
        .unwrap()
        .world,
        "world"
    );

    let minimal = PlayerHandshake::for_1_8_9(LunarClientVersion::new("2.5.1"), 1);
    assert_eq!(minimal.minecraft_version.as_ref().unwrap().r#enum, "v1_8_9");
    assert_eq!(
        minimal
            .lunar_client_version
            .as_ref()
            .unwrap()
            .semver,
        "2.5.1"
    );
    let handshake_body = encode_player_handshake(&minimal);
    assert_eq!(
        handshake_body,
        from_hex("0a080a0676315f385f3912071a05322e352e312001"),
        "field 1 MinecraftVersion enum=v1_8_9, field 2 LunarClientVersion semver, field 4 checkout=OVERLAY"
    );
    assert_eq!(decode_player_handshake(&handshake_body).unwrap(), minimal);
    assert_eq!(
        encode_player_handshake_1_8_9(&LunarClientVersion::new("2.5.1"), 1),
        encode_any_ext(&ApolloAnyMessage::PlayerHandshake(minimal.clone())).unwrap()
    );
    let message = ApolloAnyMessage::PlayerHandshake(minimal);
    assert_any_round_trip(message.clone());
    assert!(message.summary().contains("mc=v1_8_9"));
    assert!(message.summary().contains("semver=2.5.1"));
    assert_eq!(
        ApolloAnyMessage::PlayerHandshake(PlayerHandshake::for_1_8_9(
            LunarClientVersion::new("2.5.1"),
            1
        ))
        .type_name(),
        PLAYER_HANDSHAKE_TYPE
    );

    // Full handshake: all fields populated including mod status map.
    let full = PlayerHandshake {
        minecraft_version: Some(MinecraftVersion::v1_8_9()),
        lunar_client_version: Some(LunarClientVersion {
            git_branch: "main".to_string(),
            git_commit: "6aea5f9".to_string(),
            semver: "2.5.1".to_string(),
        }),
        installed_mods: vec![
            ModMessage {
                id: "sodium".to_string(),
                name: "Sodium".to_string(),
                version: "0.5.8".to_string(),
                r#type: ModType::FabricInternal as i32,
            },
            ModMessage {
                id: "example".to_string(),
                name: "Example".to_string(),
                version: "1.0".to_string(),
                r#type: ModType::ForgeExternal as i32,
            },
        ],
        embedded_checkout_support: EmbeddedCheckoutSupport::Window as i32,
        mod_status: BTreeMap::from([
            ("lighting.enabled".to_string(), Value::Bool(true)),
            ("waypoints.enabled".to_string(), Value::Bool(false)),
            ("waypoints.scale".to_string(), Value::Number(1.5)),
        ]),
    };
    assert_eq!(
        (
            EmbeddedCheckoutSupport::Overlay as i32,
            EmbeddedCheckoutSupport::Window as i32,
            ModType::FabricExternal as i32,
            ModType::ForgeInternal as i32,
        ),
        (1, 2, 2, 3)
    );
    let body = encode_player_handshake(&full);
    let decoded = decode_player_handshake(&body).unwrap();
    assert_eq!(decoded, full);
    assert_eq!(encode_player_handshake(&decoded), body);
    assert_any_round_trip(ApolloAnyMessage::PlayerHandshake(full));
}

// ---------------------------------------------------------------------------------------------
// Full extended round trip across every module variant
// ---------------------------------------------------------------------------------------------

fn sample_waypoint() -> DisplayWaypoint {
    DisplayWaypoint {
        name: "Rally".to_string(),
        location: BlockLocation {
            world: "world".to_string(),
            x: -5,
            y: 64,
            z: 340,
        },
        color: Some(0xffff_5500),
        prevent_removal: true,
        hidden: false,
        show_beam: true,
        highlight_block: true,
        highlight_block_line_width: 2.5,
        style: Some(WaypointTextStyle {
            show_text: true,
            show_icons: true,
            label_scale: 0.75,
            box_borders: true,
            show_distance: true,
            ..Default::default()
        }),
    }
}

#[test]
fn every_extended_message_variant_round_trips_through_any() {
    let messages = vec![
        ApolloAnyMessage::Waypoint(ApolloMessage::Display(sample_waypoint())),
        ApolloAnyMessage::Waypoint(ApolloMessage::Show("Rally".to_string())),
        ApolloAnyMessage::Waypoint(ApolloMessage::Hide("Rally".to_string())),
        ApolloAnyMessage::Waypoint(ApolloMessage::Remove("Rally".to_string())),
        ApolloAnyMessage::Waypoint(ApolloMessage::Reset),
        ApolloAnyMessage::Beam(BeamMessage::Display(DisplayBeaconBeam {
            id: "spawn-beacon".to_string(),
            color: Some(0xff00_ffff),
            location: Some(BlockLocation {
                world: "world".to_string(),
                x: -1,
                y: 60,
                z: 7,
            }),
        })),
        ApolloAnyMessage::Beam(BeamMessage::Display(DisplayBeaconBeam::default())),
        ApolloAnyMessage::Beam(BeamMessage::Remove("spawn-beacon".to_string())),
        ApolloAnyMessage::Beam(BeamMessage::Reset),
        ApolloAnyMessage::Border(BorderMessage::Display(DisplayBorder {
            id: "pvp-tagged-spawn".to_string(),
            world: "world".to_string(),
            cancel_entry: true,
            cancel_exit: true,
            can_shrink_or_expand: true,
            color: Some(0xffff_0000),
            bounds: Some(Cuboid2D {
                min_x: -50.0,
                min_z: -50.0,
                max_x: 50.0,
                max_z: 50.0,
            }),
            duration_ticks: 1000,
        })),
        ApolloAnyMessage::Border(BorderMessage::Display(DisplayBorder {
            color: Some(0),
            duration_ticks: -1,
            ..Default::default()
        })),
        ApolloAnyMessage::Border(BorderMessage::Remove("pvp-tagged-spawn".to_string())),
        ApolloAnyMessage::Border(BorderMessage::Reset),
        ApolloAnyMessage::Cooldown(CooldownMessage::Display(DisplayCooldown {
            name: "enderpearl-cooldown".to_string(),
            duration: Some(Duration {
                seconds: 15,
                nanos: 250_000_000,
            }),
            icon: Some(Icon {
                contents: Some(IconContents::ItemStack(ItemStackIcon {
                    item: Some(ItemStackItem::Name("ENDER_PEARL".to_string())),
                    ..Default::default()
                })),
            }),
            style: Some(CooldownStyle {
                circle_start_color: Some(0xffff_5555),
                circle_end_color: Some(0xff55_ff55),
                circle_edge_color: Some(0xff55_5555),
                text_color: Some(0xffff_55ff),
            }),
        })),
        ApolloAnyMessage::Cooldown(CooldownMessage::Display(DisplayCooldown {
            name: "resource".to_string(),
            icon: Some(Icon {
                contents: Some(IconContents::SimpleResourceLocation(
                    SimpleResourceLocationIcon {
                        resource_location: "lunar:logo/logo-64x64.png".to_string(),
                        size: 24,
                    },
                )),
            }),
            ..Default::default()
        })),
        ApolloAnyMessage::Cooldown(CooldownMessage::Remove(
            "enderpearl-cooldown".to_string(),
        )),
        ApolloAnyMessage::Cooldown(CooldownMessage::Reset),
        ApolloAnyMessage::Notification(NotificationMessage::Display(DisplayNotification {
            title: "Legacy title".to_string(),
            description: "Legacy description".to_string(),
            resource_location: "textures/items/apple_golden.png".to_string(),
            display_time: Some(Duration::from_seconds(5)),
            title_adventure_json_lines: "{\"color\":\"green\",\"text\":\"UHC Announcement\"}"
                .to_string(),
            description_adventure_json_lines: "{\"color\":\"red\",\"text\":\"Go!\"}".to_string(),
            icon: Some(Icon {
                contents: Some(IconContents::ResourceLocation(ResourceLocationIcon {
                    resource_location: "textures/items/apple_golden.png".to_string(),
                })),
            }),
        })),
        ApolloAnyMessage::Notification(NotificationMessage::Reset),
        ApolloAnyMessage::Title(TitleMessage::Display(DisplayTitle {
            title_type: TitleType::Subtitle as i32,
            message: Some(Component {
                content: "Legacy component".to_string(),
                color: Some(0xffff_ff00),
                decorators: vec![TextDecorator::Bold as i32, 77],
                children: vec![Component {
                    content: " nested".to_string(),
                    ..Default::default()
                }],
            }),
            scale: 1.25,
            fade_in_time: Some(Duration::from_millis(1500)),
            display_time: Some(Duration::from_millis(250)),
            fade_out_time: Some(Duration::from_millis(300)),
            adventure_json_message: "{\"color\":\"green\",\"text\":\"Hello, player!\",\"bold\":true}"
                .to_string(),
            interpolation_scale: 1.0,
            interpolation_rate: 0.01,
        })),
        ApolloAnyMessage::Title(TitleMessage::Display(DisplayTitle {
            title_type: 9, // unknown enum value survives
            ..Default::default()
        })),
        ApolloAnyMessage::Title(TitleMessage::Reset),
        ApolloAnyMessage::Configurable(ConfigurableMessage::Override(
            OverrideConfigurableSettings {
                configurable_settings: vec![
                    ConfigurableSettings {
                        target: Some(ConfigurableTarget::ApolloModule("beam".to_string())),
                        enable: true,
                        properties: BTreeMap::new(),
                    },
                    ConfigurableSettings {
                        target: Some(ConfigurableTarget::LunarClientMod(
                            "waypoints".to_string(),
                        )),
                        enable: false,
                        properties: BTreeMap::from([
                            ("waypoints.enabled".to_string(), Value::Bool(true)),
                            ("waypoints.null".to_string(), Value::Null),
                            ("waypoints.scale".to_string(), Value::Number(0.0)),
                            ("waypoints.label".to_string(), Value::String(String::new())),
                            (
                                "waypoints.list".to_string(),
                                Value::List(ListValue {
                                    values: vec![
                                        Value::String("a".to_string()),
                                        Value::Bool(false),
                                    ],
                                }),
                            ),
                            (
                                "waypoints.struct".to_string(),
                                Value::Struct(Struct {
                                    fields: BTreeMap::from([(
                                        "k".to_string(),
                                        Value::Number(2.0),
                                    )]),
                                }),
                            ),
                        ]),
                    },
                ],
            },
        )),
        ApolloAnyMessage::Configurable(ConfigurableMessage::Settings(ConfigurableSettings {
            target: Some(ConfigurableTarget::ApolloModule("server_rule".to_string())),
            enable: true,
            properties: BTreeMap::from([("anti-portal-traps".to_string(), Value::Bool(true))]),
        })),
        ApolloAnyMessage::Configurable(ConfigurableMessage::Settings(ConfigurableSettings {
            target: Some(ConfigurableTarget::LunarClientMod(String::new())),
            enable: false,
            properties: BTreeMap::new(),
        })),
        ApolloAnyMessage::Team(TeamMessage::Update(UpdateTeamMembers {
            members: vec![
                TeamMember {
                    player_uuid: Some(Uuid {
                        high64: 0xf176_27d8_1a97_487b,
                        low64: 0,
                    }),
                    player_display_name: Some(Component {
                        content: "Steve".to_string(),
                        ..Default::default()
                    }),
                    location: Some(Location {
                        world: "world".to_string(),
                        x: 5.5,
                        y: 105.0,
                        z: -3.25,
                    }),
                    marker_color: Some(0xffff_ffff),
                    adventure_json_player_name: "{\"color\":\"white\",\"text\":\"Steve\"}"
                        .to_string(),
                },
                TeamMember::default(),
            ],
        })),
        ApolloAnyMessage::Team(TeamMessage::Update(UpdateTeamMembers::default())),
        ApolloAnyMessage::Team(TeamMessage::Reset),
        ApolloAnyMessage::StaffMod(StaffModMessage::Enable(EnableStaffMods {
            staff_mods: vec![1, 2, 3],
            enabled_by_default: true,
        })),
        ApolloAnyMessage::StaffMod(StaffModMessage::Enable(EnableStaffMods::default())),
        ApolloAnyMessage::StaffMod(StaffModMessage::Disable(DisableStaffMods {
            staff_mods: vec![2],
        })),
        ApolloAnyMessage::Cosmetic(CosmeticMessage::ResetNpcEmotes),
        ApolloAnyMessage::Cosmetic(CosmeticMessage::ResetSprays),
        ApolloAnyMessage::PlayerWorld(UpdatePlayerWorld {
            world: "world".to_string(),
        }),
        ApolloAnyMessage::PlayerWorld(UpdatePlayerWorld::default()),
        ApolloAnyMessage::PlayerHandshake(PlayerHandshake::for_1_8_9(
            LunarClientVersion::new("2.5.1"),
            1,
        )),
    ];
    assert!(messages.len() >= 36);
    for message in messages {
        assert_any_round_trip(message);
    }
}

// ---------------------------------------------------------------------------------------------
// Malformed input / bounds
// ---------------------------------------------------------------------------------------------

#[test]
fn new_wire_primitives_reject_malformed_input() {
    // fixed64 (Uuid.high64) with wrong wire type, then truncated fixed64.
    assert_eq!(
        decode_uuid(&[0x08, 0x01]),
        Err(ApolloError::WrongWireType {
            field: 1,
            expected: 1,
            got: 0,
        })
    );
    assert_eq!(decode_uuid(&[0x09, 0x01, 0x02]), Err(ApolloError::Truncated));
    assert_eq!(decode_uuid(&[0x11, 0x00]), Err(ApolloError::Truncated));
    // double (Location.x) with wrong wire type and truncated fixed64.
    assert_eq!(
        decode_location(&[0x15, 0, 0, 0, 0]),
        Err(ApolloError::WrongWireType {
            field: 2,
            expected: 1,
            got: 5,
        })
    );
    assert_eq!(decode_location(&[0x11, 0, 0, 0, 0]), Err(ApolloError::Truncated));
    assert_eq!(decode_cuboid2d(&[0x09, 1]), Err(ApolloError::Truncated));
    // Duration: wrong wire type, truncated varint.
    assert_eq!(
        decode_duration(&[0x0a, 0x00]),
        Err(ApolloError::WrongWireType {
            field: 1,
            expected: 0,
            got: 2,
        })
    );
    assert_eq!(decode_duration(&[0x08, 0x80]), Err(ApolloError::Truncated));
    // Value.number_value is fixed64 (wire 1), not float (wire 5) or varint.
    assert_eq!(
        decode_value(&[0x15, 0, 0, 0, 0]),
        Err(ApolloError::WrongWireType {
            field: 2,
            expected: 1,
            got: 5,
        })
    );
    assert_eq!(decode_value(&[0x10, 0x01]), Err(ApolloError::WrongWireType {
        field: 2,
        expected: 1,
        got: 0,
    }));
    assert_eq!(decode_value(&[0x11, 0x01, 0x02]), Err(ApolloError::Truncated));
    assert_eq!(decode_value(&[0x1a, 0x01, 0xff]), Err(ApolloError::InvalidUtf8));
    // Packed floats with a byte length that is not a multiple of 4.
    assert_eq!(
        decode_custom_model_data(&[0x0a, 0x03, 0, 0, 0]),
        Err(ApolloError::Truncated)
    );
    // Packed varint whose final element is truncated.
    assert_eq!(
        decode_enable_staff_mods(&[0x0a, 0x01, 0x80]),
        Err(ApolloError::Truncated)
    );
    // Packed length runs past the end of the body.
    assert_eq!(
        decode_enable_staff_mods(&[0x0a, 0x05, 0x01]),
        Err(ApolloError::Truncated)
    );
    // Field 1 in EnableStaffMods with wrong wire type (fixed64).
    assert_eq!(
        decode_enable_staff_mods(&[0x09, 0, 0, 0, 0, 0, 0, 0, 0]),
        Err(ApolloError::WrongWireType {
            field: 1,
            expected: 2,
            got: 1,
        })
    );
    // Invalid UTF-8 in a string field.
    assert_eq!(
        decode_display_beacon_beam(&[0x0a, 0x01, 0xff]),
        Err(ApolloError::InvalidUtf8)
    );
    assert_eq!(
        decode_update_player_world(&[0x0a, 0x01, 0xff]),
        Err(ApolloError::InvalidUtf8)
    );
    // Wrong wire type for a float field (Title.scale expects wire 5).
    assert_eq!(
        decode_display_title(&[0x19, 0, 0, 0, 0, 0, 0, 0, 0]),
        Err(ApolloError::WrongWireType {
            field: 3,
            expected: 5,
            got: 1,
        })
    );
    // Truncated submessage body.
    assert_eq!(decode_icon(&[0x0a, 0x05, 0x00]), Err(ApolloError::Truncated));
    assert_eq!(
        decode_team_member(&[0x0a, 0x03, 0x09, 0x01]),
        Err(ApolloError::Truncated)
    );
    // Wrong wire type for spray_id (int32, wire 0).
    assert_eq!(
        decode_display_spray(&[0x0d, 0, 0, 0, 0]),
        Err(ApolloError::WrongWireType {
            field: 1,
            expected: 0,
            got: 5,
        })
    );
    // Map entry value must be a submessage (wire 2).
    assert_eq!(
        decode_configurable_settings(&[0x22, 0x02, 0x10, 0x01]),
        Err(ApolloError::WrongWireType {
            field: 2,
            expected: 2,
            got: 0,
        })
    );
}

#[test]
fn repeated_fields_and_recursion_are_bounded() {
    // Packed repeated varints past MAX_REPEATED_ITEMS fail closed with TooManyItems.
    let mut body = Vec::new();
    put_bytes_field(&mut body, 1, &vec![0u8; MAX_REPEATED_ITEMS + 1]);
    assert_eq!(
        decode_enable_staff_mods(&body),
        Err(ApolloError::TooManyItems(MAX_REPEATED_ITEMS + 1))
    );
    // Unpacked repeated fields hit the same cap.
    let mut body = Vec::new();
    for _ in 0..=MAX_REPEATED_ITEMS {
        put_tag(&mut body, 1, 0);
        put_varint(&mut body, 1);
    }
    assert_eq!(
        decode_disable_staff_mods(&body),
        Err(ApolloError::TooManyItems(MAX_REPEATED_ITEMS + 1))
    );
    // Repeated message fields hit the same cap.
    let mut body = Vec::new();
    for _ in 0..=MAX_REPEATED_ITEMS {
        put_message(&mut body, 1, &[]);
    }
    assert_eq!(
        decode_update_team_members(&body),
        Err(ApolloError::TooManyItems(MAX_REPEATED_ITEMS + 1))
    );
    // Map entries hit the same cap (distinct keys so each entry grows the map).
    let mut body = Vec::new();
    for index in 0..=MAX_REPEATED_ITEMS {
        let mut entry = Vec::new();
        put_string(&mut entry, 1, &format!("k{index}"));
        put_message(&mut body, 4, &entry);
    }
    assert_eq!(
        decode_configurable_settings(&body),
        Err(ApolloError::TooManyItems(MAX_REPEATED_ITEMS + 1))
    );
    // Duplicate map keys replace in place and do not count twice.
    let mut body = Vec::new();
    for _ in 0..(MAX_REPEATED_ITEMS + 4) {
        let mut entry = Vec::new();
        put_string(&mut entry, 1, "same");
        put_message(&mut body, 4, &entry);
    }
    let settings = decode_configurable_settings(&body).unwrap();
    assert_eq!(settings.properties.len(), 1);
    assert_eq!(settings.properties.get("same"), Some(&Value::Null));

    // Component nesting past MAX_DEPTH fails closed.
    let mut bytes = Vec::new();
    for _ in 0..(MAX_DEPTH as usize + 2) {
        let mut outer = Vec::new();
        put_message(&mut outer, 4, &bytes);
        bytes = outer;
    }
    assert_eq!(decode_component(&bytes), Err(ApolloError::RecursionLimit));

    // Value nesting (list inside value inside list ...) past MAX_DEPTH fails closed.
    let mut value_bytes = encode_value(&Value::String("leaf".to_string()));
    for _ in 0..(MAX_DEPTH as usize + 2) {
        let mut list_body = Vec::new();
        put_message(&mut list_body, 1, &value_bytes);
        let mut next = Vec::new();
        put_message(&mut next, 6, &list_body);
        value_bytes = next;
    }
    assert_eq!(decode_value(&value_bytes), Err(ApolloError::RecursionLimit));
    // Same through a nested map entry (Struct inside Value).
    let mut struct_bytes = value_bytes;
    for _ in 0..(MAX_DEPTH as usize + 2) {
        let mut entry = Vec::new();
        put_string(&mut entry, 1, "k");
        put_message(&mut entry, 2, &struct_bytes);
        let mut st = Vec::new();
        put_message(&mut st, 1, &entry);
        let mut next = Vec::new();
        put_message(&mut next, 5, &st);
        struct_bytes = next;
    }
    assert_eq!(decode_value(&struct_bytes), Err(ApolloError::RecursionLimit));

    // A shallow chain well under the limit still decodes.
    let mut shallow = encode_value(&Value::Number(1.0));
    for _ in 0..4 {
        let mut list_body = Vec::new();
        put_message(&mut list_body, 1, &shallow);
        let mut next = Vec::new();
        put_message(&mut next, 6, &list_body);
        shallow = next;
    }
    match decode_value(&shallow).unwrap() {
        Value::List(list) => assert_eq!(list.values.len(), 1),
        other => panic!("expected nested list, got {other:?}"),
    }
}

#[test]
fn unknown_fields_are_skipped_in_new_messages() {
    let (any, body, _json) = fixture(DISPLAY_BEACON_BEAM_TYPE);
    let expected = {
        let ApolloAnyMessage::Beam(BeamMessage::Display(beam)) = decode_any_ext(&any).unwrap() else {
            panic!("expected beam");
        };
        beam
    };
    let mut extended = body.clone();
    // Unknown field 9 varint, field 10 fixed64, field 11 length-delimited, field 12 fixed32.
    extended.extend_from_slice(&[0x48, 0x07]);
    extended.push((10 << 3) | 1);
    extended.extend_from_slice(&[1, 2, 3, 4, 5, 6, 7, 8]);
    extended.push((11 << 3) | 2);
    extended.push(2);
    extended.extend_from_slice(&[0xaa, 0xbb]);
    extended.push((12 << 3) | 5);
    extended.extend_from_slice(&[1, 2, 3, 4]);
    assert_eq!(decode_display_beacon_beam(&extended).unwrap(), expected);
    assert_eq!(encode_display_beacon_beam(&expected), body, "unknown fields dropped on encode");

    // Reset messages tolerate unknown fields (skipped) and reject malformed ones.
    let reset_with_unknown = encode_any_envelope(RESET_BEACON_BEAMS_TYPE, &[0x08, 0x07]);
    assert_eq!(
        decode_any_ext(&reset_with_unknown).unwrap(),
        ApolloAnyMessage::Beam(BeamMessage::Reset)
    );
    let truncated_reset = encode_any_envelope(RESET_BEACON_BEAMS_TYPE, &[0x0a, 0x05, 0x01]);
    assert_eq!(decode_any_ext(&truncated_reset), Err(ApolloError::Truncated));
    // Output of an empty reset has no value field 2.
    assert_eq!(
        encode_any_ext(&ApolloAnyMessage::Beam(BeamMessage::Reset)).unwrap(),
        encode_any_envelope(RESET_BEACON_BEAMS_TYPE, &[])
    );
}

#[test]
fn decode_any_ext_envelope_errors_match_legacy_behavior() {
    // Missing type_url.
    let body = encode_name_message("Rally");
    let mut missing = Vec::new();
    put_message(&mut missing, 2, &body);
    assert_eq!(decode_any_ext(&missing), Err(ApolloError::MissingTypeUrl));
    assert_eq!(decode_any_ext(&[]), Err(ApolloError::MissingTypeUrl));
    // Wrong wire type for type_url.
    assert_eq!(
        decode_any_ext(&[0x08, 0x01]),
        Err(ApolloError::WrongWireType {
            field: 1,
            expected: 2,
            got: 0,
        })
    );
    // Invalid UTF-8 in type_url.
    assert_eq!(
        decode_any_ext(&[0x0a, 0x01, 0xff]),
        Err(ApolloError::InvalidUtf8)
    );
    // Truncated value length.
    let mut truncated = Vec::new();
    put_string(&mut truncated, 1, DISPLAY_BEACON_BEAM_TYPE);
    truncated.extend_from_slice(&[0x12, 0x7f, 0x00]);
    assert_eq!(decode_any_ext(&truncated), Err(ApolloError::Truncated));
    // Oversized payload.
    let big = vec![0u8; MAX_MESSAGE_BYTES + 1];
    assert_eq!(decode_any_ext(&big), Err(ApolloError::TooLarge(big.len())));
    // Raw body decoders also enforce MAX_MESSAGE_BYTES.
    assert_eq!(
        decode_display_beacon_beam(&big),
        Err(ApolloError::TooLarge(big.len()))
    );
    assert_eq!(decode_uuid(&big), Err(ApolloError::TooLarge(big.len())));

    // Unknown message type: Unsupported, not an error; encode_any_ext returns None.
    let unknown = encode_any_envelope("lunarclient.apollo.future.v1.Whatever", &[1, 2, 3]);
    let decoded = decode_any_ext(&unknown).unwrap();
    assert_eq!(
        decoded,
        ApolloAnyMessage::Unsupported("lunarclient.apollo.future.v1.Whatever".to_string())
    );
    assert_eq!(decoded.type_name(), "lunarclient.apollo.future.v1.Whatever");
    assert!(decoded.summary().contains("unsupported"));
    assert!(decoded.is_unsupported());
    assert!(decoded.as_waypoint().is_none());
    assert!(encode_any_ext(&decoded).is_none());

    // A known type with a malformed body errors (does not silently become Unsupported).
    let broken_beam = encode_any_envelope(DISPLAY_BEACON_BEAM_TYPE, &[0x08, 0x96, 0x01]);
    assert_eq!(
        decode_any_ext(&broken_beam),
        Err(ApolloError::WrongWireType {
            field: 1,
            expected: 2,
            got: 0,
        })
    );
    // Bare full name without the type.googleapis.com/ prefix resolves too.
    let mut bare = Vec::new();
    put_string(&mut bare, 1, DISPLAY_BEACON_BEAM_TYPE);
    let ApolloAnyMessage::Beam(BeamMessage::Display(beam)) = decode_any_ext(&bare).unwrap() else {
        panic!("expected beam from bare type name with empty body");
    };
    assert_eq!(beam, DisplayBeaconBeam::default());
    // encode_any_envelope accepts a type name that already carries the prefix.
    let mut prefixed = Vec::new();
    put_string(
        &mut prefixed,
        1,
        &format!("{TYPE_URL_PREFIX}{DISPLAY_BEACON_BEAM_TYPE}"),
    );
    assert_eq!(
        encode_any_envelope(&format!("{TYPE_URL_PREFIX}{DISPLAY_BEACON_BEAM_TYPE}"), &[]),
        prefixed
    );
    assert_eq!(decode_any_ext(&prefixed).unwrap().type_name(), DISPLAY_BEACON_BEAM_TYPE);
}

#[test]
fn apollo_error_display_covers_new_variants() {
    assert!(ApolloError::TooManyItems(9).to_string().contains("too many"));
    assert!(ApolloError::RecursionLimit.to_string().contains("depth"));
}
