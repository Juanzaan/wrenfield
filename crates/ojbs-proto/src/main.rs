//! `ojbs-proto` CLI: ping a Minecraft server, decode a packet capture, replay
//! one, or convert a raw packet log into one.

use std::io::Write;
use std::path::Path;
use std::process::ExitCode;
use std::time::Duration;

use ojbs_proto::capture::{
    decode_capture, encode_capture, read_capture_file, replay_capture, MAX_CAPTURE_BYTES,
};
use ojbs_proto::import::import_raw_log;
use ojbs_proto::inspect::{capture_json, decode_records};
use ojbs_proto::mock::{self, ApolloFixture, MockConfig};
use ojbs_proto::status::{ping, StatusInfo, DEFAULT_PORT};

const USAGE: &str = "\
ojbs-proto - Minecraft 1.8.9 (protocol 47) wire layer

usage:
  ojbs-proto status <host>[:port] [--json] [--timeout <seconds>]
  ojbs-proto capture <capture> [--json]
  ojbs-proto replay <capture> [--to <file>]
  ojbs-proto import <raw-log> [--out <capture>]
  ojbs-proto mock-server [--port <port>] [--motd <text>] [--apollo-fixture <name>]... [--chat <line>]... [--keep-alive] [--online] [--username <name>] [--uuid <uuid>] [--compression-threshold <n>]
  ojbs-proto --help

status options:
  --json              print the status as JSON
  --timeout <secs>    connect/read timeout in seconds (default 5)

capture options:
  --json              print every record as one JSON document

replay options:
  --to <file>         write the re-emitted stream to a file (default: stdout)

import options:
  --out <file>        write the converted capture to a file (default: stdout)

