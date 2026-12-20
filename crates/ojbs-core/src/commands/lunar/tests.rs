//! Tests for the Lunar client-command port: catalog invariants, parser conformance
//! (every command and argument kind), dispatch stubs, SkyBlock bang pack and completion.

use super::action::{FpsDataAction, ItemModelAction, LunarAction, SkyblockAction};
use super::catalog::{CLIENT_COMMANDS, SKYBLOCK_COMMANDS};
use super::model::{
    ArgKind, ArgSpec, ArgValue, CommandDef, CommandOrigin, Invocation, Subcommand, COMMAND_PREFIX,
};
use super::parser::{
    parse_duration, LunarParse, LunarParseError, SkyblockInvocation, SkyblockParse,
};
use super::registry::{LunarRegistry, SkyblockRegistry};

const PLAYERS: &[&str] = &["Notch", "jeb_", "Dinnerbone"];

fn client() -> LunarRegistry<'static> {
    LunarRegistry::client()
}

fn bang() -> SkyblockRegistry<'static> {
    SkyblockRegistry::default()
}

fn parse_ok(line: &str) -> Invocation {
    match client().parse(line) {
        LunarParse::Invocation(invocation) => invocation,
        other => panic!("expected {line:?} to parse, got {other:?}"),
    }
}

fn parse_err(line: &str) -> LunarParseError {
    match client().parse(line) {
        LunarParse::Error { error, .. } => error,
        other => panic!("expected {line:?} to fail, got {other:?}"),
    }
}

fn dispatch(line: &str) -> LunarAction {
    let invocation = parse_ok(line);
    client().dispatch(&invocation)
}

fn bang_ok(line: &str) -> SkyblockInvocation {
    match bang().parse(line) {
        SkyblockParse::Invocation(invocation) => invocation,
        other => panic!("expected {line:?} to parse, got {other:?}"),
    }
}

fn bang_err(line: &str) -> LunarParseError {
    match bang().parse(line) {
        SkyblockParse::Error { error, .. } => error,
        other => panic!("expected {line:?} to fail, got {other:?}"),
    }
}

fn suggest(line: &str) -> Vec<String> {
    client()
        .suggest(line, PLAYERS)
        .into_iter()
        .map(|suggestion| suggestion.value)
        .collect()
}

fn bang_suggest(line: &str) -> Vec<String> {
    bang()
        .suggest(line, PLAYERS)
        .into_iter()
        .map(|suggestion| suggestion.value)
        .collect()
}

/// A token that satisfies `spec`.
fn sample(kind: ArgKind, spec: &ArgSpec) -> &'static str {
    match kind {
        ArgKind::String => "x",
        ArgKind::Greedy => "x",
        ArgKind::Int => "1",
        ArgKind::Double => "1.5",
        ArgKind::Duration => "1s",
        ArgKind::Player => "Notch",
        ArgKind::Enum => spec
            .suggestions
            .first()
            .copied()
            .expect("enum arguments have values"),
    }
}

/// The argument list of the first branch (following first subcommands).
fn leaf(def: &CommandDef) -> (&'static [ArgSpec], &'static [Subcommand]) {
    let mut args = def.args;
    let mut subs = def.subcommands;
    while let Some(sub) = subs.first() {
        args = sub.args;
        subs = sub.subcommands;
    }
    (args, subs)
}

/// Shortest valid line for `def`, following its first subcommand branch.
fn minimal_line(def: &CommandDef) -> String {
    let mut line = format!("/{}", def.name);
    append_minimal(&mut line, def.args, def.subcommands);
    line
}

fn append_minimal(line: &mut String, args: &[ArgSpec], subs: &[Subcommand]) {
    if let Some(sub) = subs.first() {
        line.push(' ');
        line.push_str(sub.name);
        append_minimal(line, sub.args, sub.subcommands);
        return;
    }
    for spec in args {
        if !spec.required {
            break;
        }
        line.push(' ');
        line.push_str(sample(spec.kind, spec));
    }
}

/// Longest valid line for `def` before a greedy tail.
fn maximal_line(def: &CommandDef) -> String {
    let mut line = format!("/{}", def.name);
    append_maximal(&mut line, def.args, def.subcommands);
    line
}

fn append_maximal(line: &mut String, args: &[ArgSpec], subs: &[Subcommand]) {
    if let Some(sub) = subs.first() {
        line.push(' ');
        line.push_str(sub.name);
        append_maximal(line, sub.args, sub.subcommands);
        return;
    }
    for spec in args {
        if spec.kind == ArgKind::Greedy {
            break;
        }
        line.push(' ');
        line.push_str(sample(spec.kind, spec));
    }
}

