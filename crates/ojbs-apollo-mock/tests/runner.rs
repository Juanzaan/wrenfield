//! Scenario runner tests: bounded parser, every step type, failure reporting,
//! the six example scenarios, JSON-route fallback and the `run` CLI.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use ojbs_apollo_mock::{
    load_script, parse_script, run_script, AgentMode, RunOptions, RunReport, ScenarioError,
    ScenarioScript, MAX_SCENARIO_FILE_BYTES, MAX_SCENARIO_SLEEP_MS, MAX_SCENARIO_STEPS,
};

fn manifest_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn scenarios_dir() -> PathBuf {
    manifest_dir().join("scenarios")
}

fn fixtures_dir() -> PathBuf {
    manifest_dir().join("fixtures")
}

fn parse(text: &str) -> Result<ScenarioScript, ScenarioError> {
    parse_script(&scenarios_dir().join("inline.json"), text)
}

fn run_text(text: &str) -> RunReport {
    let script = parse(text).expect("scenario parses");
    run_script(&script, &RunOptions::default())
}

fn temp_dir(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("ojbs-mock-runner-{}-{tag}", std::process::id()));
    fs::create_dir_all(&dir).unwrap();
    dir
}

fn temp_script(tag: &str, text: &str) -> PathBuf {
    let dir = temp_dir(tag);
    let path = dir.join("scenario.json");
    fs::write(&path, text).unwrap();
    path
}

fn hex_of(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

fn binary() -> Command {
    Command::new(env!("CARGO_BIN_EXE_ojbs-apollo-mock"))
}

// -- parser -----------------------------------------------------------------------------------

#[test]
fn parser_accepts_canonical_and_terse_spellings() {
    let canonical = parse(
        r#"{
          "name": "mix",
          "description": "doc",
          "steps": [
            {"step": "expect_client_register"},
            {"step": "send_fixture", "fixture": "team/update"},
            {"step": "expect_agent_state", "module": "team", "assert": "members=2"},
            {"step": "sleep_ms", "ms": 1},
            {"step": "expect_reply", "type": "REGISTER"},
            {"step": "disconnect"},
            {"step": "reconnect"}
          ]
        }"#,
    )
    .unwrap();
    let terse = parse(
        r#"{"steps": [
            {"expect_client_register": true},
            {"send_fixture": "team/update"},
            {"expect_agent_state": "team members=2"},
            {"sleep_ms": 1},
            {"expect_reply": "REGISTER"},
            {"disconnect": true},
            {"reconnect": true}
        ]}"#,
    )
    .unwrap();
    assert_eq!(canonical.name, "mix");
    assert_eq!(canonical.description, "doc");
    assert_eq!(canonical.steps.len(), 7);
    assert_eq!(canonical.steps, terse.steps);
    assert_eq!(terse.name, "inline");
    // Default register: all three channels, handshake on.
    match &canonical.steps[0] {
        ojbs_apollo_mock::ScriptStep::ExpectClientRegister {
            channels, handshake, ..
        } => {
            assert_eq!(channels.len(), 3);
            assert!(*handshake);
        }
        other => panic!("unexpected first step {other:?}"),
    }
    // Substring marker is stripped into the flag.
    let substring = parse(r#"{"steps":[{"expect_agent_state":"team players=~Alex"}]}"#).unwrap();
    match &substring.steps[0] {
        ojbs_apollo_mock::ScriptStep::ExpectAgentState {
            module,
            field,
            value,
            substring,
        } => {
            assert_eq!(module, "team");
            assert_eq!(field, "players");
            assert_eq!(value, "Alex");
            assert!(*substring);
        }
        other => panic!("unexpected step {other:?}"),
    }
}

