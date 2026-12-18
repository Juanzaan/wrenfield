//! Mock-server scenario tests: every checked-in fixture is pushed through the
//! mock transport (`handle_inbound` over the REGISTER intersection, bounded by
//! `MAX_PLUGIN_PAYLOAD`) and decoded by the agent-side decoder:
//! - `lunar:apollo` -> `ojbs_core::apollo::decode_any_ext` -> the agent's
//!   `ApolloModuleState` (`apollo_modules.rs`) at a fixed clock,
//! - `apollo:json` -> mock JSON decoder (`json_decode` / `json_decode_module`)
//!   -> the same decoded message applied to a fresh agent state,
//! - raw `common`/`hud` bodies -> the core raw codec, tracked in a bounded
//!   per-module ledger (there is no `Any` arm for embedded-only types).
//!
//! Each fixture must change the module state it targets.

#[allow(dead_code)]
#[path = "../../ojbs-agent/src/apollo_modules.rs"]
mod agent_state;

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use agent_state::ApolloModuleState;
use ojbs_apollo_mock::{
    family_of, handle_inbound, json_decode, json_decode_module, json_encode, json_encode_module,
    register_payload, InboundAction, Session, CHANNEL, JSON_CHANNEL, MAX_PLUGIN_PAYLOAD,
    REGISTER_CHANNEL, SUPPORTED_CHANNELS,
};
use ojbs_core::apollo::{
    self, ApolloAnyMessage, ApolloModuleMessage,
};
use serde_json::Value;

const NOW_MS: u64 = 1_700_000_000_000;

fn fixtures_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("fixtures")
}

fn manifest() -> Value {
    let text = fs::read_to_string(fixtures_dir().join("index.json")).expect("index.json");
    serde_json::from_str(&text).expect("valid manifest JSON")
}

fn bare_type(entry: &Value) -> String {
    entry["type_url"]
        .as_str()
        .unwrap()
        .strip_prefix(apollo::TYPE_URL_PREFIX)
        .expect("type_url prefix")
        .to_string()
}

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

/// Bounded raw-codec decode for the embedded-only common/hud fixtures.
fn raw_debug(bare: &str, bytes: &[u8]) -> String {
    match bare {
        "lunarclient.apollo.common.v1.PlayerLocation" => {
            format!("{:?}", apollo::decode_player_location(bytes).unwrap())
        }
        "lunarclient.apollo.common.v1.ItemStackIcon" => {
            format!("{:?}", apollo::decode_item_stack_icon(bytes).unwrap())
        }
        "lunarclient.apollo.common.v1.Component" => {
            format!("{:?}", apollo::decode_component(bytes).unwrap())
        }
        "lunarclient.apollo.hud.v1.HudPosition" => {
            format!("{:?}", apollo::decode_hud_position(bytes).unwrap())
        }
        other => panic!("no raw decoder for {other}"),
    }
}

fn truncated_summary(message: &ApolloAnyMessage) -> String {
    message.summary().chars().take(256).collect()
}

#[test]
fn register_exchange_offers_both_apollo_channels() {
    let mut session = Session::new();
    let ours: Vec<String> = SUPPORTED_CHANNELS.iter().map(|s| s.to_string()).collect();
    let action = handle_inbound(&mut session, REGISTER_CHANNEL, &register_payload(&ours));
    match action {
        InboundAction::Registered { intersection, .. } => {
            assert_eq!(intersection, vec![CHANNEL, JSON_CHANNEL, "lunarclient:pm"]);
        }
        other => panic!("expected Registered, got {other:?}"),
    }
    assert!(session.registered);
    assert!(ojbs_apollo_mock::offers(&session.intersection, CHANNEL));
    assert!(ojbs_apollo_mock::offers(&session.intersection, JSON_CHANNEL));
}