// --- catalog invariants ----------------------------------------------------------------

#[test]
fn catalog_has_the_documented_counts() {
    let modern = CLIENT_COMMANDS
        .iter()
        .filter(|def| def.origin == CommandOrigin::Modern)
        .count();
    assert_eq!(modern, 19, "19 modern ClientCommand registrations");
    assert_eq!(SKYBLOCK_COMMANDS.len(), 15, "15 commands in the bang pack");
    assert!(CLIENT_COMMANDS
        .iter()
        .any(|def| def.origin == CommandOrigin::Legacy));
}

#[test]
fn modern_command_names_match_the_inventory() {
    let mut modern: Vec<&str> = CLIENT_COMMANDS
        .iter()
        .filter(|def| def.origin == CommandOrigin::Modern)
        .map(|def| def.name)
        .collect();
    modern.sort_unstable();
    assert_eq!(
        modern,
        vec![
            "chatwaypointblacklist",
            "disconnectprofile",
            "lcdwp",
            "lcfpsdata",
            "lcheapdump",
            "lcitem",
            "lcpv",
            "lcstartfpsdata",
            "lcstopfpsdata",
            "lctiers",
            "pv",
            "route",
            "sendcoords",
            "tabsim",
            "testcmd",
            "testfps",
            "testfpscategories",
            "testopti",
            "warp",
        ]
    );
}

#[test]
fn skyblock_command_names_match_the_inventory() {
    let names: Vec<&str> = SKYBLOCK_COMMANDS.iter().map(|def| def.name).collect();
    assert_eq!(
        names,
        vec![
            "warp",
            "partytransfer",
            "invite",
            "allinvite",
            "kick",
            "coords",
            "boop",
            "coinflip",
            "eightball",
            "dice",
            "fps",
            "ping",
            "queueinstance",
            "time",
            "tps",
        ]
    );
}

#[test]
fn legacy_roots_are_registered() {
    let legacy: Vec<&str> = CLIENT_COMMANDS
        .iter()
        .filter(|def| def.origin == CommandOrigin::Legacy)
        .map(|def| def.name)
        .collect();
    for expected in [
        "lc_waypoint_chat",
        "lc_upload_screenshot",
        "lc_upload_screenshot_tweet",
        "lc_upload_screenshot_copy",
        "lc_upload_screenshot_delete",
        "locraw",
        "sbdm-water",
        "sbdm-graph",
        "sbdm",
        "publish",
    ] {
        assert!(legacy.contains(&expected), "missing legacy root {expected}");
    }
}

#[test]
fn names_and_aliases_are_unique() {
    let mut seen = std::collections::BTreeSet::new();
    for def in CLIENT_COMMANDS {
        assert!(seen.insert(def.name), "duplicate command {}", def.name);
        for alias in def.aliases {
            assert!(seen.insert(*alias), "duplicate alias {alias}");
        }
    }
    let mut seen = std::collections::BTreeSet::new();
    for def in SKYBLOCK_COMMANDS {
        assert!(seen.insert(def.name), "duplicate command {}", def.name);
        for alias in def.aliases {
            assert!(seen.insert(alias.name), "duplicate alias {}", alias.name);
        }
    }
}

#[test]
fn argument_shapes_are_well_formed() {
    fn check(args: &[ArgSpec], subs: &[Subcommand], context: &str) {
        assert!(
            args.is_empty() || subs.is_empty(),
            "{context}: args and subcommands cannot mix at one level"
        );
        let mut optional_seen = false;
        for (index, spec) in args.iter().enumerate() {
            if spec.required {
                assert!(
                    !optional_seen,
                    "{context}: required <{}> follows an optional argument",
                    spec.name
                );
            } else {
                optional_seen = true;
            }
            if spec.kind == ArgKind::Greedy {
                assert_eq!(
                    index,
                    args.len() - 1,
                    "{context}: greedy argument must be terminal"
                );
            }
            if spec.kind == ArgKind::Enum {
                assert!(!spec.suggestions.is_empty(), "{context}: enum without values");
                let mut values = std::collections::BTreeSet::new();
                for value in spec.suggestions {
                    assert!(values.insert(*value), "{context}: duplicate enum value");
                }
            }
        }
        let mut names = std::collections::BTreeSet::new();
        for sub in subs {
            assert!(names.insert(sub.name), "{context}: duplicate subcommand");
            check(sub.args, sub.subcommands, sub.name);
        }
    }
    for def in CLIENT_COMMANDS {
        check(def.args, def.subcommands, def.name);
    }
}