#[test]
fn parser_rejects_unknown_steps_fields_and_values() {
    // Unknown step (canonical and terse).
    assert!(matches!(
        parse(r#"{"steps":[{"step":"teleport"}]}"#),
        Err(ScenarioError::UnknownStep { step: 1, name }) if name == "teleport"
    ));
    assert!(matches!(
        parse(r#"{"steps":[{"teleport":true}]}"#),
        Err(ScenarioError::UnknownStep { step: 1, name }) if name == "teleport"
    ));
    // Unknown field on a step and on the top-level object.
    assert!(matches!(
        parse(r#"{"steps":[{"step":"reconnect","now":true}]}"#),
        Err(ScenarioError::UnknownField { step: 1, field, .. }) if field == "now"
    ));
    assert!(matches!(
        parse(r#"{"extra":1,"steps":[{"disconnect":true}]}"#),
        Err(ScenarioError::UnknownField { step_name, field, .. })
            if field == "extra" && step_name == "scenario"
    ));
    // Missing fields.
    assert!(matches!(
        parse(r#"{"steps":[{"step":"send_fixture"}]}"#),
        Err(ScenarioError::MissingField { step: 1, field: "fixture", .. })
    ));
    assert!(matches!(
        parse(r#"{"name":"x"}"#),
        Err(ScenarioError::MissingField { field: "steps", .. })
    ));
    // Structural errors.
    assert!(matches!(parse("[]"), Err(ScenarioError::InvalidJson(_))));
    assert!(matches!(parse(r#"{"steps":[]}"#), Err(ScenarioError::BadValue { .. })));
    assert!(matches!(
        parse(r#"{"steps":[{"step":"disconnect","step_name_typo":1}]}"#),
        Err(ScenarioError::UnknownField { .. })
    ));
    assert!(matches!(
        parse(r#"{"steps":[{"disconnect":false}]}"#),
        Err(ScenarioError::BadValue { field: "step", .. })
    ));
    // Bad sleep values.
    assert!(matches!(
        parse(r#"{"steps":[{"sleep_ms":10001}]}"#),
        Err(ScenarioError::BadValue { field: "ms", .. })
    ));
    assert!(matches!(
        parse(r#"{"steps":[{"sleep_ms":-1}]}"#),
        Err(ScenarioError::BadValue { field: "ms", .. })
    ));
    // Bad assertions.
    assert!(matches!(
        parse(r#"{"steps":[{"expect_agent_state":"bogus count=1"}]}"#),
        Err(ScenarioError::BadValue { field: "module", .. })
    ));
    assert!(matches!(
        parse(r#"{"steps":[{"expect_agent_state":"team members"}]}"#),
        Err(ScenarioError::BadValue { field: "assert", .. })
    ));
    // Bad fixture names and missing fixtures.
    assert!(matches!(
        parse(r#"{"steps":[{"send_fixture":"../etc/passwd"}]}"#),
        Err(ScenarioError::BadValue { field: "fixture", .. })
    ));
    assert!(matches!(
        parse(r#"{"steps":[{"send_fixture":"team/update/extra"}]}"#),
        Err(ScenarioError::BadValue { field: "fixture", .. })
    ));
    assert!(matches!(
        parse(r#"{"steps":[{"send_fixture":"nope/nope"}]}"#),
        Err(ScenarioError::BadValue { field: "fixture", .. })
    ));
    assert!(matches!(
        parse(r#"{"steps":[{"step":"send_fixture","fixture":"team/update","encoding":"xml"}]}"#),
        Err(ScenarioError::BadValue { field: "encoding", .. })
    ));
    // Bad hex and conflicting raw sources.
    assert!(matches!(
        parse(r#"{"steps":[{"step":"send_raw","hex":"abc"}]}"#),
        Err(ScenarioError::BadValue { field: "hex", .. })
    ));
    assert!(matches!(
        parse(r#"{"steps":[{"step":"send_raw","hex":"zz"}]}"#),
        Err(ScenarioError::BadValue { field: "hex", .. })
    ));
    assert!(matches!(
        parse(r#"{"steps":[{"step":"send_raw","hex":"00","file":"beam/reset.bin"}]}"#),
        Err(ScenarioError::BadValue { field: "hex", .. })
    ));
    assert!(matches!(
        parse(r#"{"steps":[{"step":"send_raw","file":"does/not/exist.bin"}]}"#),
        Err(ScenarioError::BadValue { field: "file", .. })
    ));
}

#[test]
fn parser_caps_step_count_and_file_size() {
    let mut many = String::from(r#"{"steps":["#);
    for index in 0..=MAX_SCENARIO_STEPS {
        if index > 0 {
            many.push(',');
        }
        many.push_str(r#"{"disconnect":true}"#);
    }
    many.push_str("]}");
    assert!(matches!(
        parse(&many),
        Err(ScenarioError::TooManySteps(n)) if n == MAX_SCENARIO_STEPS + 1
    ));

    // The largest accepted sleep is allowed and the next millisecond is not.
    assert!(parse(&format!(
        r#"{{"steps":[{{"sleep_ms":{MAX_SCENARIO_SLEEP_MS}}}]}}"#
    ))
    .is_ok());

    let dir = temp_dir("oversized");
    let path = dir.join("huge.json");
    fs::write(&path, vec![b' '; MAX_SCENARIO_FILE_BYTES + 1]).unwrap();
    assert!(matches!(
        load_script(&path),
        Err(ScenarioError::ScriptTooLarge(n)) if n > MAX_SCENARIO_FILE_BYTES
    ));
    let _ = fs::remove_dir_all(&dir);
}

// -- step types -------------------------------------------------------------------------------

#[test]
fn every_step_type_runs_green() {
    let reset = fs::read(fixtures_dir().join("beam/reset.bin")).unwrap();
    let text = format!(
        r#"{{"name":"all-steps","steps":[
          {{"step":"expect_client_register","channels":["lunar:apollo","apollo:json"],"intersection":["lunar:apollo","apollo:json"]}},
          {{"send_fixture":"beam/display"}},
          {{"expect_reply":"lunarclient.apollo.beam.v1.DisplayBeaconBeamMessage"}},
          {{"expect_agent_state":"beam names=spawn-beam"}},
          {{"step":"send_raw","hex":"{hex}","channel":"lunar:apollo"}},
          {{"expect_reply":"lunarclient.apollo.beam.v1.ResetBeaconBeamsMessage"}},
          {{"expect_agent_state":"beam count=2"}},
          {{"expect_agent_state":"beam names="}},
          {{"step":"sleep_ms","ms":1}},
          {{"disconnect":true}},
          {{"reconnect":true}},
          {{"expect_reply":"REGISTER"}},
          {{"expect_client_register":true}},
          {{"send_fixture":"team/update"}},
          {{"expect_agent_state":"team members=2"}}
        ]}}"#,
        hex = hex_of(&reset)
    );
    let report = run_text(&text);
    assert!(report.ok(), "{report}");
    assert_eq!(report.steps.len(), 15);
    assert_eq!(report.passed(), 15);
    assert_eq!(report.failed(), 0);
    assert!(report.summary().contains("15/15 steps passed"));
    assert!(!format!("{report}").contains("FAIL"));
}

#[test]
fn send_raw_reads_files_and_honours_decodable() {
    let file = run_text(
        r#"{"steps":[
          {"expect_client_register":true},
          {"step":"send_raw","file":"beam/display_second.bin"},
          {"expect_agent_state":"beam names=nether-gate"},
          {"expect_reply":"lunarclient.apollo.beam.v1.DisplayBeaconBeamMessage"}
        ]}"#,
    );
    assert!(file.ok(), "{file}");

    // Undecodable bytes pass only when the step says they should be rejected.
    let rejected = run_text(
        r#"{"steps":[
          {"expect_client_register":true},
          {"step":"send_raw","hex":"ff ff 0a","channel":"lunar:apollo","decodable":false}
        ]}"#,
    );
    assert!(rejected.ok(), "{rejected}");

    // Decodable bytes marked `decodable=false` are a FAIL: the step claimed a reject.
    let valid = hex_of(&fs::read(fixtures_dir().join("beam/reset.bin")).unwrap());
    let surprise = run_text(&format!(
        r#"{{"steps":[
          {{"expect_client_register":true}},
          {{"step":"send_raw","hex":"{valid}","channel":"lunar:apollo","decodable":false}}
        ]}}"#
    ));
    assert_eq!(surprise.failed(), 1);
    assert!(surprise.steps[1].detail.contains("expects a rejected payload"), "{surprise}");
}

#[test]
fn json_only_intersection_routes_json_and_updates_state() {
    let report = run_text(
        r#"{"steps":[
          {"step":"expect_client_register","channels":["apollo:json"]},
          {"send_fixture":"chat/display_tabs"},
          {"expect_reply":"lunarclient.apollo.chat.v1.DisplayChatTabsMessage"},
          {"expect_agent_state":"chat tabs=1"},
          {"send_fixture":"team/update"},
          {"expect_agent_state":"team members=2"},
          {"expect_agent_state":"team players=~Blake"}
        ]}"#,
    );
    assert!(report.ok(), "{report}");
    assert!(report.steps[1].detail.contains("out apollo:json"), "{report}");

    // A binary-only family has no route over a JSON-only intersection.
    let no_route = run_text(
        r#"{"steps":[
          {"step":"expect_client_register","channels":["apollo:json"]},
          {"send_fixture":"border/display"}
        ]}"#,
    );
    assert_eq!(no_route.failed(), 1);
    assert!(no_route.steps[1].detail.contains("no route"), "{no_route}");
}

#[test]
fn verbose_keeps_the_per_step_wire_trace() {
    let script = parse(
        r#"{"steps":[
          {"expect_client_register":true},
          {"send_fixture":"beam/display"}
        ]}"#,
    )
    .unwrap();
    let quiet = run_script(&script, &RunOptions::default());
    assert!(quiet.steps[1].trace.is_empty());
    let verbose = run_script(
        &script,
        &RunOptions {
            agent: AgentMode::InProcess,
            verbose: true,
        },
    );
    assert!(!verbose.steps[1].trace.is_empty());
    assert!(
        verbose.steps[1].trace[0].contains("lunar:apollo"),
        "{:?}",
        verbose.steps[1].trace
    );
}

// -- failure reporting ------------------------------------------------------------------------

#[test]
fn failure_report_names_the_step_and_both_values() {
    let report = run_text(
        r#"{"steps":[
          {"expect_client_register":true},
          {"send_fixture":"team/update"},
          {"expect_agent_state":"team members=5"},
          {"expect_agent_state":"team members=2"}
        ]}"#,
    );
    assert!(!report.ok());
    assert_eq!(report.passed(), 3);
    assert_eq!(report.failed(), 1);
    let failed = report.steps.iter().find(|step| !step.ok).unwrap();
    assert_eq!(failed.index, 3);
    assert_eq!(failed.name, "expect_agent_state");
    assert_eq!(failed.label, "expect_agent_state team members=5");
    assert!(
        failed.detail.contains("team.members=\"2\""),
        "detail={}",
        failed.detail
    );
    assert!(
        failed.detail.contains("expected \"5\""),
        "detail={}",
        failed.detail
    );
    let rendered = format!("{report}");
    assert!(
        rendered.contains("FAIL  3  expect_agent_state team members=5"),
        "{rendered}"
    );
    assert!(rendered.contains("PASS  4  expect_agent_state team members=2"), "{rendered}");
    assert!(
        report.summary().contains("3/4 steps passed, 1 failed"),
        "{}",
        report.summary()
    );
}

#[test]
fn unregistered_and_disconnected_steps_fail_with_a_reason() {
    let unregistered = run_text(r#"{"steps":[{"send_fixture":"team/update"}]}"#);
    assert_eq!(unregistered.failed(), 1);
    assert!(
        unregistered.steps[0].detail.contains("has not registered"),
        "{}",
        unregistered.steps[0].detail
    );

    let disconnected = run_text(
        r#"{"steps":[
          {"expect_client_register":true},
          {"disconnect":true},
          {"disconnect":true}
        ]}"#,
    );
    assert_eq!(disconnected.failed(), 1);
    assert_eq!(disconnected.steps[1].ok, true);
    assert!(disconnected.steps[2].detail.contains("already disconnected"));

    let reconnect_while_connected = run_text(
        r#"{"steps":[
          {"expect_client_register":true},
          {"reconnect":true}
        ]}"#,
    );
    assert_eq!(reconnect_while_connected.failed(), 1);
    assert!(reconnect_while_connected.steps[1].detail.contains("disconnect first"));
}

#[test]
fn probe_and_reply_misses_are_reported() {
    let probe = run_text(r#"{"steps":[{"expect_agent_state":"team bogus=1"}]}"#);
    assert_eq!(probe.failed(), 1);
    assert!(
        probe.steps[0].detail.contains("no probe 'bogus' for module 'team'"),
        "{}",
        probe.steps[0].detail
    );

    let reply = run_text(
        r#"{"steps":[
          {"expect_client_register":true},
          {"expect_reply":"lunarclient.apollo.waypoint.v1.DisplayWaypointMessage"}
        ]}"#,
    );
    assert_eq!(reply.failed(), 1);
    assert!(
        reply.steps[1].detail.contains("no outbound message matching"),
        "{}",
        reply.steps[1].detail
    );

    // Substring expectations report both the actual value and the needle.
    let substring = run_text(
        r#"{"steps":[
          {"expect_client_register":true},
          {"send_fixture":"team/update"},
          {"expect_agent_state":"team players=~Nobody"}
        ]}"#,
    );
    assert_eq!(substring.failed(), 1);
    assert!(
        substring.steps[2].detail.contains("expected to contain \"Nobody\""),
        "{}",
        substring.steps[2].detail
    );
}

#[test]
fn external_agent_mode_is_reported_as_not_driven() {
    let script = parse(r#"{"steps":[{"expect_client_register":true}]}"#).unwrap();
    let report = run_script(
        &script,
        &RunOptions {
            agent: AgentMode::ExternalDll(PathBuf::from("ojbs_agent.dll")),
            verbose: false,
        },
    );
    assert!(report.ok());
    assert!(report.agent.contains("not driven"), "{}", report.agent);
    assert!(
        report.summary().contains("agent=external dll ojbs_agent.dll (not driven)"),
        "{}",
        report.summary()
    );
}

// -- example scenarios ------------------------------------------------------------------------

#[test]
fn example_scenarios_are_all_green() {
    let mut files: Vec<PathBuf> = fs::read_dir(scenarios_dir())
        .expect("scenarios dir")
        .map(|entry| entry.unwrap().path())
        .filter(|path| path.extension().and_then(|e| e.to_str()) == Some("json"))
        .collect();
    files.sort();
    let names: Vec<String> = files
        .iter()
        .map(|path| path.file_stem().unwrap().to_string_lossy().into_owned())
        .collect();
    for expected in [
        "handshake",
        "team_update",
        "waypoint_display_reset",
        "hologram",
        "chat",
        "reconnect",
    ] {
        assert!(
            names.iter().any(|name| name == expected),
            "missing example scenario {expected} (have {names:?})"
        );
    }
    assert_eq!(files.len(), 6, "unexpected scenario files: {names:?}");
    for file in files {
        let script = load_script(&file).unwrap_or_else(|e| panic!("{}: {e}", file.display()));
        let report = run_script(&script, &RunOptions::default());
        assert!(report.ok(), "{report}");
        assert!(!report.steps.is_empty());
        assert_eq!(report.name_or(script.name.as_str()), script.name);
        assert!(!format!("{report}").contains("FAIL"), "{report}");
    }
}

trait ReportName {
    fn name_or<'a>(&'a self, fallback: &'a str) -> &'a str;
}

impl ReportName for RunReport {
    fn name_or<'a>(&'a self, fallback: &'a str) -> &'a str {
        if self.scenario.is_empty() {
            fallback
        } else {
            &self.scenario
        }
    }
}

// -- CLI --------------------------------------------------------------------------------------

#[test]
fn cli_run_replays_an_example_scenario() {
    let example = scenarios_dir().join("handshake.json");
    let out = binary()
        .args(["run", example.to_str().unwrap(), "--agent", "in-process"])
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "stderr={}",
        String::from_utf8_lossy(&out.stderr)
    );
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(stdout.contains("PASS  1  expect_client_register"), "{stdout}");
    assert!(
        stdout.contains("summary: 9/9 steps passed in"),
        "{stdout}"
    );
    assert!(stdout.contains("(agent=in-process)"), "{stdout}");
}

#[test]
fn cli_run_accepts_a_directory_and_counts_steps() {
    let out = binary()
        .args(["run", scenarios_dir().to_str().unwrap()])
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "stderr={}",
        String::from_utf8_lossy(&out.stderr)
    );
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(stdout.contains("6 scenario(s),"), "{stdout}");
    assert!(stdout.contains(", 0 failed"), "{stdout}");
    assert!(!stdout.contains("FAIL"), "{stdout}");
}

