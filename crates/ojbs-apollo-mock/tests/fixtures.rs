//! Fixture-driven wire tests for every Apollo module family.
//!
//! Reads `fixtures/index.json`, then for every fixture:
//! - verifies the SHA-256 in the manifest against the checked-in `.bin`,
//! - decodes the binary fixture through the mock transport (`handle_inbound`)
//!   and the core codecs (`decode_any_ext` / raw common-hud codecs),
//! - re-encodes it with the core codec and asserts byte identity (or
//!   decode-equality for a documented non-canonical field order),
//! - where a JSON arm exists, decodes `.json` through the mock JSON decoder,
//!   compares it with the binary payload and re-encodes it byte-for-byte.

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

use ojbs_apollo_mock::{
    handle_inbound, json_decode, json_decode_module, json_encode, json_encode_module, sha256_hex,
    Session, InboundAction, CHANNEL, JSON_CHANNEL, MAX_JSON_BYTES, MAX_PLUGIN_PAYLOAD,
};
use ojbs_core::apollo::{
    self, ApolloAnyMessage, ApolloModuleMessage, HudPosition,
};
use serde_json::Value;

const EXPECTED_MODULES: [&str; 38] = [
    "beam",
    "border",
    "button",
    "chat",
    "coloredfire",
    "common",
    "configurable",
    "cooldown",
    "cosmetic",
    "entity",
    "evnt",
    "glow",
    "heightlimit",
    "hologram",
    "hud",
    "inventory",
    "limb",
    "marker",
    "modsetting",
    "nametag",
    "nickhider",
    "notification",
    "packetenrichment",
    "paynow",
    "pingmarker",
    "player",
    "richpresence",
    "serverlink",
    "staffmod",
    "stopwatch",
    "team",
    "tebex",
    "title",
    "tntcountdown",
    "totemcounter",
    "transfer",
    "vignette",
    "waypoint",
];

/// Families with a mock/apollo:json arm (Any 17-arm set + 23 typed module arms).
const JSON_MODULES: [&str; 29] = [
    "beam",
    "button",
    "chat",
    "cooldown",
    "coloredfire",
    "entity",
    "glow",
    "heightlimit",
    "hologram",
    "inventory",
    "limb",
    "marker",
    "modsetting",
    "nametag",
    "nickhider",
    "notification",
    "paynow",
    "pingmarker",
    "richpresence",
    "serverlink",
    "stopwatch",
    "team",
    "tebex",
    "title",
    "tntcountdown",
    "totemcounter",
    "transfer",
    "vignette",
    "waypoint",
];

fn fixtures_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("fixtures")
}

fn manifest() -> Value {
    let text = fs::read_to_string(fixtures_dir().join("index.json"))
        .expect("fixtures/index.json is checked in");
    serde_json::from_str(&text).expect("index.json is valid JSON")
}

fn entry_type(entry: &Value) -> (String, String) {
    let type_url = entry["type_url"].as_str().expect("type_url");
    let bare = type_url
        .strip_prefix(apollo::TYPE_URL_PREFIX)
        .unwrap_or_else(|| panic!("type_url missing prefix: {type_url}"))
        .to_string();
    (type_url.to_string(), bare)
}

/// The mock's Any JSON arms cover waypoint, beam, cooldown, notification,
/// title and team; the rest of the JSON-capable families use the typed
/// `ApolloModuleMessage` aggregate arm.
fn has_any_json_arm(type_name: &str) -> bool {
    matches!(
        type_name,
        apollo::DISPLAY_TYPE
            | apollo::SHOW_TYPE
            | apollo::HIDE_TYPE
            | apollo::REMOVE_TYPE
            | apollo::RESET_TYPE
            | apollo::DISPLAY_BEACON_BEAM_TYPE
            | apollo::REMOVE_BEACON_BEAM_TYPE
            | apollo::RESET_BEACON_BEAMS_TYPE
            | apollo::DISPLAY_COOLDOWN_TYPE
            | apollo::REMOVE_COOLDOWN_TYPE
            | apollo::RESET_COOLDOWNS_TYPE
            | apollo::DISPLAY_NOTIFICATION_TYPE
            | apollo::RESET_NOTIFICATIONS_TYPE
            | apollo::DISPLAY_TITLE_TYPE
            | apollo::RESET_TITLES_TYPE
            | apollo::UPDATE_TEAM_MEMBERS_TYPE
            | apollo::RESET_TEAM_MEMBERS_TYPE
    )
}