#[test]
fn catalog_exercises_every_argument_kind() {
    fn walk(args: &[ArgSpec], subs: &[Subcommand], kinds: &mut Vec<ArgKind>) {
        for spec in args {
            if !kinds.contains(&spec.kind) {
                kinds.push(spec.kind);
            }
        }
        for sub in subs {
            walk(sub.args, sub.subcommands, kinds);
        }
    }
    let mut kinds = Vec::new();
    for def in CLIENT_COMMANDS {
        walk(def.args, def.subcommands, &mut kinds);
    }
    for kind in [
        ArgKind::String,
        ArgKind::Greedy,
        ArgKind::Int,
        ArgKind::Double,
        ArgKind::Duration,
        ArgKind::Player,
        ArgKind::Enum,
    ] {
        assert!(kinds.contains(&kind), "no command uses {kind:?}");
    }
}

#[test]
fn definitions_carry_usage_summary_and_feedback() {
    for def in CLIENT_COMMANDS {
        assert!(!def.summary.is_empty(), "{}", def.name);
        assert!(
            def.usage.starts_with(COMMAND_PREFIX),
            "{} usage does not start with the prefix: {}",
            def.name,
            def.usage
        );
        assert!(
            def.feedback.iter().all(|key| !key.is_empty()),
            "{} has an empty feedback key",
            def.name
        );
    }
    for def in SKYBLOCK_COMMANDS {
        assert!(!def.summary.is_empty(), "{}", def.name);
    }
}

#[test]
fn queue_instance_aliases_cover_every_floor_and_tier() {
    let command = SKYBLOCK_COMMANDS
        .iter()
        .find(|command| command.name == "queueinstance")
        .unwrap();
    assert_eq!(command.aliases.len(), 19);
    let names: Vec<&str> = command.aliases.iter().map(|alias| alias.name).collect();
    for expected in ["f1", "f7", "m1", "m7", "t1", "t5"] {
        assert!(names.contains(&expected), "missing alias {expected}");
    }
    // Every alias names a concrete instance; the bare command names none.
    assert!(command
        .aliases
        .iter()
        .all(|alias| matches!(alias.action, Some(SkyblockAction::QueueInstance(Some(_))))));
    assert_eq!(command.action, SkyblockAction::QueueInstance(None));
}

// --- parser: generic conformance -------------------------------------------------------

#[test]
fn every_client_command_parses_its_minimal_shape() {
    let registry = client();
    for def in CLIENT_COMMANDS {
        let line = minimal_line(def);
        match registry.parse(&line) {
            LunarParse::Invocation(invocation) => {
                assert_eq!(invocation.command, def.name, "{line}");
                let action = registry.dispatch(&invocation);
                assert!(
                    !matches!(action, LunarAction::Unwired),
                    "{} has no action for {line}",
                    def.name
                );
            }
            other => panic!("{} did not parse ({line}): {other:?}", def.name),
        }
    }
}

#[test]
fn non_greedy_commands_reject_extra_arguments() {
    let registry = client();
    for def in CLIENT_COMMANDS {
        let (args, _) = leaf(def);
        if args.iter().any(|spec| spec.kind == ArgKind::Greedy) {
            continue;
        }
        let line = format!("{} extra", maximal_line(def));
        match registry.parse(&line) {
            LunarParse::Error {
                error: LunarParseError::TooManyArguments { .. },
                ..
            } => {}
            other => panic!("{} accepted an extra argument: {other:?}", def.name),
        }
    }
}

#[test]
fn required_arguments_are_enforced() {
    for def in CLIENT_COMMANDS {
        let (args, _) = leaf(def);
        if !args.iter().any(|spec| spec.required) {
            continue;
        }
        let line = minimal_line(def);
        let (shortened, _) = line.rsplit_once(' ').unwrap();
        match client().parse(shortened) {
            LunarParse::Error {
                error: LunarParseError::MissingArgument { .. },
                ..
            } => {}
            other => panic!(
                "{} accepted a missing required argument ({shortened}): {other:?}",
                def.name
            ),
        }
    }
}

// --- parser: Lunar rules ---------------------------------------------------------------

#[test]
fn parser_needs_the_slash_prefix() {
    for line in ["", "warp", "!warp", " /warp", ".warp"] {
        assert_eq!(client().parse(line), LunarParse::NotACommand, "{line:?}");
    }
    assert_eq!(client().parse("/"), LunarParse::NotACommand);
    assert_eq!(client().parse("/   "), LunarParse::NotACommand);
}

