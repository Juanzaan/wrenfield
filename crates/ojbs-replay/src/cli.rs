//! Command line surface: `info`, `convert`, `dump`, `play`, `feed`,
//! `from-capture`, `analyze`.
//!
//! Everything goes through [`execute`], which returns both the human text and
//! the JSON value instead of printing. `main` picks one and prints it, and
//! tests assert on the value without capturing stdout.

use std::fmt::Write as _;

use serde_json::{json, Value};

use crate::capture::{self, CaptureConfig, CaptureReport};
use crate::convert;
use crate::error::{ReplayError, Result};
use crate::feed::{
    self, DirectionFilter, FeedConfig, FeedReport, RealPacer, ReplayTarget, TcpClientTarget,
};
use crate::playback::{self, PlaybackEvent, PlaybackState};
use crate::reader::{Replay, ReplayInfo};
use crate::world::{ReplayWorld, WorldSnapshot};

/// Default records printed by `dump --packets` without `--limit` or `--all`.
pub const DEFAULT_DUMP_LIMIT: usize = 200;
/// Sidebar/team rows one snapshot prints as text before it elides.
pub const TEXT_ROWS_LIMIT: usize = 15;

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
    ojbs-replay snapshots <file> [--json]
    ojbs-replay play <file> --dry-run [--speed N] [--from MS] [--to MS]
                        [--limit N] [--all] [--json]
    ojbs-replay feed <file> [--speed N] [--to <addr>] [--direction D] [--json]
    ojbs-replay from-capture <capture> <out.rewind|out.mcpr>
                        [--server <name>] [--user <name>] [--json]
    ojbs-replay analyze <file> [--at MS]... [--json]

COMMANDS:
    info      container format, metadata, record and snapshot counts
    convert   rewrite a replay in the other container; the extension of <out>
              picks it (.mcpr -> upstream ReplayMod, .rewind -> Lunar Rewind)
    dump      packet records or snapshot streams; --packets is the default
    snapshots list every keyframe point with a contents summary - player,
              entities, chunks and scoreboard counts - read from the world
              snapshot block in each Rewind snapshot stream; an .mcpr lists
              its KEYFRAME markers
    play      walk the timeline in timestamp order without a game; prints the
              ordered events, the snapshot a seek would restore and the tick
              interpolation, bounded by --limit
    feed      replay the Minecraft packets into a target, paced in real time
              (scaled by --speed); without --to it prints the paced stream,
              with --to it logs in to that server and injects the packets
    from-capture
              convert an OJBSPCAP packet capture into a replay; the extension of
              <out> picks the container (.rewind or .mcpr)
    analyze   feed the clientbound play packets into the world tracker and
              print the world snapshot at each requested time

