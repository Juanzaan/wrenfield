//! Command line surface: `info`, `convert`, `dump`.
//!
//! Everything goes through [`execute`], which returns both the human text and
//! the JSON value instead of printing. `main` picks one and prints it, and
//! tests assert on the value without capturing stdout.

use std::fmt::Write as _;

use serde_json::{json, Value};

use crate::convert;
use crate::error::{ReplayError, Result};
use crate::reader::{Replay, ReplayInfo};

/// Default records printed by `dump --packets` without `--limit` or `--all`.
pub const DEFAULT_DUMP_LIMIT: usize = 200;

/// What the CLI prints. `json_selected` records whether `--json` was asked for.
#[derive(Debug, Clone)]
pub struct CommandOutput {
    pub text: String,
    pub json: Value,
    pub json_selected: bool,
}

impl CommandOutput {
    /// The string `main` should print to stdout.
    pub fn rendered(&self) -> String {
        if self.json_selected {
            serde_json::to_string_pretty(&self.json).unwrap_or_else(|e| format!("{{\"error\":\"{e}\"}}"))
        } else {
            self.text.clone()
        }
    }
}

/// Usage text.
pub const USAGE: &str = "\
ojbs-replay - Lunar Rewind (.rewind) and ReplayMod (.mcpr) replay IO

USAGE:
    ojbs-replay info <file> [--json]
    ojbs-replay convert <in.mcpr|dir> <out> [--json]
    ojbs-replay dump <file> [--packets] [--snapshots] [--limit N] [--all] [--json]

COMMANDS:
    info      container format, metadata, record and snapshot counts
    convert   rewrite a replay in the other container; the extension of <out>
              picks it (.mcpr -> upstream ReplayMod, .rewind -> Lunar Rewind)
    dump      packet records or snapshot streams; --packets is the default

OPTIONS:
    --json       print the command's JSON value instead of text
    --limit N    records to print from --packets (default 200)
    --all        print every record from --packets
    -h, --help   this text
";

/// Parse and run one command line.
pub fn run(args: &[String]) -> i32 {
    match execute(args) {
        Ok(output) => {
            println!("{}", output.rendered());
            0
        }
        Err(err) => {
            eprintln!("ojbs-replay: {err}");
            1
        }
    }
}

/// Run one command line without printing.
pub fn execute(args: &[String]) -> Result<CommandOutput> {
    let parsed = parse(args)?;
    let Some(command) = parsed.positional.first().map(String::as_str) else {
        return Ok(CommandOutput {
            text: USAGE.to_owned(),
            json: Value::Null,
            json_selected: false,
        });
    };

    match command {
        "help" | "-h" | "--help" => Ok(CommandOutput {
            text: USAGE.to_owned(),
            json: Value::Null,
            json_selected: false,
        }),
        "info" => cmd_info(&parsed),
        "convert" => cmd_convert(&parsed),
        "dump" => cmd_dump(&parsed),
        other => Err(ReplayError::Format(format!(
            "unknown command {other:?}; expected info, convert or dump"
        ))),
    }
}

struct Parsed {
    positional: Vec<String>,
    json: bool,
    packets: bool,
    snapshots: bool,
    limit: Option<usize>,
    all: bool,
}

fn parse(args: &[String]) -> Result<Parsed> {
    let mut parsed = Parsed {
        positional: Vec::new(),
        json: false,
        packets: false,
        snapshots: false,
        limit: None,
        all: false,
    };
    let mut index = 0;
    while index < args.len() {
        let arg = args[index].as_str();
        match arg {
            "--json" | "-j" => parsed.json = true,
            "--packets" | "-p" => parsed.packets = true,
            "--snapshots" | "-s" => parsed.snapshots = true,
            "--all" => parsed.all = true,
            "--limit" => {
                index += 1;
                let value = args.get(index).ok_or_else(|| {
                    ReplayError::Format("--limit needs a number".into())
                })?;
                parsed.limit = Some(parse_limit(value)?);
            }
            other if other.starts_with("--limit=") => {
                parsed.limit = Some(parse_limit(&other["--limit=".len()..])?);
            }
            "--help" | "-h" => parsed.positional.insert(0, "help".to_owned()),
            "help" => parsed.positional.insert(0, "help".to_owned()),
            other if other.starts_with('-') && other != "-" => {
                return Err(ReplayError::Format(format!(
                    "unknown flag {other:?}; try --help"
                )))
            }
            other => parsed.positional.push(other.to_owned()),
        }
        index += 1;
    }
    Ok(parsed)
}

fn parse_limit(value: &str) -> Result<usize> {
    value
        .parse::<usize>()
        .map_err(|_| ReplayError::Format(format!("--limit {value:?} is not a non-negative number")))
}

fn positional_path<'a>(parsed: &'a Parsed, index: usize, what: &str) -> Result<&'a str> {
    // positional[0] is the command name.
    parsed
        .positional
        .get(index + 1)
        .map(String::as_str)
        .ok_or_else(|| ReplayError::Format(format!("missing {what}")))
}