#[test]
fn command_names_are_case_sensitive() {
    assert_eq!(
        client().parse("/Warp"),
        LunarParse::Unknown {
            name: "Warp".to_string()
        }
    );
    assert!(matches!(
        client().parse("/warp Hub"),
        LunarParse::Invocation(_)
    ));
}

#[test]
fn double_slash_is_just_an_unknown_name() {
    assert_eq!(
        client().parse("//warp"),
        LunarParse::Unknown {
            name: "/warp".to_string()
        }
    );
}

#[test]
fn tokenising_is_whitespace_only() {
    let invocation = parse_ok("/pv \t Notch  ");
    assert_eq!(invocation.string("name"), Some("Notch"));
    // No quote handling: quotes are ordinary characters, so the second word is extra.
    assert_eq!(
        parse_err("/pv \"two words\""),
        LunarParseError::TooManyArguments { extra: 1 }
    );
    assert_eq!(
        parse_ok("/testcmd greedy \"a b\"").string("value"),
        Some("\"a b\"")
    );
}

#[test]
fn greedy_preserves_inner_spacing_and_is_terminal() {
    let invocation = parse_ok("/testcmd greedy   a   b  ");
    assert_eq!(invocation.string("value"), Some("a   b"));
    // Greedy absorbs what would otherwise be extra arguments.
    assert_eq!(
        parse_ok("/testcmd greedy a b c").string("value"),
        Some("a b c")
    );
}

#[test]
fn enum_arguments_match_exactly() {
    assert!(matches!(
        parse_ok("/sendcoords party").arg("mode").unwrap().value,
        ArgValue::Enum("party")
    ));
    assert!(matches!(
        parse_err("/sendcoords PARTY"),
        LunarParseError::UnknownEnumValue { .. }
    ));
    assert!(matches!(
        parse_err("/tabsim party"),
        LunarParseError::UnknownEnumValue { .. }
    ));
}

#[test]
fn integer_arguments_parse_signed_32_bit() {
    assert_eq!(parse_ok("/tabsim PARTY 250").int("count"), Some(250));
    assert_eq!(parse_ok("/tabsim PARTY -2").int("count"), Some(-2));
    assert!(matches!(
        parse_err("/tabsim PARTY 2147483648"),
        LunarParseError::InvalidInteger { .. }
    ));
    assert!(matches!(
        parse_err("/tabsim PARTY x"),
        LunarParseError::InvalidInteger { .. }
    ));
}

#[test]
fn double_arguments_parse() {
    assert_eq!(parse_ok("/testcmd double 2.5").double("value"), Some(2.5));
    assert_eq!(parse_ok("/testcmd double -0.25").double("value"), Some(-0.25));
    assert!(matches!(
        parse_err("/testcmd double nope"),
        LunarParseError::InvalidDouble { .. }
    ));
}

#[test]
fn duration_arguments_cover_every_suffix() {
    for (token, millis) in [
        ("5", 5_000),
        ("5s", 5_000),
        ("2m", 120_000),
        ("3h", 10_800_000),
        ("1d", 86_400_000),
        ("0s", 0),
    ] {
        assert_eq!(parse_duration(token).unwrap(), millis, "{token}");
        assert_eq!(
            parse_ok(&format!("/testcmd time {token}")).duration("value"),
            Some(millis),
            "{token}"
        );
    }
    for token in ["", "s", "5w", "5S", "5ss", "-1s", "999999999999999999d"] {
        assert_eq!(
            parse_duration(token),
            Err(LunarParseError::InvalidDuration {
                token: token.to_string()
            }),
            "{token}"
        );
    }
}

#[test]
fn player_arguments_keep_the_typed_token() {
    let invocation = parse_ok("/chatwaypointblacklist Notch");
    assert_eq!(
        invocation.arg("username").unwrap().value,
        ArgValue::Player("Notch".to_string())
    );
}

#[test]
fn missing_and_extra_arguments_fail() {
    assert_eq!(
        parse_err("/pv"),
        LunarParseError::MissingArgument {
            name: "name",
            kind: ArgKind::Player
        }
    );
    assert_eq!(parse_err("/pv a b"), LunarParseError::TooManyArguments { extra: 1 });
    assert_eq!(
        parse_err("/testcmd word"),
        LunarParseError::MissingArgument {
            name: "value",
            kind: ArgKind::String
        }
    );
    assert_eq!(parse_err("/testcmd"), LunarParseError::MissingSubcommand);
    assert_eq!(parse_err("/route"), LunarParseError::MissingSubcommand);
    assert_eq!(
        parse_err("/testcmd nope"),
        LunarParseError::UnknownSubcommand {
            token: "nope".to_string()
        }
    );
    assert_eq!(
        parse_err("/route nope"),
        LunarParseError::UnknownSubcommand {
            token: "nope".to_string()
        }
    );
    assert_eq!(
        parse_err("/sbdm metalDetector"),
        LunarParseError::MissingSubcommand
    );
}