/// Decode + re-encode one raw common/hud fixture through its core raw codec.
fn raw_round_trip(bare: &str, bytes: &[u8]) -> Vec<u8> {
    fn finish<T: PartialEq + std::fmt::Debug>(
        name: &str,
        decoded: T,
        default: T,
        reencoded: Vec<u8>,
        redecode: impl FnOnce(&[u8]) -> T,
    ) -> Vec<u8> {
        assert_ne!(decoded, default, "{name} fixture must be non-default");
        assert_eq!(redecode(&reencoded), decoded, "{name} re-decode mismatch");
        reencoded
    }
    match bare {
        "lunarclient.apollo.common.v1.PlayerLocation" => {
            let v = apollo::decode_player_location(bytes).expect("decode PlayerLocation");
            let re = apollo::encode_player_location(&v);
            finish(
                bare,
                v,
                apollo::PlayerLocation::default(),
                re,
                |b| apollo::decode_player_location(b).expect("re-decode PlayerLocation"),
            )
        }
        "lunarclient.apollo.common.v1.ItemStackIcon" => {
            let v = apollo::decode_item_stack_icon(bytes).expect("decode ItemStackIcon");
            let re = apollo::encode_item_stack_icon(&v);
            finish(
                bare,
                v,
                apollo::ItemStackIcon::default(),
                re,
                |b| apollo::decode_item_stack_icon(b).expect("re-decode ItemStackIcon"),
            )
        }
        "lunarclient.apollo.common.v1.Component" => {
            let v = apollo::decode_component(bytes).expect("decode Component");
            let re = apollo::encode_component(&v);
            finish(
                bare,
                v,
                apollo::Component::default(),
                re,
                |b| apollo::decode_component(b).expect("re-decode Component"),
            )
        }
        "lunarclient.apollo.hud.v1.HudPosition" => {
            let v = apollo::decode_hud_position(bytes).expect("decode HudPosition");
            let re = apollo::encode_hud_position(&v);
            finish(bare, v, HudPosition::default(), re, |b| {
                apollo::decode_hud_position(b).expect("re-decode HudPosition")
            })
        }
        other => panic!("no raw codec mapping for fixture type {other}"),
    }
}

/// Structural equality between the binary decoder's aggregate and the
/// serde-friendly module aggregate used by the typed JSON arm.
fn same_message(any: &ApolloAnyMessage, module: &ApolloModuleMessage) -> bool {
    match (any, module) {
        (ApolloAnyMessage::Hologram(a), ApolloModuleMessage::Hologram(b)) => a == b,
        (ApolloAnyMessage::Marker(a), ApolloModuleMessage::Marker(b)) => a == b,
        (ApolloAnyMessage::Nametag(a), ApolloModuleMessage::Nametag(b)) => a == b,
        (ApolloAnyMessage::Glow(a), ApolloModuleMessage::Glow(b)) => a == b,
        (ApolloAnyMessage::Limb(a), ApolloModuleMessage::Limb(b)) => a == b,
        (ApolloAnyMessage::Entity(a), ApolloModuleMessage::Entity(b)) => a == b,
        (ApolloAnyMessage::ModSetting(a), ApolloModuleMessage::ModSetting(b)) => a == b,
        (ApolloAnyMessage::Chat(a), ApolloModuleMessage::Chat(b)) => a == b,
        (ApolloAnyMessage::Stopwatch(a), ApolloModuleMessage::Stopwatch(b)) => a == b,
        (ApolloAnyMessage::PingMarker(a), ApolloModuleMessage::PingMarker(b)) => a == b,
        (ApolloAnyMessage::ServerLink(a), ApolloModuleMessage::ServerLink(b)) => a == b,
        (ApolloAnyMessage::Inventory(a), ApolloModuleMessage::Inventory(b)) => a == b,
        (ApolloAnyMessage::Button(a), ApolloModuleMessage::Button(b)) => a == b,
        (ApolloAnyMessage::NickHider(a), ApolloModuleMessage::NickHider(b)) => a == b,
        (ApolloAnyMessage::RichPresence(a), ApolloModuleMessage::RichPresence(b)) => a == b,
        (ApolloAnyMessage::Transfer(a), ApolloModuleMessage::Transfer(b)) => a == b,
        (ApolloAnyMessage::ColoredFire(a), ApolloModuleMessage::ColoredFire(b)) => a == b,
        (ApolloAnyMessage::HeightLimit(a), ApolloModuleMessage::HeightLimit(b)) => a == b,
        (ApolloAnyMessage::PayNow(a), ApolloModuleMessage::PayNow(b)) => a == b,
        (ApolloAnyMessage::Tebex(a), ApolloModuleMessage::Tebex(b)) => a == b,
        (ApolloAnyMessage::TntCountdown(a), ApolloModuleMessage::TntCountdown(b)) => a == b,
        (ApolloAnyMessage::TotemCounter(a), ApolloModuleMessage::TotemCounter(b)) => a == b,
        (ApolloAnyMessage::Vignette(a), ApolloModuleMessage::Vignette(b)) => a == b,
        _ => false,
    }
}