mock-server options:
  --port <port>       listen port (default 25599, 0 picks one)
  --bind <ip>         listen address (default 127.0.0.1)
  --motd <text>       server list MOTD
  --favicon <uri>     server list favicon (data:image/png;base64,...)
  --max-players <n>   players.max in the status JSON and Join Game (default 20)
  --online-players <n>  players.online in the status JSON (default 0)
  --gamemode <0-3>    Join Game gamemode (default 1)
  --difficulty <0-3>  Join Game difficulty (default 1)
  --apollo-fixture <name>  push a lunar:apollo fixture after join (repeatable):
                      waypoint/display, team/update, title/display, hologram/display
  --chat <line>       send a chat line after join (repeatable)
  --keep-alive        send periodic keep-alives (default on)
  --no-keep-alive     disable keep-alives
  --keep-alive-interval <secs>  seconds between keep-alives (default 2)
  --script-delay <ms> delay between scripted packets after join (default 100)
  --online            verify the joinServer hash with Mojang's session server
                      (default: offline, any valid encryption response accepted)
  --username <name>   override the username in Login Success (also seeds the
                      offline UUID when --uuid is absent)
  --uuid <uuid>       override the UUID in Login Success (dashed or 32 hex)
  --compression-threshold <n>  Set Compression threshold (default 256;
                      negative keeps the packet but disables compression)
  --no-compression    omit Set Compression entirely
  --session-server <url>  session server base URL for --online (default
                      https://sessionserver.mojang.com; http:// for tests)
  --quiet             no per-connection logging

Capture format: magic b\"OJBSPCAP\", version u16 LE, then records of direction
(u8), state (u8), timestamp (u64 LE millis), length (u32 LE) and the raw packet
(varint id plus payload). A raw log is uncompressed length-prefixed frames;
handshake/status/login/play state is detected from the traffic itself.";

fn main() -> ExitCode {
    match run(std::env::args().skip(1).collect()) {
        Ok(()) => ExitCode::SUCCESS,
        Err(err) => {
            eprintln!("ojbs-proto: {err}");
            ExitCode::FAILURE
        }
    }
}

fn run(args: Vec<String>) -> Result<(), String> {
    let Some(command) = args.first() else {
        println!("{USAGE}");
        return Ok(());
    };
    match command.as_str() {
        "-h" | "--help" | "help" => {
            println!("{USAGE}");
            Ok(())
        }
        "status" => run_status(&args[1..]),
        "capture" => run_capture(&args[1..]),
        "replay" => run_replay(&args[1..]),
        "import" => run_import(&args[1..]),
        "mock-server" => run_mock_server(&args[1..]),
        other => Err(format!("unknown command {other:?} (try --help)")),
    }
}

fn run_status(args: &[String]) -> Result<(), String> {
    let mut target = None;
    let mut json = false;
    let mut timeout = Duration::from_secs(5);

    let mut index = 0;
    while index < args.len() {
        match args[index].as_str() {
            "--json" => json = true,
            "--timeout" => {
                index += 1;
                let value = args
                    .get(index)
                    .ok_or("--timeout needs a value in seconds")?;
                let seconds: f64 = value
                    .parse()
                    .map_err(|_| format!("invalid timeout {value:?}"))?;
                timeout = Duration::try_from_secs_f64(seconds)
                    .map_err(|_| format!("invalid timeout {value:?}"))?;
                if timeout.is_zero() {
                    return Err(format!("invalid timeout {value:?}"));
                }
            }
            flag if flag.starts_with('-') => return Err(format!("unknown flag {flag:?}")),
            value => {
                if target.replace(value.to_string()).is_some() {
                    return Err("only one host can be pinged at a time".into());
                }
            }
        }
        index += 1;
    }

    let target = target.ok_or("usage: ojbs-proto status <host>[:port] [--json]")?;
    let (host, port) = split_host_port(&target)?;
    let info = ping(&host, port, timeout).map_err(|err| format!("{host}:{port}: {err}"))?;
    if json {
        let text = serde_json::to_string_pretty(&info).map_err(|err| format!("json: {err}"))?;
        println!("{text}");
    } else {
        print_human(&host, port, &info);
    }
    Ok(())
}

fn run_capture(args: &[String]) -> Result<(), String> {
    let mut input = None;
    let mut json = false;

    let mut index = 0;
    while index < args.len() {
        match args[index].as_str() {
            "--json" => json = true,
            flag if flag.starts_with('-') => return Err(format!("unknown flag {flag:?}")),
            value => {
                if input.replace(value.to_string()).is_some() {
                    return Err("only one capture can be decoded at a time".into());
                }
            }
        }
        index += 1;
    }

    let input = input.ok_or("usage: ojbs-proto capture <capture> [--json]")?;
    let records =
        read_capture_file(Path::new(&input)).map_err(|err| format!("{input}: {err}"))?;
    let (decoded, summary) = decode_records(&records);

    if json {
        let document = capture_json(&decoded, &summary);
        let text = serde_json::to_string_pretty(&document).map_err(|err| format!("json: {err}"))?;
        println!("{text}");
    } else {
        for record in &decoded {
            println!("{}", record.human());
        }
        println!(
            "capture: {} records ({} typed, {} unknown, {} malformed), {} ms",
            summary.records,
            summary.typed,
            summary.unknown,
            summary.malformed,
            summary.duration_ms()
        );
    }
    Ok(())
}

fn run_replay(args: &[String]) -> Result<(), String> {
    let mut input = None;
    let mut to = None;

    let mut index = 0;
    while index < args.len() {
        match args[index].as_str() {
            "--to" => {
                index += 1;
                let value = args.get(index).ok_or("--to needs a file path")?;
                if to.replace(value.to_string()).is_some() {
                    return Err("only one --to file can be given".into());
                }
            }
            flag if flag.starts_with('-') => return Err(format!("unknown flag {flag:?}")),
            value => {
                if input.replace(value.to_string()).is_some() {
                    return Err("only one capture can be replayed at a time".into());
                }
            }
        }
        index += 1;
    }

    let input = input.ok_or("usage: ojbs-proto replay <capture> [--to <file>]")?;
    let original = read_bounded(&input)?;
    let records = decode_capture(&original).map_err(|err| format!("{input}: {err}"))?;
    let replayed =
        replay_capture(&original, &records).map_err(|err| format!("{input}: {err}"))?;
    let note = format!(
        "replay: {} records, {} bytes, round-trip ok",
        records.len(),
        replayed.len()
    );

    match to {
        Some(path) => {
            std::fs::write(&path, &replayed).map_err(|err| format!("{path}: {err}"))?;
            println!("{note} -> {path}");
        }
        None => {
            let mut stdout = std::io::stdout().lock();
            stdout
                .write_all(&replayed)
                .map_err(|err| format!("stdout: {err}"))?;
            stdout.flush().map_err(|err| format!("stdout: {err}"))?;
            eprintln!("{note}");
        }
    }
    Ok(())
}

fn run_import(args: &[String]) -> Result<(), String> {
    let mut input = None;
    let mut out = None;

    let mut index = 0;
    while index < args.len() {
        match args[index].as_str() {
            "--out" => {
                index += 1;
                let value = args.get(index).ok_or("--out needs a file path")?;
                if out.replace(value.to_string()).is_some() {
                    return Err("only one --out file can be given".into());
                }
            }
            flag if flag.starts_with('-') => return Err(format!("unknown flag {flag:?}")),
            value => {
                if input.replace(value.to_string()).is_some() {
                    return Err("only one raw log can be imported at a time".into());
                }
            }
        }
        index += 1;
    }

    let input = input.ok_or("usage: ojbs-proto import <raw-log> [--out <capture>]")?;
    let raw = read_bounded(&input)?;
    let report = import_raw_log(&raw).map_err(|err| format!("{input}: {err}"))?;
    let capture = encode_capture(&report.records).map_err(|err| format!("{input}: {err}"))?;
    let compression = match report.compression_threshold {
        Some(threshold) => format!("threshold {threshold}"),
        None => "none".to_string(),
    };
    let note = format!(
        "import: {} records ({} handshake, {} status, {} login, {} play), {} connection(s), compression {}",
        report.records.len(),
        report.handshake_packets,
        report.status_packets,
        report.login_packets,
        report.play_packets,
        report.connections,
        compression
    );

    match out {
        Some(path) => {
            std::fs::write(&path, &capture).map_err(|err| format!("{path}: {err}"))?;
            println!("{note} -> {path}");
        }
        None => {
            let mut stdout = std::io::stdout().lock();
            stdout
                .write_all(&capture)
                .map_err(|err| format!("stdout: {err}"))?;
            stdout.flush().map_err(|err| format!("stdout: {err}"))?;
            eprintln!("{note}");
        }
    }
    Ok(())
}

fn run_mock_server(args: &[String]) -> Result<(), String> {
    let mut config = MockConfig::default();
    config.verbose = true;

    let mut index = 0;
    while index < args.len() {
        match args[index].as_str() {
            "--port" => {
                index += 1;
                let value = args.get(index).ok_or("--port needs a value")?;
                config.port = value
                    .parse()
                    .map_err(|_| format!("invalid port {value:?}"))?;
            }
            "--bind" => {
                index += 1;
                let value = args.get(index).ok_or("--bind needs an address")?;
                config.bind = value
                    .parse()
                    .map_err(|_| format!("invalid bind address {value:?}"))?;
            }
            "--motd" => {
                index += 1;
                config.motd = args.get(index).ok_or("--motd needs text")?.clone();
            }
            "--favicon" => {
                index += 1;
                let value = args.get(index).ok_or("--favicon needs a data URI")?;
                if !value.starts_with("data:image/png;base64,") {
                    return Err(format!(
                        "favicon must be a data:image/png;base64,... URI, got {value:?}"
                    ));
                }
                config.favicon = Some(value.clone());
            }
            "--max-players" => {
                index += 1;
                let value = args.get(index).ok_or("--max-players needs a number")?;
                config.max_players = value
                    .parse()
                    .map_err(|_| format!("invalid max players {value:?}"))?;
            }
            "--online-players" => {
                index += 1;
                let value = args.get(index).ok_or("--online-players needs a number")?;
                config.online_players = value
                    .parse()
                    .map_err(|_| format!("invalid online players {value:?}"))?;
            }
            "--gamemode" => {
                index += 1;
                let value = args.get(index).ok_or("--gamemode needs a number")?;
                config.gamemode = value
                    .parse()
                    .map_err(|_| format!("invalid gamemode {value:?}"))?;
            }
            "--difficulty" => {
                index += 1;
                let value = args.get(index).ok_or("--difficulty needs a number")?;
                config.difficulty = value
                    .parse()
                    .map_err(|_| format!("invalid difficulty {value:?}"))?;
            }
            "--apollo-fixture" => {
                index += 1;
                let value = args.get(index).ok_or("--apollo-fixture needs a name")?;
                config.apollo_fixtures.push(ApolloFixture::parse(value)?);
            }
            "--chat" => {
                index += 1;
                config.chat.push(args.get(index).ok_or("--chat needs a line")?.clone());
            }
            "--keep-alive" => config.keep_alive = true,
            "--no-keep-alive" => config.keep_alive = false,
            "--keep-alive-interval" => {
                index += 1;
                let value = args.get(index).ok_or("--keep-alive-interval needs seconds")?;
                let seconds: f64 = value
                    .parse()
                    .map_err(|_| format!("invalid keep-alive interval {value:?}"))?;
                let interval = Duration::try_from_secs_f64(seconds)
                    .map_err(|_| format!("invalid keep-alive interval {value:?}"))?;
                if interval.is_zero() {
                    return Err(format!("invalid keep-alive interval {value:?}"));
                }
                config.keep_alive_interval = interval;
            }
            "--script-delay" => {
                index += 1;
                let value = args.get(index).ok_or("--script-delay needs milliseconds")?;
                let millis: u64 = value
                    .parse()
                    .map_err(|_| format!("invalid script delay {value:?}"))?;
                config.script_delay = Duration::from_millis(millis);
            }
            "--quiet" => config.verbose = false,
            "--online" => config.online = true,
            "--username" => {
                index += 1;
                let value = args.get(index).ok_or("--username needs a name")?;
                if value.is_empty() || value.chars().count() > 16 {
                    return Err(format!("invalid username {value:?} (1-16 chars)"));
                }
                config.username = Some(value.clone());
            }
            "--uuid" => {
                index += 1;
                let value = args.get(index).ok_or("--uuid needs a UUID")?;
                config.uuid = Some(normalize_uuid(value)?);
            }
            "--compression-threshold" => {
                index += 1;
                let value = args.get(index).ok_or("--compression-threshold needs a number")?;
                let threshold: i32 = value
                    .parse()
                    .map_err(|_| format!("invalid compression threshold {value:?}"))?;
                config.compression_threshold = Some(threshold);
            }
            "--no-compression" => config.compression_threshold = None,
            "--session-server" => {
                index += 1;
                let value = args.get(index).ok_or("--session-server needs a URL")?;
                if !(value.starts_with("http://") || value.starts_with("https://")) {
                    return Err(format!("invalid session server URL {value:?}"));
                }
                config.session_server = value.clone();
            }
            flag if flag.starts_with('-') => return Err(format!("unknown flag {flag:?}")),
            value => return Err(format!("unexpected argument {value:?}")),
        }
        index += 1;
    }

    mock::serve(config).map_err(|err| format!("mock-server: {err}"))
}

/// Accept a dashed (36-char) or undashed (32-hex) UUID and return the dashed
/// lowercase form 1.8.9 expects in `Login Success`.
fn normalize_uuid(value: &str) -> Result<String, String> {
    let compact: String = value.chars().filter(|c| *c != '-').collect();
    if compact.len() != 32 || !compact.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return Err(format!("invalid UUID {value:?}"));
    }
    let lower = compact.to_ascii_lowercase();
    Ok(format!(
        "{}-{}-{}-{}-{}",
        &lower[0..8],
        &lower[8..12],
        &lower[12..16],
        &lower[16..20],
        &lower[20..32]
    ))
}