fn cmd_info(parsed: &Parsed) -> Result<CommandOutput> {
    let path = positional_path(parsed, 0, "<file>")?;
    let replay = Replay::open(path)?;
    let info = replay.info()?;
    let text = render_info(&info);
    Ok(CommandOutput {
        text,
        json: serde_json::to_value(&info)?,
        json_selected: parsed.json,
    })
}

fn cmd_convert(parsed: &Parsed) -> Result<CommandOutput> {
    let source = positional_path(parsed, 0, "<in.mcpr|dir>")?;
    let target = positional_path(parsed, 1, "<out>")?;
    let report = convert::convert(source, target)?;
    let text = render_conversion(&report);
    Ok(CommandOutput {
        text,
        json: serde_json::to_value(&report)?,
        json_selected: parsed.json,
    })
}

fn cmd_dump(parsed: &Parsed) -> Result<CommandOutput> {
    let path = positional_path(parsed, 0, "<file>")?;
    let replay = Replay::open(path)?;
    let want_packets = parsed.packets || !parsed.snapshots;
    let want_snapshots = parsed.snapshots;

    let mut text = String::new();
    let mut root = serde_json::Map::new();
    root.insert("path".into(), json!(path));
    root.insert("format".into(), json!(replay.format.as_str()));

    if want_packets {
        let total = replay.count_packets()?;
        let limit = if parsed.all {
            total
        } else {
            parsed.limit.unwrap_or(DEFAULT_DUMP_LIMIT)
        };
        let mut rows: Vec<crate::reader::ReplayPacket> = Vec::new();
        for packet in replay.packets()? {
            if rows.len() >= limit {
                break;
            }
            rows.push(packet?);
        }
        let truncated = rows.len() < total;

        writeln!(text, "path:    {path}").unwrap();
        writeln!(
            text,
            "format:  {} ({} record(s))",
            replay.format.as_str(),
            total
        )
        .unwrap();
        writeln!(
            text,
            "{:>6}  {:>10}  {:>5}  {:<14}  {:>6}",
            "#", "time(ms)", "id", "event", "bytes"
        )
        .unwrap();
        for row in &rows {
            let time = row
                .time_ms
                .map(|value| value.to_string())
                .unwrap_or_else(|| "-".to_owned());
            writeln!(
                text,
                "{:>6}  {:>10}  {:>5}  {:<14}  {:>6}",
                row.index,
                time,
                row.packet_id,
                row.event.unwrap_or("-"),
                row.body_len
            )
            .unwrap();
        }
        if truncated {
            writeln!(
                text,
                "... showing {} of {total} record(s); --all or --limit N for more",
                rows.len()
            )
            .unwrap();
        }

        let rows_json: Vec<Value> = rows.iter().map(packet_json).collect();
        root.insert("packetCount".into(), json!(total));
        root.insert("truncated".into(), json!(truncated));
        root.insert("packets".into(), Value::Array(rows_json));
    }

    if want_snapshots {
        let snapshots = replay.snapshots()?;
        writeln!(text, "snapshots: {}", snapshots.len()).unwrap();
        if !snapshots.is_empty() {
            writeln!(
                text,
                "{:>8}  {:>7}  {:>9}  {}",
                "id", "packets", "bytes", "entry"
            )
            .unwrap();
            for snapshot in &snapshots {
                writeln!(
                    text,
                    "{:>8}  {:>7}  {:>9}  {}",
                    snapshot.id, snapshot.packets, snapshot.bytes, snapshot.entry
                )
                .unwrap();
            }
        }
        root.insert(
            "snapshots".into(),
            serde_json::to_value(&snapshots)?,
        );
    }

    Ok(CommandOutput {
        text,
        json: Value::Object(root),
        json_selected: parsed.json,
    })
}

fn packet_json(packet: &crate::reader::ReplayPacket) -> Value {
    json!({
        "index": packet.index,
        "timeMs": packet.time_ms,
        "packetId": packet.packet_id,
        "event": packet.event,
        "bytes": packet.body_len,
    })
}