#[test]
fn nested_subcommands_parse_in_order() {
    let invocation = parse_ok("/sbdm metalDetector generate a b");
    assert_eq!(invocation.path, vec!["metalDetector", "generate"]);
    assert_eq!(invocation.string("args"), Some("a b"));
}

#[test]
fn subcommand_usage_renders_arguments() {
    let route = CLIENT_COMMANDS
        .iter()
        .find(|def| def.name == "route")
        .unwrap();
    assert_eq!(route.subcommands[0].usage(), "help [args]");
    let testcmd = CLIENT_COMMANDS
        .iter()
        .find(|def| def.name == "testcmd")
        .unwrap();
    assert_eq!(testcmd.subcommands[3].usage(), "int <value>");
}

#[test]
fn optional_arguments_may_be_omitted() {
    for line in [
        "/warp",
        "/warp hub",
        "/lctiers",
        "/lcfpsdata",
        "/lcfpsdata local",
        "/lcdwp",
        "/lcdwp deleteall",
        "/lcstartfpsdata",
        "/lcstartfpsdata rolling 5",
    ] {
        assert!(
            matches!(client().parse(line), LunarParse::Invocation(_)),
            "{line}"
        );
    }
}

// --- dispatch stubs --------------------------------------------------------------------

#[test]
fn warp_and_sendcoords_map_to_chat_actions() {
    assert_eq!(
        dispatch("/warp hub"),
        LunarAction::SendChat("/warp hub".to_string())
    );
    assert_eq!(dispatch("/warp"), LunarAction::SendChat("/warp".to_string()));
    assert_eq!(
        dispatch("/sendcoords party"),
        LunarAction::SendCoords {
            mode: Some("party")
        }
    );
    assert_eq!(
        dispatch("/sendcoords"),
        LunarAction::SendCoords { mode: None }
    );
}

#[test]
fn profile_commands_share_the_viewer_action() {
    assert_eq!(
        dispatch("/pv Notch"),
        LunarAction::OpenProfile {
            name: "Notch".to_string()
        }
    );
    assert_eq!(
        dispatch("/lcpv Notch"),
        LunarAction::OpenProfile {
            name: "Notch".to_string()
        }
    );
}

#[test]
fn tier_lookup_keeps_the_optional_name() {
    assert_eq!(
        dispatch("/lctiers"),
        LunarAction::LookupTiers { username: None }
    );
    assert_eq!(
        dispatch("/lctiers Notch"),
        LunarAction::LookupTiers {
            username: Some("Notch".to_string())
        }
    );
}

#[test]
fn tabsim_binds_kind_and_count() {
    assert_eq!(
        dispatch("/tabsim PARTY"),
        LunarAction::SimulateTabs {
            kind: "PARTY",
            count: 1
        }
    );
    assert_eq!(
        dispatch("/tabsim PARTY 3"),
        LunarAction::SimulateTabs {
            kind: "PARTY",
            count: 3
        }
    );
}

#[test]
fn route_binds_subcommand_and_tail() {
    assert_eq!(
        dispatch("/route help"),
        LunarAction::Route {
            subcommand: "help",
            tail: String::new()
        }
    );
    assert_eq!(
        dispatch("/route meta hidden true"),
        LunarAction::Route {
            subcommand: "meta",
            tail: "hidden true".to_string()
        }
    );
}

#[test]
fn fps_debug_actions() {
    assert_eq!(
        dispatch("/lcfpsdata"),
        LunarAction::FpsData(FpsDataAction::Query { local: false })
    );
    assert_eq!(
        dispatch("/lcfpsdata local"),
        LunarAction::FpsData(FpsDataAction::Query { local: true })
    );
    assert_eq!(
        dispatch("/lcstartfpsdata constant"),
        LunarAction::FpsData(FpsDataAction::StartConstant)
    );
    assert_eq!(
        dispatch("/lcstartfpsdata rolling 10"),
        LunarAction::FpsData(FpsDataAction::StartRolling { length: 10 })
    );
    assert_eq!(
        dispatch("/lcstopfpsdata local"),
        LunarAction::FpsData(FpsDataAction::Stop { local: true })
    );
    assert_eq!(
        dispatch("/lcheapdump all"),
        LunarAction::HeapDump { all: true }
    );
    assert_eq!(dispatch("/lcheapdump"), LunarAction::HeapDump { all: false });
}