#[test]
fn cli_run_fails_the_process_on_a_failed_step() {
    let path = temp_script(
        "cli-fail",
        r#"{"name":"bad","steps":[
          {"expect_client_register":true},
          {"expect_agent_state":"team members=2"}
        ]}"#,
    );
    let out = binary()
        .args(["run", path.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(!out.status.success());
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(
        stdout.contains("FAIL  2  expect_agent_state team members=2"),
        "{stdout}"
    );
    assert!(
        stdout.contains("summary: 1/2 steps passed, 1 failed"),
        "{stdout}"
    );
    let _ = fs::remove_dir_all(path.parent().unwrap());
}

#[test]
fn cli_run_validates_agent_and_arguments() {
    let help = binary().args(["run", "--help"]).output().unwrap();
    assert!(help.status.success());
    let help_text = String::from_utf8_lossy(&help.stdout);
    assert!(help_text.contains("expect_agent_state"), "{help_text}");
    assert!(help_text.contains("in-process"), "{help_text}");

    let example = scenarios_dir().join("handshake.json");
    let missing = binary()
        .args([
            "run",
            example.to_str().unwrap(),
            "--agent",
            "no-such-agent.dll",
        ])
        .output()
        .unwrap();
    assert!(!missing.status.success());
    assert!(
        String::from_utf8_lossy(&missing.stderr).contains("not a file"),
        "{}",
        String::from_utf8_lossy(&missing.stderr)
    );

    let no_target = binary().arg("run").output().unwrap();
    assert!(!no_target.status.success());

    // A real file in the --agent slot is accepted and reported as not driven.
    let dir = temp_dir("agent-dll");
    let dll = dir.join("ojbs_agent.dll");
    fs::write(&dll, b"not a real dll").unwrap();
    let external = binary()
        .args([
            "run",
            example.to_str().unwrap(),
            "--agent",
            dll.to_str().unwrap(),
        ])
        .output()
        .unwrap();
    assert!(
        external.status.success(),
        "stderr={}",
        String::from_utf8_lossy(&external.stderr)
    );
    let stdout = String::from_utf8_lossy(&external.stdout);
    assert!(stdout.contains("not driven"), "{stdout}");
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn cli_run_verbose_prints_the_wire_trace() {
    let example = scenarios_dir().join("handshake.json");
    let out = binary()
        .args(["run", example.to_str().unwrap(), "--verbose"])
        .output()
        .unwrap();
    assert!(out.status.success());
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(stdout.contains("out REGISTER channels="), "{stdout}");
    assert!(stdout.contains("type=lunarclient.apollo.beam.v1.DisplayBeaconBeamMessage"), "{stdout}");
}

#[test]
fn scenario_files_resolve_relative_to_their_directory() {
    // A scenario in a temp directory with its own fixtures/ subdirectory.
    let dir = temp_dir("local-fixtures");
    fs::create_dir_all(dir.join("fixtures/mine")).unwrap();
    let beam = fs::read(fixtures_dir().join("beam/display.bin")).unwrap();
    fs::write(dir.join("fixtures/mine/display.bin"), &beam).unwrap();
    fs::write(dir.join("fixtures/index.json"), b"{}").unwrap();
    let scenario = dir.join("local.json");
    fs::write(
        &scenario,
        r#"{"steps":[{"expect_client_register":true},{"send_fixture":"mine/display"}]}"#,
    )
    .unwrap();
    let script = load_script(&scenario).unwrap();
    let report = run_script(&script, &RunOptions::default());
    assert!(report.ok(), "{report}");
    assert!(Path::new(&scenario).is_file());
    let _ = fs::remove_dir_all(&dir);
}
