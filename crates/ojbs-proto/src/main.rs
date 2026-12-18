//! `ojbs-proto` CLI: ping a Minecraft server and print its status.

use std::process::ExitCode;
use std::time::Duration;

use ojbs_proto::status::{ping, StatusInfo, DEFAULT_PORT};

const USAGE: &str = "\
ojbs-proto - Minecraft 1.8.9 (protocol 47) wire layer

usage:
  ojbs-proto status <host>[:port] [--json] [--timeout <seconds>]
  ojbs-proto --help

status options:
  --json              print the status as JSON
  --timeout <secs>    connect/read timeout in seconds (default 5)";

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
}