#[test]
fn optimization_and_fps_tests() {
    assert_eq!(
        dispatch("/testopti foo"),
        LunarAction::TestOptimization {
            name: "foo".to_string()
        }
    );
    assert_eq!(
        dispatch("/testfps"),
        LunarAction::TestFps { categories: false }
    );
    assert_eq!(
        dispatch("/testfpscategories"),
        LunarAction::TestFps { categories: true }
    );
    assert_eq!(dispatch("/disconnectprofile"), LunarAction::DisconnectProfile);
}

#[test]
fn item_model_actions() {
    assert_eq!(
        dispatch("/lcitem remove"),
        LunarAction::ItemModel(ItemModelAction::Remove)
    );
    assert_eq!(
        dispatch("/lcitem whitelist"),
        LunarAction::ItemModel(ItemModelAction::Whitelist)
    );
    assert_eq!(
        dispatch("/lcitem DIAMOND_SWORD"),
        LunarAction::ItemModel(ItemModelAction::Set("DIAMOND_SWORD".to_string()))
    );
    assert_eq!(
        dispatch("/lcitem"),
        LunarAction::Usage { command: "lcitem" }
    );
}

#[test]
fn dungeon_and_blacklist_actions() {
    assert_eq!(
        dispatch("/lcdwp deleteall"),
        LunarAction::DungeonWaypoints { delete_all: true }
    );
    assert_eq!(
        dispatch("/lcdwp"),
        LunarAction::DungeonWaypoints { delete_all: false }
    );
    assert_eq!(
        dispatch("/chatwaypointblacklist Notch"),
        LunarAction::BlacklistChatWaypoint {
            username: "Notch".to_string()
        }
    );
}

#[test]
fn testcmd_echoes_each_parser_shape() {
    assert_eq!(
        dispatch("/testcmd word hi"),
        LunarAction::EchoParsed {
            kind: ArgKind::String,
            value: ArgValue::Str("hi".to_string())
        }
    );
    assert_eq!(
        dispatch("/testcmd greedy a b"),
        LunarAction::EchoParsed {
            kind: ArgKind::Greedy,
            value: ArgValue::Greedy("a b".to_string())
        }
    );
    assert_eq!(
        dispatch("/testcmd username Notch"),
        LunarAction::EchoParsed {
            kind: ArgKind::Player,
            value: ArgValue::Player("Notch".to_string())
        }
    );
    assert_eq!(
        dispatch("/testcmd int -3"),
        LunarAction::EchoParsed {
            kind: ArgKind::Int,
            value: ArgValue::Int(-3)
        }
    );
    assert_eq!(
        dispatch("/testcmd double 2.5"),
        LunarAction::EchoParsed {
            kind: ArgKind::Double,
            value: ArgValue::Double(2.5)
        }
    );
    assert_eq!(
        dispatch("/testcmd time 2m"),
        LunarAction::EchoParsed {
            kind: ArgKind::Duration,
            value: ArgValue::Duration(120_000)
        }
    );
}

#[test]
fn legacy_roots_report_root_and_tail() {
    assert_eq!(
        dispatch("/locraw"),
        LunarAction::Legacy {
            root: "locraw",
            tail: String::new()
        }
    );
    assert_eq!(
        dispatch("/lc_upload_screenshot shot.png abc"),
        LunarAction::Legacy {
            root: "lc_upload_screenshot",
            tail: "shot.png abc".to_string()
        }
    );
    assert_eq!(
        dispatch("/sbdm-water start"),
        LunarAction::Legacy {
            root: "sbdm-water",
            tail: "start".to_string()
        }
    );
    assert_eq!(
        dispatch("/sbdm metalDetector generate"),
        LunarAction::Legacy {
            root: "sbdm",
            tail: String::new()
        }
    );
    assert_eq!(
        dispatch("/lc_waypoint_chat 1 2 3"),
        LunarAction::Legacy {
            root: "lc_waypoint_chat",
            tail: "1 2 3".to_string()
        }
    );
}

#[test]
fn dispatch_of_an_unregistered_invocation_is_safe() {
    let invocation = Invocation {
        command: "nope",
        matched: "nope".to_string(),
        path: Vec::new(),
        args: Vec::new(),
        raw: "nope".to_string(),
    };
    assert_eq!(client().dispatch(&invocation), LunarAction::Unwired);
}

