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
use ojbs_proto::status::{ping, StatusInfo, DEFAULT_PORT};

const USAGE: &str = "\
ojbs-proto - Minecraft 1.8.9 (protocol 47) wire layer

usage:
  ojbs-proto status <host>[:port] [--json] [--timeout <seconds>]
  ojbs-proto capture <capture> [--json]
  ojbs-proto replay <capture> [--to <file>]
  ojbs-proto import <raw-log> [--out <capture>]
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