OPTIONS:
    --json       print the command's JSON value instead of text
    --limit N    records to print (default 200)
    --all        print every record
    --dry-run    play without a game attached: print the timeline
    --speed N    playback rate, 0.25 to 4.0 (default 1.0)
    --from MS    start of the playback window, inclusive
    --to MS      end of the playback window, inclusive (for play);
                 target server address, host:port (for feed)
    --direction D
                 packets a feed delivers: all, serverbound (c2s) or
                 clientbound (s2c); defaults to serverbound with --to, all
                 without it
    --server S   server name for the replay metadata
    --user S     player name for the replay metadata
    --at MS      analyze: media time to snapshot, repeatable (default: every
                 keyframe, or the recording end when there is none)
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
        "snapshots" => cmd_snapshots(&parsed),
        "play" => cmd_play(&parsed),
        "feed" => cmd_feed(&parsed),
        "from-capture" => cmd_from_capture(&parsed),
        "analyze" => cmd_analyze(&parsed),
        other => Err(ReplayError::Format(format!(
            "unknown command {other:?}; expected info, convert, dump, snapshots, play, feed, from-capture or analyze"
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
    dry_run: bool,
    speed: Option<f64>,
    from: Option<i64>,
    /// `--to`: millis for `play`, a server address for `feed`.
    to: Option<String>,
    direction: Option<String>,
    server: Option<String>,
    user: Option<String>,
    /// `--at`: snapshot times for `analyze`, in the order given.
    at: Vec<i64>,
}

fn parse(args: &[String]) -> Result<Parsed> {
    let mut parsed = Parsed {
        positional: Vec::new(),
        json: false,
        packets: false,
        snapshots: false,
        limit: None,
        all: false,
        dry_run: false,
        speed: None,
        from: None,
        to: None,
        direction: None,
        server: None,
        user: None,
        at: Vec::new(),
    };
    let mut index = 0;
    while index < args.len() {
        let arg = args[index].as_str();
        match arg {
            "--json" | "-j" => parsed.json = true,
            "--packets" | "-p" => parsed.packets = true,
            "--snapshots" | "-s" => parsed.snapshots = true,
            "--all" => parsed.all = true,
            "--dry-run" => parsed.dry_run = true,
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
            "--speed" => {
                index += 1;
                let value = args.get(index).ok_or_else(|| {
                    ReplayError::Format("--speed needs a number".into())
                })?;
                parsed.speed = Some(parse_speed(value)?);
            }
            other if other.starts_with("--speed=") => {
                parsed.speed = Some(parse_speed(&other["--speed=".len()..])?);
            }
            "--from" => {
                index += 1;
                let value = args.get(index).ok_or_else(|| {
                    ReplayError::Format("--from needs milliseconds".into())
                })?;
                parsed.from = Some(parse_millis("--from", value)?);
            }
            other if other.starts_with("--from=") => {
                parsed.from = Some(parse_millis("--from", &other["--from=".len()..])?);
            }
            "--to" => {
                index += 1;
                let value = args.get(index).ok_or_else(|| {
                    ReplayError::Format(
                        "--to needs milliseconds (play) or host:port (feed)".into(),
                    )
                })?;
                parsed.to = Some(value.clone());
            }
            other if other.starts_with("--to=") => {
                parsed.to = Some(other["--to=".len()..].to_owned());
            }
            "--direction" | "-d" => {
                index += 1;
                let value = args
                    .get(index)
                    .ok_or_else(|| ReplayError::Format("--direction needs a value".into()))?;
                parsed.direction = Some(value.clone());
            }
            other if other.starts_with("--direction=") => {
                parsed.direction = Some(other["--direction=".len()..].to_owned());
            }
            "--server" => {
                index += 1;
                let value = args.get(index).ok_or_else(|| {
                    ReplayError::Format("--server needs a name".into())
                })?;
                parsed.server = Some(value.clone());
            }
            other if other.starts_with("--server=") => {
                parsed.server = Some(other["--server=".len()..].to_owned());
            }
            "--user" => {
                index += 1;
                let value = args.get(index).ok_or_else(|| {
                    ReplayError::Format("--user needs a name".into())
                })?;
                parsed.user = Some(value.clone());
            }
            other if other.starts_with("--user=") => {
                parsed.user = Some(other["--user=".len()..].to_owned());
            }
            "--at" => {
                index += 1;
                let value = args.get(index).ok_or_else(|| {
                    ReplayError::Format("--at needs milliseconds".into())
                })?;
                parsed.at.push(parse_millis("--at", value)?);
            }
            other if other.starts_with("--at=") => {
                parsed.at.push(parse_millis("--at", &other["--at=".len()..])?);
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

fn parse_speed(value: &str) -> Result<f64> {
    let speed = value
        .parse::<f64>()
        .map_err(|_| ReplayError::Format(format!("--speed {value:?} is not a number")))?;
    if !speed.is_finite() || !(playback::MIN_SPEED..=playback::MAX_SPEED).contains(&speed) {
        return Err(ReplayError::Format(format!(
            "--speed {value:?} is outside {}..={}",
            playback::MIN_SPEED,
            playback::MAX_SPEED
        )));
    }
    Ok(speed)
}

fn parse_millis(flag: &str, value: &str) -> Result<i64> {
    value
        .parse::<i64>()
        .map_err(|_| ReplayError::Format(format!("{flag} {value:?} is not milliseconds")))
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

fn cmd_from_capture(parsed: &Parsed) -> Result<CommandOutput> {
    let source = positional_path(parsed, 0, "<capture>")?;
    let target = positional_path(parsed, 1, "<out.rewind|out.mcpr>")?;
    let mut config = CaptureConfig::new_1_8_9();
    if let Some(server) = &parsed.server {
        config.server_name = Some(server.clone());
    }
    if let Some(user) = &parsed.user {
        config.username = Some(user.clone());
    }
    let report = capture::from_capture(source, target, &config)?;
    let text = render_capture(&report);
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

fn cmd_snapshots(parsed: &Parsed) -> Result<CommandOutput> {
    let path = positional_path(parsed, 0, "<file>")?;
    let replay = Replay::open(path)?;
    let catalog = crate::snapshot::SnapshotCatalog::from_replay(&replay)?;

    let mut text = String::new();
    writeln!(text, "path:      {path}").unwrap();
    writeln!(text, "format:    {}", replay.format.as_str()).unwrap();
    writeln!(text, "snapshots: {}", catalog.count).unwrap();
    if !catalog.points.is_empty() {
        writeln!(
            text,
            "{:>8}  {:>9}  {:>7}  {:>9}  {:<8}  {:<20}  {:>8}  {:>6}  {:>4}  {:>6}",
            "id", "time(ms)", "packets", "bytes", "encoding", "player", "entities", "chunks",
            "obj", "scores"
        )
        .unwrap();
        for row in &catalog.points {
            let (player, entities, chunks, objectives, scores) = match &row.summary {
                Some(summary) => (
                    summary
                        .player
                        .as_ref()
                        .and_then(|player| player.name.clone())
                        .unwrap_or_else(|| "-".to_owned()),
                    summary.entities,
                    summary.chunks,
                    summary.objectives,
                    summary.scores,
                ),
                None => ("-".to_owned(), 0, 0, 0, 0),
            };
            writeln!(
                text,
                "{:>8}  {:>9}  {:>7}  {:>9}  {:<8}  {:<20}  {:>8}  {:>6}  {:>4}  {:>6}",
                row.id,
                row.time_ms,
                row.packets,
                row.bytes,
                row.encoding.unwrap_or("-"),
                player,
                entities,
                chunks,
                objectives,
                scores
            )
            .unwrap();
        }
    }

    Ok(CommandOutput {
        text,
        json: serde_json::to_value(&catalog)?,
        json_selected: parsed.json,
    })
}

fn cmd_play(parsed: &Parsed) -> Result<CommandOutput> {
    let path = positional_path(parsed, 0, "<file>")?;
    if !parsed.dry_run {
        return Err(ReplayError::Format(
            "play has no game attached; use --dry-run to print the timeline".into(),
        ));
    }
    let replay = Replay::open(path)?;
    let mut state = PlaybackState::from_replay(&replay)?;
    let speed = match parsed.speed {
        Some(speed) => state.set_speed(speed)?,
        None => state.speed(),
    };

    let duration = state.duration_ms();
    let from = parsed.from.unwrap_or(0);
    let to = match &parsed.to {
        Some(value) => parse_millis("--to", value)?,
        None => duration,
    };
    if from < 0 || to < 0 || to < from {
        return Err(ReplayError::Format(format!(
            "--from {from} / --to {to} is not a playback window"
        )));
    }
    let from = from.min(duration);
    let to = to.clamp(from, duration);
    let selection = state.seek(from);

    let window_count = state.window(from, to).count();
    let limit = if parsed.all {
        window_count
    } else {
        parsed.limit.unwrap_or(DEFAULT_DUMP_LIMIT)
    };
    let rows: Vec<&PlaybackEvent> = state.window(from, to).take(limit).collect();
    let truncated = rows.len() < window_count;
    let stats = state.stats();

    let mut text = String::new();
    writeln!(text, "path:      {path}").unwrap();
    writeln!(text, "format:    {}", replay.format.as_str()).unwrap();
    writeln!(
        text,
        "duration:  {} ({} ms)",
        format_duration(duration),
        duration
    )
    .unwrap();
    writeln!(text, "window:    {from}..{to} ms at {speed}x").unwrap();
    match &selection {
        Some(selection) => writeln!(
            text,
            "snapshot:  {} at {} ms (gap {} ms)",
            selection.id, selection.snapshot_ms, selection.gap_ms
        )
        .unwrap(),
        None => writeln!(text, "snapshot:  none").unwrap(),
    }
    writeln!(
        text,
        "records:   {} in stream, {window_count} in window",
        stats.records
    )
    .unwrap();
    if stats.malformed() > 0 || stats.out_of_order > 0 {
        writeln!(
            text,
            "fixed:     {} malformed timestamp(s), {} out of order",
            stats.malformed(),
            stats.out_of_order
        )
        .unwrap();
    }
    writeln!(
        text,
        "{:>6}  {:>9}  {:>9}  {:>5}  {:<14}  {:<10}  {:>6}",
        "#", "time(ms)", "wall(ms)", "id", "event", "kind", "bytes"
    )
    .unwrap();
    for event in &rows {
        writeln!(
            text,
            "{:>6}  {:>9}  {:>9}  {:>5}  {:<14}  {:<10}  {:>6}",
            event.index,
            event.time_ms,
            state.wall_time_ms(event.time_ms),
            event.packet_id,
            event.event.unwrap_or("-"),
            event.kind.map(|kind| kind.as_str()).unwrap_or("-"),
            event.body_len
        )
        .unwrap();
    }
    if truncated {
        writeln!(
            text,
            "... showing {} of {window_count} event(s); --all or --limit N for more",
            rows.len()
        )
        .unwrap();
    }

    let snapshot_json = match &selection {
        Some(selection) => json!({
            "id": selection.id,
            "snapshotMs": selection.snapshot_ms,
            "targetMs": selection.target_ms,
            "gapMs": selection.gap_ms,
        }),
        None => Value::Null,
    };
    let rows_json: Vec<Value> = rows
        .iter()
        .map(|event| {
            json!({
                "index": event.index,
                "timeMs": event.time_ms,
                "wallMs": state.wall_time_ms(event.time_ms),
                "packetId": event.packet_id,
                "event": event.event,
                "kind": event.kind.map(|kind| kind.as_str()),
                "class": event.class.as_str(),
                "bytes": event.body_len,
            })
        })
        .collect();
    let json = json!({
        "path": path,
        "format": replay.format.as_str(),
        "durationMs": duration,
        "speed": speed,
        "fromMs": from,
        "toMs": to,
        "records": stats.records,
        "inWindow": window_count,
        "truncated": truncated,
        "snapshot": snapshot_json,
        "stats": {
            "records": stats.records,
            "missingTimestamps": stats.missing_timestamps,
            "negativeTimestamps": stats.negative_timestamps,
            "outOfOrder": stats.out_of_order,
        },
        "events": rows_json,
    });

    Ok(CommandOutput {
        text,
        json,
        json_selected: parsed.json,
    })
}

/// A target that formats each packet as one stream line and, unless quiet,
/// prints it as it arrives so `feed` is visible while it is paced.
struct TextTarget {
    lines: Vec<String>,
    echo: bool,
}

impl TextTarget {
    fn new(echo: bool) -> Self {
        Self {
            lines: Vec::new(),
            echo,
        }
    }
}

impl ReplayTarget for TextTarget {
    fn on_packet(
        &mut self,
        direction: ojbs_proto::Direction,
        state: ojbs_proto::State,
        id: i32,
        body: &[u8],
    ) -> Result<crate::feed::Delivery> {
        let line = format!(
            "{:<11}  {:<9}  0x{id:02X}  {:>5} bytes  {}",
            format!("{direction:?}").to_ascii_lowercase(),
            format!("{state:?}").to_ascii_lowercase(),
            body.len(),
            hex_preview(body, 16)
        );
        if self.echo {
            println!("{line}");
        }
        self.lines.push(line);
        Ok(crate::feed::Delivery::Sent)
    }
}

fn hex_preview(bytes: &[u8], cap: usize) -> String {
    let shown = bytes.len().min(cap);
    let mut out = String::with_capacity(shown * 3 + 3);
    for byte in &bytes[..shown] {
        if !out.is_empty() {
            out.push(' ');
        }
        out.push_str(&format!("{byte:02x}"));
    }
    if shown < bytes.len() {
        out.push_str(" ..");
    }
    out
}

fn cmd_feed(parsed: &Parsed) -> Result<CommandOutput> {
    let path = positional_path(parsed, 0, "<file>")?;
    let replay = Replay::open(path)?;

    let target_addr = parsed.to.clone();
    let directions = match (&parsed.direction, &target_addr) {
        (Some(value), _) => DirectionFilter::parse(value)?,
        // Injecting into a server means only what a client may send.
        (None, Some(_)) => DirectionFilter::SERVERBOUND,
        (None, None) => DirectionFilter::ALL,
    };
    let speed = parsed.speed.unwrap_or(feed::DEFAULT_FEED_SPEED);
    let config = FeedConfig::new(speed).directions(directions);

    let mut pacer = RealPacer::new();
    let mut lines = Vec::new();
    let report: FeedReport = match &target_addr {
        Some(addr) => {
            let (mut client, _joined) = ojbs_proto::login_offline(addr, "ojbs-replay")
                .map_err(|err| ReplayError::Format(format!("feed: connect {addr}: {err}")))?;
            let result = {
                let mut target = TcpClientTarget::new(&mut client);
                feed::feed_replay(&replay, &mut target, &mut pacer, &config)
            };
            // Drain the join leftovers before closing: a socket dropped with
            // unread data can reset the connection and lose the injected tail.
            let _ = client.set_read_timeout(std::time::Duration::from_millis(100));
            for _ in 0..256 {
                match client.next_event() {
                    Ok(ojbs_proto::ClientEvent::Timeout) | Err(_) => break,
                    Ok(_) => continue,
                }
            }
            client.disconnect();
            result?
        }
        None => {
            let mut target = TextTarget::new(!parsed.json);
            let report = feed::feed_replay(&replay, &mut target, &mut pacer, &config)?;
            lines = target.lines;
            report
        }
    };

    let mut text = String::new();
    writeln!(text, "path:      {path}").unwrap();
    writeln!(text, "format:    {}", replay.format.as_str()).unwrap();
    writeln!(
        text,
        "target:    {}",
        target_addr.as_deref().unwrap_or("stdout")
    )
    .unwrap();
    writeln!(
        text,
        "pacing:    {} at {speed}x ({})",
        if config.pace { "real-time" } else { "unthrottled" },
        directions.as_str()
    )
    .unwrap();
    writeln!(
        text,
        "packets:   {} sent, {} dropped, {} Lunar skipped, {} undecodable",
        report.delivered, report.dropped, report.lunar_skipped, report.undecodable
    )
    .unwrap();
    writeln!(
        text,
        "clock:     {} ms wall, playhead at {} ms",
        report.wall_ms, report.media_ms
    )
    .unwrap();
    match &report.held {
        Some(held) => writeln!(
            text,
            "held:      record #{} at {} ms (0x{:02X}, {} bytes)",
            held.index, held.time_ms, held.id, held.body_len
        )
        .unwrap(),
        None => writeln!(text, "held:      none (complete)").unwrap(),
    }
    for line in &lines {
        writeln!(text, "{line}").unwrap();
    }

    let held_json = report.held.as_ref().map(|held| {
        json!({
            "index": held.index,
            "timeMs": held.time_ms,
            "direction": format!("{:?}", held.direction).to_ascii_lowercase(),
            "state": format!("{:?}", held.state).to_ascii_lowercase(),
            "id": held.id,
            "bytes": held.body_len,
        })
    });
    let json = json!({
        "path": path,
        "format": replay.format.as_str(),
        "target": target_addr,
        "speed": speed,
        "direction": directions.as_str(),
        "pacing": config.pace,
        "packets": report.packets,
        "delivered": report.delivered,
        "dropped": report.dropped,
        "lunarSkipped": report.lunar_skipped,
        "undecodable": report.undecodable,
        "held": held_json,
        "mediaMs": report.media_ms,
        "wallMs": report.wall_ms,
        "lines": lines,
    });
    Ok(CommandOutput {
        text,
        json,
        json_selected: parsed.json,
    })
}

fn cmd_analyze(parsed: &Parsed) -> Result<CommandOutput> {
    let path = positional_path(parsed, 0, "<file>")?;
    let replay = Replay::open(path)?;
    let mut world = ReplayWorld::try_from_replay(&replay)?;
    let duration = replay.duration_ms()?;

    let mut points: Vec<i64> = if parsed.at.is_empty() {
        world.snapshot_points().to_vec()
    } else {
        parsed.at.clone()
    };
    // Default with no keyframes: the final world. Negative times clamp to 0.
    if points.is_empty() {
        points.push(duration);
    }
    let mut seen = std::collections::BTreeSet::new();
    points.retain(|time| *time >= 0 && seen.insert(*time));

    let snapshots: Vec<WorldSnapshot> = points.iter().map(|time| world.step_to(*time)).collect();

    let mut text = String::new();
    writeln!(text, "path:      {path}").unwrap();
    writeln!(text, "format:    {}", replay.format.as_str()).unwrap();
    writeln!(
        text,
        "duration:  {} ({} ms)",
        format_duration(duration),
        duration
    )
    .unwrap();
    writeln!(text, "points:    {}", snapshots.len()).unwrap();
    for snapshot in &snapshots {
        render_world_snapshot(&mut text, snapshot);
    }

    let json = json!({
        "path": path,
        "format": replay.format.as_str(),
        "durationMs": duration,
        "packets": world.packet_count(),
        "truncated": world.truncated(),
        "points": snapshots,
    });
    Ok(CommandOutput {
        text,
        json,
        json_selected: parsed.json,
    })
}

fn render_world_snapshot(out: &mut String, snapshot: &WorldSnapshot) {
    let player = &snapshot.player;
    writeln!(out, "--- t={} ms ---", snapshot.time_ms).unwrap();
    writeln!(
        out,
        "player:    pos=({:.2},{:.2},{:.2}) yaw={:.1} pitch={:.1} hp={:.1} food={} gm={} dim={} effects={}",
        player.x,
        player.y,
        player.z,
        player.yaw,
        player.pitch,
        player.health,
        player.food,
        player.gamemode,
        player.dimension,
        player.effects
    )
    .unwrap();
    if snapshot.nearest.is_empty() {
        writeln!(out, "nearest:   -").unwrap();
    } else {
        for entity in &snapshot.nearest {
            let name = match &entity.name {
                Some(name) => format!("{name} ({})", entity.kind),
                None => entity.kind.to_owned(),
            };
            writeln!(
                out,
                "nearest:   #{} {name} at ({:.2},{:.2},{:.2}) {:.2}b",
                entity.entity_id, entity.x, entity.y, entity.z, entity.distance
            )
            .unwrap();
        }
    }
    writeln!(
        out,
        "world:     chunks={} entities={}",
        snapshot.chunks, snapshot.entity_count
    )
    .unwrap();
    writeln!(
        out,
        "scoreboard: {} objective(s), {} score(s)",
        snapshot.scoreboard.objectives.len(),
        snapshot.scoreboard.score_count
    )
    .unwrap();
    if let Some(sidebar) = &snapshot.scoreboard.sidebar {
        writeln!(
            out,
            "sidebar:   {} {:?} ({} row(s))",
            sidebar.objective,
            sidebar.title,
            sidebar.rows.len()
        )
        .unwrap();
        render_score_rows(out, &sidebar.rows);
    }
    for team in &snapshot.teams {
        let members = if team.members.is_empty() {
            "-".to_owned()
        } else {
            team.members.join(", ")
        };
        writeln!(
            out,
            "team:      {} {:?} color={} members={}",
            team.name,
            team.display_name,
            team.color,
            members
        )
        .unwrap();
    }
    writeln!(
        out,
        "step:      applied={} skipped={} serverbound={} nonplay={} lunar={}",
        snapshot.applied, snapshot.skipped, snapshot.serverbound, snapshot.non_play, snapshot.lunar
    )
    .unwrap();
    writeln!(out, "summary:   {}", snapshot.summary).unwrap();
}

fn render_score_rows(out: &mut String, rows: &[crate::world::ScoreRow]) {
    for row in rows.iter().take(TEXT_ROWS_LIMIT) {
        writeln!(out, "           {:>6}  {}", row.value, row.entry).unwrap();
    }
    if rows.len() > TEXT_ROWS_LIMIT {
        writeln!(
            out,
            "           ... {} more row(s)",
            rows.len() - TEXT_ROWS_LIMIT
        )
        .unwrap();
    }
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

fn render_capture(report: &CaptureReport) -> String {
    let mut out = String::new();
    writeln!(
        out,
        "{} (capture) -> {} ({})",
        report.source, report.target, report.target_format
    )
    .unwrap();
    writeln!(
        out,
        "records: {} in, {} out; {} tick marker(s)",
        report.packets_in, report.packets_out, report.tick_markers
    )
    .unwrap();
    writeln!(
        out,
        "metadata: mc={}, server={}, user={}",
        report.mc_version,
        report.server.as_deref().unwrap_or("-"),
        report.user.as_deref().unwrap_or("-")
    )
    .unwrap();
    writeln!(out, "wrote {} bytes", report.bytes_out).unwrap();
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
        assert!(execute(&["play".into()]).is_err());
        assert!(execute(&["feed".into()]).is_err());
    }

    #[test]
    fn feed_flags_parse() {
        let parsed = parse(&[
            "feed".into(),
            "x.rewind".into(),
            "--speed".into(),
            "2".into(),
            "--to".into(),
            "127.0.0.1:25599".into(),
            "--direction".into(),
            "s2c".into(),
        ])
        .unwrap();
        assert_eq!(parsed.speed, Some(2.0));
        assert_eq!(parsed.to.as_deref(), Some("127.0.0.1:25599"));
        assert_eq!(parsed.direction.as_deref(), Some("s2c"));
    }

    #[test]
    fn play_flags_parse_and_are_range_checked() {
        let parsed = parse(&[
            "play".into(),
            "x.rewind".into(),
            "--dry-run".into(),
            "--speed".into(),
            "2".into(),
            "--from".into(),
            "100".into(),
            "--to=900".into(),
        ])
        .unwrap();
        assert!(parsed.dry_run);
        assert_eq!(parsed.speed, Some(2.0));
        assert_eq!(parsed.from, Some(100));
        assert_eq!(parsed.to.as_deref(), Some("900"));

        assert!(matches!(
            parse(&["play".into(), "x".into(), "--speed".into(), "0.1".into()]),
            Err(ReplayError::Format(_))
        ));
        assert!(matches!(
            parse(&["play".into(), "x".into(), "--speed=4.5".into()]),
            Err(ReplayError::Format(_))
        ));
        assert!(matches!(
            parse(&["play".into(), "x".into(), "--speed".into(), "fast".into()]),
            Err(ReplayError::Format(_))
        ));
        assert!(matches!(
            parse(&["play".into(), "x".into(), "--from".into()]),
            Err(ReplayError::Format(_))
        ));
        // --to is a raw value at parse time: millis for play, an address for
        // feed. play rejects a non-numeric window end once the file is open.
        let parsed = parse(&["play".into(), "x".into(), "--to".into(), "soon".into()]).unwrap();
        assert_eq!(parsed.to.as_deref(), Some("soon"));
        assert!(matches!(parse_millis("--to", "soon"), Err(ReplayError::Format(_))));

        // Without --dry-run there is no game to drive.
        assert!(matches!(
            execute(&["play".into(), "x.rewind".into()]),
            Err(ReplayError::Format(_))
        ));
    }
}