fn render_info(info: &ReplayInfo) -> String {
    let mut out = String::new();
    writeln!(out, "path:       {}", info.path).unwrap();
    writeln!(out, "format:     {}", info.format).unwrap();
    writeln!(
        out,
        "container:  {} ({} entries)",
        info.container, info.entries
    )
    .unwrap();
    let (version, protocol) = match (&info.upstream, &info.rewind) {
        (Some(up), _) => (up.mcversion.clone(), up.protocol),
        (_, Some(rw)) => (rw.minecraft_version.clone(), rw.minecraft_protocol_version),
        _ => ("Unknown".to_owned(), -1),
    };
    writeln!(out, "minecraft:  {version} (protocol {protocol})").unwrap();
    writeln!(
        out,
        "duration:   {} ({} ms)",
        format_duration(info.duration_ms),
        info.duration_ms
    )
    .unwrap();
    writeln!(out, "records:    {}", info.packet_count).unwrap();
    writeln!(out, "markers:    {}", info.marker_count).unwrap();
    writeln!(out, "snapshots:  {}", info.snapshot_count).unwrap();
    writeln!(
        out,
        "thumbnail:  {}",
        if info.thumbnail { "yes" } else { "no" }
    )
    .unwrap();
    writeln!(out, "mods:       {}", info.mod_count).unwrap();
    if let Some(compression) = &info.main_compression {
        writeln!(out, "compress:   {compression}").unwrap();
    }
    if let Some(up) = &info.upstream {
        writeln!(
            out,
            "upstream:   fileFormat={} v{}, generator={}",
            up.file_format,
            up.file_format_version,
            up.generator.as_deref().unwrap_or("-")
        )
        .unwrap();
        if let Some(label) = up.server_label() {
            writeln!(out, "server:     {label}").unwrap();
        }
    }
    if let Some(rw) = &info.rewind {
        writeln!(
            out,
            "rewind:     recorderVersion={}, rewindProtocolVersion={}, player={}",
            rw.recorder_version, rw.rewind_protocol_version, rw.player_name
        )
        .unwrap();
    }
    out
}

fn render_conversion(report: &crate::convert::ConversionReport) -> String {
    let mut out = String::new();
    writeln!(
        out,
        "{} ({}) -> {} ({})",
        report.source, report.source_format, report.target, report.target_format
    )
    .unwrap();
    writeln!(
        out,
        "records: {} in, {} out; {} marker(s), {} snapshot(s), {} pack(s), thumbnail={}",
        report.packets_in,
        report.packets_out,
        report.markers,
        report.snapshots,
        report.packs,
        if report.thumbnail { "yes" } else { "no" }
    )
    .unwrap();
    if !report.skipped.is_empty() {
        let skipped: Vec<String> = report
            .skipped
            .iter()
            .map(|(name, count)| format!("{name} x{count}"))
            .collect();
        writeln!(out, "skipped Lunar events: {}", skipped.join(", ")).unwrap();
    }
    writeln!(out, "wrote {} bytes", report.bytes_out).unwrap();
    out
}

/// `00:02:05.500` style duration.
pub fn format_duration(ms: i64) -> String {
    let total = ms.max(0);
    let hours = total / 3_600_000;
    let minutes = (total / 60_000) % 60;
    let seconds = (total / 1_000) % 60;
    let millis = total % 1_000;
    format!("{hours:02}:{minutes:02}:{seconds:02}.{millis:03}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn durations_render_with_milliseconds() {
        assert_eq!(format_duration(0), "00:00:00.000");
        assert_eq!(format_duration(1_500), "00:00:01.500");
        assert_eq!(format_duration(125_500), "00:02:05.500");
        assert_eq!(format_duration(3_600_000 + 61_000), "01:01:01.000");
        assert_eq!(format_duration(-5), "00:00:00.000");
    }

    #[test]
    fn flags_and_positionals_parse() {
        let parsed = parse(&[
            "dump".into(),
            "x.rewind".into(),
            "--packets".into(),
            "--limit".into(),
            "5".into(),
            "--json".into(),
        ])
        .unwrap();
        assert_eq!(parsed.positional, vec!["dump", "x.rewind"]);
        assert!(parsed.packets);
        assert!(parsed.json);
        assert_eq!(parsed.limit, Some(5));

        let parsed = parse(&["info".into(), "x".into(), "--limit=12".into()]).unwrap();
        assert_eq!(parsed.limit, Some(12));

        assert!(matches!(
            parse(&["dump".into(), "--nope".into()]),
            Err(ReplayError::Format(_))
        ));
        assert!(matches!(
            parse(&["dump".into(), "--limit".into()]),
            Err(ReplayError::Format(_))
        ));
        assert!(matches!(
            parse(&["dump".into(), "--limit".into(), "x".into()]),
            Err(ReplayError::Format(_))
        ));
    }

    #[test]
    fn help_and_empty_command_line_print_usage() {
        let help = execute(&["help".into()]).unwrap();
        assert!(help.text.contains("USAGE"));
        assert!(execute(&["--help".into()]).unwrap().text.contains("USAGE"));
        assert!(execute(&["-h".into()]).unwrap().text.contains("USAGE"));
        let empty = execute(&[]).unwrap();
        assert!(empty.text.contains("ojbs-replay info"));
        assert!(execute(&["nope".into()]).is_err());
    }

    #[test]
    fn missing_paths_are_errors() {
        assert!(execute(&["info".into()]).is_err());
        assert!(execute(&["convert".into(), "a.mcpr".into()]).is_err());
        assert!(execute(&["dump".into()]).is_err());
    }
}