// --- SkyBlock bang pack ----------------------------------------------------------------

#[test]
fn bang_pack_needs_its_prefix_and_ignores_case() {
    for line in ["warp", "/warp", ""] {
        assert_eq!(bang().parse(line), SkyblockParse::NotACommand, "{line:?}");
    }
    assert_eq!(bang().parse("!"), SkyblockParse::NotACommand);
    assert_eq!(bang_ok("!WARP").command, "warp");
    assert_eq!(bang_ok("!w").command, "warp");
    assert_eq!(bang_ok("!WARP").matched, "WARP");
}

#[test]
fn bang_aliases_resolve_to_actions() {
    assert_eq!(
        bang_ok("!w").action,
        SkyblockAction::SendChat("/p warp")
    );
    assert_eq!(bang_ok("!cf").action, SkyblockAction::CoinFlip);
    assert_eq!(bang_ok("!8ball").action, SkyblockAction::EightBall);
    assert_eq!(
        bang_ok("!f1").action,
        SkyblockAction::QueueInstance(Some("CATACOMBS_FLOOR_ONE"))
    );
    assert_eq!(
        bang_ok("!t5").action,
        SkyblockAction::QueueInstance(Some("KUUDRA_INFERNAL"))
    );
    assert_eq!(
        bang_ok("!queueinstance").action,
        SkyblockAction::QueueInstance(None)
    );
}

#[test]
fn bang_player_arguments_parse() {
    let invocation = bang_ok("!invite Notch");
    assert_eq!(
        invocation.action,
        SkyblockAction::SendChat("/p invite {player}")
    );
    assert_eq!(
        invocation.args[0].value,
        ArgValue::Player("Notch".to_string())
    );
    assert_eq!(bang_ok("!boop Notch").string("player"), Some("Notch"));
    assert_eq!(
        bang_ok("!boop Notch").action,
        SkyblockAction::SendChat("/boop {player}")
    );
    assert!(matches!(
        bang_err("!invite"),
        LunarParseError::MissingArgument { .. }
    ));
    assert!(matches!(
        bang_err("!invite a b"),
        LunarParseError::TooManyArguments { .. }
    ));
}

#[test]
fn bang_dice_takes_optional_sides() {
    let invocation = bang_ok("!dice");
    assert_eq!(invocation.action, SkyblockAction::Dice);
    assert!(invocation.args.is_empty());
    assert_eq!(bang_ok("!roll 20").int("sides"), Some(20));
    assert!(matches!(
        bang_err("!dice x"),
        LunarParseError::InvalidInteger { .. }
    ));
}

#[test]
fn bang_every_command_and_alias_parses() {
    for command in SKYBLOCK_COMMANDS {
        let mut line = format!("!{}", command.name);
        for spec in command.args {
            if spec.required {
                line.push(' ');
                line.push_str(sample(spec.kind, spec));
            }
        }
        assert!(
            matches!(bang().parse(&line), SkyblockParse::Invocation(_)),
            "{line}"
        );
        for alias in command.aliases {
            let mut line = format!("!{}", alias.name);
            for spec in command.args {
                if spec.required {
                    line.push(' ');
                    line.push_str(sample(spec.kind, spec));
                }
            }
            match bang().parse(&line) {
                SkyblockParse::Invocation(invocation) => {
                    assert_eq!(invocation.command, command.name, "{line}");
                    assert_eq!(
                        invocation.action,
                        alias.action.unwrap_or(command.action),
                        "{line}"
                    );
                }
                other => panic!("{line} did not parse: {other:?}"),
            }
        }
    }
}

#[test]
fn bang_prefix_is_configurable() {
    let registry = SkyblockRegistry::with_prefix(SKYBLOCK_COMMANDS, '$');
    assert!(matches!(
        registry.parse("$warp"),
        SkyblockParse::Invocation(_)
    ));
    assert_eq!(registry.parse("!warp"), SkyblockParse::NotACommand);
    assert_eq!(registry.prefix(), '$');
}

#[test]
fn bang_registry_finds_names_and_aliases() {
    let registry = bang();
    let found = registry.find("f1").unwrap();
    assert!(found.alias);
    assert_eq!(
        found.action,
        SkyblockAction::QueueInstance(Some("CATACOMBS_FLOOR_ONE"))
    );
    let found = registry.find("warp").unwrap();
    assert!(!found.alias);
    assert_eq!(found.action, SkyblockAction::SendChat("/p warp"));
    assert!(registry.find("nope").is_none());
}