/// Read a file, refusing anything over the capture byte cap before allocating.
fn read_bounded(path: &str) -> Result<Vec<u8>, String> {
    let metadata = std::fs::metadata(path).map_err(|err| format!("{path}: {err}"))?;
    if metadata.len() > MAX_CAPTURE_BYTES as u64 {
        return Err(format!(
            "{path}: {} bytes exceeds the {MAX_CAPTURE_BYTES} byte cap",
            metadata.len()
        ));
    }
    let bytes = std::fs::read(path).map_err(|err| format!("{path}: {err}"))?;
    if bytes.len() > MAX_CAPTURE_BYTES {
        return Err(format!(
            "{path}: {} bytes exceeds the {MAX_CAPTURE_BYTES} byte cap",
            bytes.len()
        ));
    }
    Ok(bytes)
}

fn print_human(host: &str, port: u16, info: &StatusInfo) {
    println!("{host}:{port}");
    println!("  version:  {} (protocol {})", info.version_name, info.protocol);
    println!("  players:  {}/{}", info.players_online, info.players_max);
    println!("  motd:     {}", info.description_plain);
    println!(
        "  favicon:  {}",
        if info.favicon.is_some() { "yes" } else { "no" }
    );
    println!("  latency:  {} ms", info.latency_ms);
}