#[test]
fn every_fixture_over_mock_transport_changes_module_state() {
    let doc = manifest();
    let entries = doc["fixtures"].as_array().expect("fixtures array");
    let root = fixtures_dir();
    let mut modules: Vec<String> = Vec::new();
    for entry in entries {
        let module = entry["module"].as_str().unwrap().to_string();
        if modules.last() != Some(&module) && !modules.contains(&module) {
            modules.push(module);
        }
    }
    assert_eq!(modules.len(), 38);

    let mut processed = 0usize;
    let mut json_processed = 0usize;
    let mut raw_processed = 0usize;

    for module in modules {
        // Fresh mock session per module with the full channel intersection.
        let mut session = Session::new();
        let ours: Vec<String> = SUPPORTED_CHANNELS.iter().map(|s| s.to_string()).collect();
        let registered = handle_inbound(&mut session, REGISTER_CHANNEL, &register_payload(&ours));
        assert!(matches!(registered, InboundAction::Registered { .. }));
        // Fresh real agent module state at a fixed clock, and a bounded raw ledger.
        let agent = ApolloModuleState::new();
        let mut binary_history: Vec<ApolloAnyMessage> = Vec::new();
        let mut raw_ledger: BTreeMap<String, Vec<String>> = BTreeMap::new();

        for entry in entries
            .iter()
            .filter(|e| e["module"].as_str() == Some(module.as_str()))
        {
            let case_name = entry["case"].as_str().unwrap();
            let bare = bare_type(entry);
            let kind = entry["kind"].as_str().unwrap_or("any");
            let wants_json = entry["json"].as_bool().unwrap_or(false);
            let bin = fs::read(root.join(&module).join(format!("{case_name}.bin"))).unwrap();
            assert!(
                bin.len() <= MAX_PLUGIN_PAYLOAD,
                "{module}/{case_name}: exceeds mock transport payload cap"
            );

            match kind {
                "any" => {
                    let before = agent.snapshot_at(NOW_MS);
                    let before_recent = agent.recent(&bare);
                    match handle_inbound(&mut session, CHANNEL, &bin) {
                        InboundAction::Summary(line) => assert!(
                            line.contains(&format!("type={bare}")),
                            "{module}/{case_name}: mock summary missing type: {line}"
                        ),
                        other => panic!("{module}/{case_name}: mock refused binary: {other:?}"),
                    }
                    // Agent-side binary decoder (bounded by the transport cap above).
                    let decoded = apollo::decode_any_ext(&bin)
                        .unwrap_or_else(|e| panic!("{module}/{case_name}: decode: {e}"));
                    assert!(!decoded.is_unsupported());
                    assert_eq!(family_of(decoded.type_name()), module);
                    let changed = agent.apply_at(&decoded, NOW_MS);
                    assert!(
                        changed,
                        "{module}/{case_name}: agent module state did not change"
                    );
                    let after = agent.snapshot_at(NOW_MS);
                    let after_recent = agent.recent(&bare);
                    // Bounded state either changed its typed/summary snapshot
                    // or the latest raw message retained per type.
                    assert!(
                        before != after || before_recent != after_recent,
                        "{module}/{case_name}: agent state snapshot and recent unchanged"
                    );
                    assert_eq!(
                        agent.last_event(&module),
                        Some(truncated_summary(&decoded)),
                        "{module}/{case_name}: last_event not updated"
                    );
                    binary_history.push(decoded.clone());

                    if wants_json {
                        let json_bytes =
                            fs::read(root.join(&module).join(format!("{case_name}.json"))).unwrap();
                        match handle_inbound(&mut session, JSON_CHANNEL, &json_bytes) {
                            InboundAction::Summary(line) => assert!(
                                line.contains(&format!("type={bare}")),
                                "{module}/{case_name}: JSON summary missing type: {line}"
                            ),
                            other => panic!("{module}/{case_name}: mock refused JSON: {other:?}"),
                        }
                        json_processed += 1;
                        let json_message = if has_any_json_arm(&bare) {
                            let jm = json_decode(&json_bytes).unwrap();
                            assert!(!jm.is_unsupported());
                            assert_eq!(jm.type_name(), bare);
                            // The Any JSON arm is a field projection; applying
                            // the projected message must also change state.
                            let projected = json_decode(
                                &json_encode(&decoded).expect("binary encodes to JSON projection"),
                            )
                            .unwrap();
                            assert_eq!(jm.message, projected.message);
                            jm.message
                        } else {
                            let jm = json_decode_module(&json_bytes).unwrap();
                            assert!(!jm.is_unsupported());
                            assert_eq!(jm.type_name(), bare);
                            assert!(
                                same_message(&decoded, &jm.message),
                                "{module}/{case_name}: JSON module aggregate differs from binary"
                            );
                            assert_eq!(
                                json_encode_module(&jm.message).unwrap(),
                                json_bytes,
                                "{module}/{case_name}: module JSON re-encode mismatch"
                            );
                            // The aggregate decodes equal; apply the same
                            // message the binary path decoded.
                            decoded.clone()
                        };
                        // Replay the module's earlier fixtures, then apply the
                        // JSON-path message: state-dependent updates (e.g.
                        // inventory update) need their prior display first.
                        let fresh = ApolloModuleState::new();
                        for prior in &binary_history[..binary_history.len() - 1] {
                            let _ = fresh.apply_at(prior, NOW_MS);
                        }
                        assert!(
                            fresh.apply_at(&json_message, NOW_MS),
                            "{module}/{case_name}: JSON-path agent state unchanged"
                        );
                        assert_eq!(
                            fresh.last_event(&module),
                            Some(truncated_summary(&json_message)),
                            "{module}/{case_name}: JSON-path last_event not updated"
                        );
                    }
                }
                "raw" => {
                    raw_processed += 1;
                    assert!(!wants_json);
                    let debug = raw_debug(&bare, &bin);
                    let ledger = raw_ledger.entry(module.clone()).or_default();
                    let changed = ledger.last() != Some(&debug);
                    if ledger.len() >= 8 {
                        ledger.remove(0);
                    }
                    ledger.push(debug);
                    assert!(changed, "{module}/{case_name}: raw module state unchanged");
                }
                other => panic!("{module}/{case_name}: unknown fixture kind {other}"),
            }
            processed += 1;
        }
    }

    assert_eq!(processed, entries.len());
    assert_eq!(raw_processed, 5, "common + hud raw fixtures");
    assert_eq!(json_processed, entries.iter().filter(|e| e["json"] == true).count());
}