#[test]
fn manifest_lists_all_38_modules_with_2_or_3_fixtures_each() {
    let doc = manifest();
    let entries = doc["fixtures"].as_array().expect("fixtures array");
    assert_eq!(doc["module_count"].as_u64(), Some(38));
    assert_eq!(doc["fixture_count"].as_u64(), Some(entries.len() as u64));

    let mut counts = std::collections::BTreeMap::new();
    let mut modules = BTreeSet::new();
    for entry in entries {
        for field in ["module", "case", "type_url", "sha256", "notes"] {
            let value = entry[field]
                .as_str()
                .unwrap_or_else(|| panic!("fixture entry missing string field {field}: {entry}"));
            assert!(!value.is_empty(), "fixture entry field {field} is empty");
        }
        let digest = entry["sha256"].as_str().unwrap();
        assert_eq!(digest.len(), 64, "sha256 must be 64 hex chars");
        assert!(digest.chars().all(|c| c.is_ascii_hexdigit()));
        let module = entry["module"].as_str().unwrap();
        assert!(
            EXPECTED_MODULES.contains(&module),
            "unexpected module {module}"
        );
        modules.insert(module.to_string());
        *counts.entry(module.to_string()).or_insert(0usize) += 1;
        let (type_url, bare) = entry_type(entry);
        assert_eq!(type_url, format!("{}{}", apollo::TYPE_URL_PREFIX, bare));
        assert!(type_url.starts_with("type.googleapis.com/lunarclient.apollo."));
    }
    let expected: BTreeSet<String> = EXPECTED_MODULES.iter().map(|s| s.to_string()).collect();
    assert_eq!(modules, expected, "manifest must cover all 38 modules");
    for module in EXPECTED_MODULES {
        let count = counts.get(module).copied().unwrap_or(0);
        assert!(
            (2..=3).contains(&count),
            "module {module} has {count} fixtures (expected 2-3)"
        );
    }
}