/// Split `host`, `host:port` or `[ipv6]:port`; the port defaults to 25565.
fn split_host_port(target: &str) -> Result<(String, u16), String> {
    if target.is_empty() {
        return Err("empty host".into());
    }
    if let Some(rest) = target.strip_prefix('[') {
        let (host, tail) = rest
            .split_once(']')
            .ok_or_else(|| format!("unterminated IPv6 address in {target:?}"))?;
        let port = match tail {
            "" => DEFAULT_PORT,
            _ => match tail.strip_prefix(':') {
                Some(port) => parse_port(port)?,
                None => return Err(format!("unexpected {tail:?} after IPv6 address")),
            },
        };
        return Ok((host.to_string(), port));
    }
    if let Some((host, port)) = target.rsplit_once(':') {
        if !host.is_empty()
            && !host.contains(':')
            && !port.is_empty()
            && port.chars().all(|c| c.is_ascii_digit())
        {
            return Ok((host.to_string(), parse_port(port)?));
        }
    }
    Ok((target.to_string(), DEFAULT_PORT))
}

fn parse_port(text: &str) -> Result<u16, String> {
    text.parse().map_err(|_| format!("invalid port {text:?}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn splits_hosts_and_ports() {
        assert_eq!(split_host_port("mc.example.net"), Ok(("mc.example.net".into(), 25565)));
        assert_eq!(split_host_port("mc.example.net:25566"), Ok(("mc.example.net".into(), 25566)));
        assert_eq!(split_host_port("127.0.0.1:1"), Ok(("127.0.0.1".into(), 1)));
        assert_eq!(split_host_port("[::1]:25565"), Ok(("::1".into(), 25565)));
        assert_eq!(split_host_port("[::1]"), Ok(("::1".into(), 25565)));
        assert_eq!(split_host_port("::1"), Ok(("::1".into(), 25565)));
        assert!(split_host_port("host:70000").is_err());
        assert_eq!(split_host_port("host:abc"), Ok(("host:abc".into(), 25565)));
        assert!(split_host_port("").is_err());
        assert!(split_host_port("[::1").is_err());
    }

    #[test]
    fn rejects_bad_arguments() {
        assert!(run(vec!["nope".into()]).is_err());
        assert!(run(vec!["status".into()]).is_err());
        assert!(run(vec!["status".into(), "host".into(), "other".into()]).is_err());
        assert!(run(vec!["status".into(), "host".into(), "--timeout".into()]).is_err());
        assert!(run(vec!["status".into(), "host".into(), "--timeout".into(), "0".into()]).is_err());
        assert!(run(vec!["status".into(), "host".into(), "--bogus".into()]).is_err());
        assert!(run(vec!["--help".into()]).is_ok());
    }

    #[test]
    fn mock_server_rejects_bad_arguments() {
        assert!(run(vec!["mock-server".into(), "--bogus".into()]).is_err());
        assert!(run(vec!["mock-server".into(), "positional".into()]).is_err());
        assert!(run(vec!["mock-server".into(), "--port".into()]).is_err());
        assert!(run(vec!["mock-server".into(), "--port".into(), "x".into()]).is_err());
        assert!(run(vec!["mock-server".into(), "--favicon".into(), "nope".into()]).is_err());
        assert!(run(vec!["mock-server".into(), "--apollo-fixture".into(), "nope".into()]).is_err());
        assert!(run(vec!["mock-server".into(), "--keep-alive-interval".into(), "0".into()]).is_err());
        assert!(run(vec!["mock-server".into(), "--script-delay".into(), "x".into()]).is_err());
        assert!(run(vec!["mock-server".into(), "--username".into()]).is_err());
        assert!(run(vec!["mock-server".into(), "--username".into(), "".into()]).is_err());
        assert!(run(vec!["mock-server".into(), "--username".into(), "seventeencharacters".into()]).is_err());
        assert!(run(vec!["mock-server".into(), "--uuid".into()]).is_err());
        assert!(run(vec!["mock-server".into(), "--uuid".into(), "not-a-uuid".into()]).is_err());
        assert!(run(vec!["mock-server".into(), "--uuid".into(), "069a79f444e94726a5befca90e38aaf5".into(), "--bogus".into()]).is_err());
        assert!(run(vec!["mock-server".into(), "--compression-threshold".into()]).is_err());
        assert!(run(vec!["mock-server".into(), "--compression-threshold".into(), "x".into()]).is_err());
        assert!(run(vec!["mock-server".into(), "--session-server".into()]).is_err());
        assert!(run(vec!["mock-server".into(), "--session-server".into(), "ftp://x".into()]).is_err());
    }

    #[test]
    fn normalizes_uuids() {
        assert_eq!(
            normalize_uuid("069a79f444e94726a5befca90e38aaf5").unwrap(),
            "069a79f4-44e9-4726-a5be-fca90e38aaf5"
        );
        assert_eq!(
            normalize_uuid("069A79F4-44E9-4726-A5BE-FCA90E38AAF5").unwrap(),
            "069a79f4-44e9-4726-a5be-fca90e38aaf5"
        );
        assert!(normalize_uuid("069a79f4-44e9-4726-a5be-fca90e38aaf").is_err());
        assert!(normalize_uuid("zzzzzzzz-44e9-4726-a5be-fca90e38aaf5").is_err());
    }

    #[test]
    fn capture_commands_need_a_file_and_known_flags() {
        assert!(run(vec!["capture".into()]).is_err());
        assert!(run(vec!["capture".into(), "a".into(), "b".into()]).is_err());
        assert!(run(vec!["capture".into(), "a".into(), "--bogus".into()]).is_err());
        assert!(run(vec!["replay".into()]).is_err());
        assert!(run(vec!["replay".into(), "a".into(), "--to".into()]).is_err());
        assert!(run(vec!["replay".into(), "a".into(), "--to".into(), "b".into(), "--to".into(), "c".into()]).is_err());
        assert!(run(vec!["import".into()]).is_err());
        assert!(run(vec!["import".into(), "a".into(), "--out".into()]).is_err());
        assert!(run(vec!["import".into(), "a".into(), "--bogus".into()]).is_err());
    }
}