// --- completion ------------------------------------------------------------------------

#[test]
fn completion_offers_command_names_by_prefix() {
    let all = suggest("/");
    assert!(all.contains(&"warp".to_string()));
    assert!(all.contains(&"testcmd".to_string()));
    assert_eq!(suggest("/wa"), vec!["warp"]);
    assert!(suggest("/W").is_empty(), "literals are case-sensitive");
}

#[test]
fn completion_walks_enum_arguments() {
    assert_eq!(
        suggest("/sendcoords "),
        vec!["all", "coop", "guild", "officer", "party"]
    );
    assert_eq!(suggest("/sendcoords p"), vec!["party"]);
    assert!(suggest("/sendcoords nope").is_empty());
}

#[test]
fn completion_follows_subcommand_branches() {
    assert_eq!(
        suggest("/testcmd "),
        vec!["double", "greedy", "int", "time", "username", "word"]
    );
    assert_eq!(suggest("/testcmd time "), vec!["d", "h", "m", "s"]);
    assert_eq!(
        suggest("/testcmd time 30"),
        vec!["30d", "30h", "30m", "30s"]
    );
    assert!(suggest("/testcmd nope").is_empty());
}

#[test]
fn completion_suggests_players_for_player_args() {
    assert_eq!(
        suggest("/chatwaypointblacklist "),
        vec!["Dinnerbone", "Notch", "jeb_"]
    );
    // Player filtering is case-insensitive; literals are not.
    assert_eq!(suggest("/chatwaypointblacklist n"), vec!["Notch"]);
    assert_eq!(suggest("/chatwaypointblacklist j"), vec!["jeb_"]);
    // Duplicates collapse.
    let values: Vec<String> = client()
        .suggest("/chatwaypointblacklist ", &["Notch", "Notch"])
        .into_iter()
        .map(|suggestion| suggestion.value)
        .collect();
    assert_eq!(values, vec!["Notch"]);
}

#[test]
fn completion_reports_token_start() {
    assert_eq!(client().suggest("/sen", PLAYERS)[0].start, 1);
    assert_eq!(client().suggest("/sendcoords p", PLAYERS)[0].start, 12);
    assert_eq!(client().suggest("/sendcoords ", PLAYERS)[0].start, 12);
    assert_eq!(client().suggest("/warp  hub", PLAYERS).len(), 0);
}

#[test]
fn completion_stops_after_greedy_and_invalid_tokens() {
    assert!(suggest("/testcmd greedy a b").is_empty());
    assert!(suggest("/tabsim PARTY x").is_empty());
    assert!(suggest("/tabsim PARTY ").is_empty(), "integers suggest nothing");
}

#[test]
fn completion_handles_nested_subcommands() {
    assert_eq!(suggest("/sbdm "), vec!["metalDetector"]);
    assert_eq!(
        suggest("/sbdm metalDetector "),
        vec!["addLookingAt", "generate"]
    );
    assert_eq!(suggest("/sbdm metalDetector g"), vec!["generate"]);
}

#[test]
fn bang_completion_uses_the_bang_prefix() {
    let values = bang_suggest("!");
    assert!(values.contains(&"warp".to_string()));
    assert!(values.contains(&"w".to_string()));
    assert_eq!(
        bang_suggest("!invite "),
        vec!["Dinnerbone", "Notch", "jeb_"]
    );
    assert!(bang_suggest("!dice ").is_empty(), "integers suggest nothing");
}

// --- registry surface ------------------------------------------------------------------

#[test]
fn help_text_lists_every_command() {
    let registry = client();
    let help = registry.help_text();
    assert_eq!(help.len(), CLIENT_COMMANDS.len());
    for def in CLIENT_COMMANDS {
        assert!(
            help.iter().any(|line| line.starts_with(def.usage)),
            "{} missing from help",
            def.name
        );
    }
}

#[test]
fn find_is_case_sensitive_for_client_commands() {
    assert!(client().find("warp").is_some());
    assert!(client().find("Warp").is_none());
    // The bang pack lowercases its first token before matching.
    assert!(bang().find("WARP").is_some());
}

#[test]
fn ojbs_registry_still_has_its_five_commands() {
    use crate::commands::CommandRegistry;
    let registry = CommandRegistry::default();
    let names: Vec<&str> = registry.names().collect();
    assert_eq!(names, vec!["config", "help", "hud", "toggle", "waypoint"]);
}