#[test]
fn every_fixture_decodes_and_reencodes_byte_identically() {
    let doc = manifest();
    let entries = doc["fixtures"].as_array().unwrap();
    let root = fixtures_dir();
    let mut any_count = 0usize;
    let mut raw_count = 0usize;
    let mut json_count = 0usize;
    let mut modules_with_json = BTreeSet::new();
    let mut session = Session::new();

    for entry in entries {
        let module = entry["module"].as_str().unwrap();
        let case_name = entry["case"].as_str().unwrap();
        let (_type_url, bare) = entry_type(entry);
        let kind = entry["kind"].as_str().unwrap_or("any");
        let wants_json = entry["json"].as_bool().unwrap_or(false);
        let canonical = entry["canonical"].as_bool().unwrap_or(true);

        let bin_path = root.join(module).join(format!("{case_name}.bin"));
        let bin = fs::read(&bin_path)
            .unwrap_or_else(|e| panic!("read {}: {e}", bin_path.display()));
        assert!(!bin.is_empty(), "{module}/{case_name}: empty .bin");
        assert!(
            bin.len() <= MAX_PLUGIN_PAYLOAD,
            "{module}/{case_name}: {} bytes over plugin cap",
            bin.len()
        );
        assert_eq!(
            sha256_hex(&bin),
            entry["sha256"].as_str().unwrap(),
            "{module}/{case_name}: manifest sha256 does not match .bin"
        );

        let json_path = root.join(module).join(format!("{case_name}.json"));
        assert_eq!(
            wants_json,
            json_path.exists(),
            "{module}/{case_name}: manifest json flag disagrees with .json file"
        );
        assert_eq!(
            JSON_MODULES.contains(&module),
            wants_json,
            "{module}/{case_name}: module {module} JSON arm presence mismatch"
        );

        match kind {
            "any" => {
                any_count += 1;
                // Through the mock transport handler (bounded).
                match handle_inbound(&mut session, CHANNEL, &bin) {
                    InboundAction::Summary(line) => {
                        assert!(
                            line.contains(&format!("type={bare}")),
                            "{module}/{case_name}: summary missing type: {line}"
                        );
                    }
                    other => panic!("{module}/{case_name}: mock refused binary: {other:?}"),
                }
                // Through the core codec.
                let decoded = apollo::decode_any_ext(&bin)
                    .unwrap_or_else(|e| panic!("{module}/{case_name}: decode_any_ext: {e}"));
                assert!(!decoded.is_unsupported(), "{module}/{case_name}: Unsupported");
                assert_eq!(decoded.type_name(), bare);
                assert!(!decoded.summary().is_empty());
                let reencoded = apollo::encode_any_ext(&decoded)
                    .unwrap_or_else(|| panic!("{module}/{case_name}: encode_any_ext None"));
                if canonical {
                    assert_eq!(
                        reencoded, bin,
                        "{module}/{case_name}: re-encode is not byte-identical"
                    );
                } else {
                    let again = apollo::decode_any_ext(&reencoded).expect("re-decode");
                    assert_eq!(again, decoded, "{module}/{case_name}: not decode-equal");
                }

                if wants_json {
                    json_count += 1;
                    modules_with_json.insert(module.to_string());
                    let json_bytes = fs::read(&json_path)
                        .unwrap_or_else(|e| panic!("read {}: {e}", json_path.display()));
                    assert!(json_bytes.len() <= MAX_JSON_BYTES);

                    // Every JSON fixture traverses the mock's JSON handler.
                    match handle_inbound(&mut session, JSON_CHANNEL, &json_bytes) {
                        InboundAction::Summary(line) => {
                            assert!(
                                line.contains(&format!("type={bare}")),
                                "{module}/{case_name}: JSON summary missing type: {line}"
                            );
                        }
                        other => panic!("{module}/{case_name}: mock refused JSON: {other:?}"),
                    }

                    if has_any_json_arm(&bare) {
                        let jm = json_decode(&json_bytes)
                            .unwrap_or_else(|e| panic!("{module}/{case_name}: json_decode: {e}"));
                        assert!(!jm.is_unsupported());
                        assert_eq!(jm.type_name(), bare);
                        // The mock's compact Any JSON arm is a projection of
                        // the binary message (it omits style/icon/message).
                        let projected = json_encode(&decoded)
                            .unwrap_or_else(|| panic!("{module}/{case_name}: json_encode None"));
                        assert_eq!(jm.message, json_decode(&projected).unwrap().message);
                        assert_eq!(
                            json_encode(&jm.message).unwrap(),
                            json_bytes,
                            "{module}/{case_name}: JSON re-encode is not byte-stable"
                        );
                    } else {
                        let jm = json_decode_module(&json_bytes).unwrap_or_else(|e| {
                            panic!("{module}/{case_name}: json_decode_module: {e}")
                        });
                        assert!(
                            !jm.is_unsupported(),
                            "{module}/{case_name}: module JSON decoded Unsupported"
                        );
                        assert_eq!(jm.type_name(), bare);
                        let module_msg = apollo::decode_any_module(&bin)
                            .unwrap_or_else(|e| panic!("{module}/{case_name}: decode_any_module: {e}"));
                        assert!(same_message(&decoded, &module_msg));
                        assert_eq!(
                            jm.message, module_msg,
                            "{module}/{case_name}: JSON module message differs from binary"
                        );
                        assert_eq!(
                            json_encode_module(&jm.message).unwrap(),
                            json_bytes,
                            "{module}/{case_name}: module JSON re-encode is not byte-stable"
                        );
                    }
                }
            }
            "raw" => {
                raw_count += 1;
                assert!(!wants_json, "{module}/{case_name}: raw fixture cannot have JSON");
                let reencoded = raw_round_trip(&bare, &bin);
                if canonical {
                    assert_eq!(
                        reencoded, bin,
                        "{module}/{case_name}: raw re-encode is not byte-identical"
                    );
                }
            }
            other => panic!("{module}/{case_name}: unknown fixture kind {other}"),
        }
    }

    assert_eq!(any_count + raw_count, entries.len());
    assert_eq!(raw_count, 5, "common (3) + hud (2) raw fixtures");
    let expected_json: BTreeSet<String> = JSON_MODULES.iter().map(|s| s.to_string()).collect();
    assert_eq!(modules_with_json, expected_json);
    assert!(json_count >= 29, "at least one JSON fixture per JSON module");
}
