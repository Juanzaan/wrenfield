//! `ojbs-apollo-mock` — Apollo mock server (research/46 G-09).
//!
//! Speaks the Apollo plugin channel on the Minecraft plugin-message path:
//! framed 1.8.9 play packets (`ojbs-proto` `FrameCodec`) carrying
//! PluginMessage payloads (`[string channel][bytes]`; packet `0x17` both
//! directions — S3B clientbound server→client, C17 serverbound
//! client→server).
//!
//! On connect the mock sends its server `REGISTER` (the channels it
//! supports); a client `REGISTER` is recorded and intersected with that
//! list, and scripted scenario messages are pushed to the client over the
//! overlap only. Inbound `lunar:apollo` (binary `Any`) and `apollo:json`
//! payloads are decoded and printed as normalised one-line summaries.

use std::io::{BufRead, ErrorKind, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::PathBuf;
use std::process::ExitCode;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::Duration;

use ojbs_apollo_mock::{
    family_of, handle_inbound, load_scenario, load_script, register_payload, route, run_script,
    summary_line, AgentMode, InboundAction, RunOptions, ScenarioMessage, Session, FAMILY_TYPES,
    MAX_PLUGIN_PAYLOAD, REGISTER_CHANNEL, SUPPORTED_CHANNELS,
};
use ojbs_proto::frame::{read_frame, Frame, FrameCodec, FrameError};
use ojbs_proto::varint::{Cursor, Writer};

/// Play-state PluginMessage packet id (1.8.9 protocol 47): S3B clientbound
/// (mock → client) and C17 serverbound (client → mock) share `0x17`.
const PLUGIN_MESSAGE_ID: i32 = 0x17;
/// Read poll slice for client sockets and the accept loop.
const POLL: Duration = Duration::from_millis(200);

static SHUTDOWN: AtomicBool = AtomicBool::new(false);

const USAGE: &str = "\
ojbs-apollo-mock - Apollo mock server (G-09): lunar:apollo / apollo:json plugin channels

usage:
  ojbs-apollo-mock [--bind <host:port>] [--scenario <file.json>]
                   [--max-clients <n>] [--no-wait-register]
  ojbs-apollo-mock run <scenario.json|dir> [--agent in-process|<dll>] [--verbose]
  ojbs-apollo-mock --list-families
  ojbs-apollo-mock --help

serve options:
  --bind <host:port>        listen address (default 127.0.0.1:25565)
  --scenario <file.json>    scripted messages to push after the client's REGISTER
                            (JSON array, max 256 steps: waypoint, beam, border,
                            cooldown, notification, title, team, staffmod, cosmetic)
  --max-clients <n>         simultaneous sessions (default 8)
  --no-wait-register        push the scenario on connect, before any REGISTER
  --list-families           print every emittable family and whether the
                            agent-side binary/JSON decoders support it, then exit

scenario runner (run):
  run <scenario.json|dir>   replay one scenario file, or every *.json in a directory,
                            printing PASS/FAIL per step and a summary
  --agent in-process        assert with the in-process decoded-message model (default)
  --agent <path>            interface-compatible slot for an agent DLL; live DLL driving
                            is not wired, the path is checked and assertions still use
                            the in-process model (reported in the summary)
  --verbose                 include the per-step wire trace in the output

shutdown: Ctrl-C, or type \"quit\" on stdin.";

const RUN_USAGE: &str = "\
ojbs-apollo-mock run - replay an Apollo mock scenario and assert each step

usage:
  ojbs-apollo-mock run <scenario.json|dir> [--agent in-process|<dll>] [--verbose]

steps (JSON object: name, optional description, steps array, max 256):
  expect_client_register   channels=[...] handshake=true|false intersection=[...]
  send_fixture             fixture=\"module/case\" encoding=auto|binary|json
  send_raw                 hex=<hex> | file=<path> channel=<chan> decodable=true|false
  expect_agent_state       module=<family> assert=\"<field>=<value>\"  (~value = contains)
  sleep_ms                 ms=<0..10000>
  expect_reply             type=<type url | bare type | channel>
  disconnect               client drops; mock session is torn down
  reconnect                new connection; mock re-sends REGISTER, agent model persists

Every step takes a canonical object form {\"step\":\"send_fixture\",...} or the
terse {\"send_fixture\":\"team/update\"} form.

agent mode:
  in-process  decodes every push with ojbs_core codecs and applies it to a bounded
              AgentModel (typed state for the asserted families + per-module counts
              and last summaries). Not the agent's ApolloModuleState and no live client.
  <dll path>  acknowledged, not driven; the report's agent= field says so.

probes (expect_agent_state):
  every module: count, present, last_type, last_summary
  waypoint: names, name, world, x, y, z, color, hidden, show_beam, prevent_removal
  beam: names, name, world, x, y, z, color
  border: names, name, world, min_x, min_z, max_x, max_z, color
  cooldown: names, name, duration_ms
  notification: notifications, title, description, resource
  title: titles, title_type, scale, message
  team: members, players
  staffmod: mods, mod_count
  hologram: names, name, lines, text, world, x, y, z, through_walls
  chat: tabs, buttons, popups, live, name, text, tab_id
  player: handshakes";

/// Install a console control handler on Windows so Ctrl-C sets the shutdown
/// flag instead of killing the process mid-frame. Other platforms rely on
/// the stdin `quit` line (and the default SIGINT teardown).
#[cfg(windows)]
fn install_ctrl_c_handler() {
    use windows::Win32::System::Console::SetConsoleCtrlHandler;

    extern "system" fn handler(ctrl_type: u32) -> windows::Win32::Foundation::BOOL {
        // CTRL_C_EVENT = 0, CTRL_BREAK_EVENT = 1, CTRL_CLOSE_EVENT = 2,
        // CTRL_LOGOFF_EVENT = 5, CTRL_SHUTDOWN_EVENT = 6.
        match ctrl_type {
            0 | 1 | 2 | 5 | 6 => {
                SHUTDOWN.store(true, Ordering::SeqCst);
                windows::Win32::Foundation::BOOL(1) // TRUE: handled
            }
            _ => windows::Win32::Foundation::BOOL(0),
        }
    }
    // SAFETY: handler only flips an atomic flag; no other state is touched.
    unsafe {
        let _ = SetConsoleCtrlHandler(Some(handler), true);
    }
}

#[cfg(not(windows))]
fn install_ctrl_c_handler() {}

fn main() -> ExitCode {
    match run(std::env::args().skip(1).collect()) {
        Ok(()) => ExitCode::SUCCESS,
        Err(err) => {
            eprintln!("ojbs-apollo-mock: {err}");
            ExitCode::FAILURE
        }
    }
}

struct Cli {
    bind: String,
    scenario: Option<String>,
    max_clients: usize,
    no_wait_register: bool,
    list_families: bool,
}

fn run(args: Vec<String>) -> Result<(), String> {
    if args.first().map(String::as_str) == Some("run") {
        return run_scenarios(&args[1..]);
    }
    let mut cli = Cli {
        bind: "127.0.0.1:25565".to_string(),
        scenario: None,
        max_clients: ojbs_apollo_mock::DEFAULT_MAX_CLIENTS,
        no_wait_register: false,
        list_families: false,
    };
    let mut index = 0;
    while index < args.len() {
        match args[index].as_str() {
            "-h" | "--help" | "help" => {
                println!("{USAGE}");
                return Ok(());
            }
            "--list-families" => cli.list_families = true,
            "--bind" => {
                index += 1;
                cli.bind = args
                    .get(index)
                    .ok_or("--bind needs a value (host:port)")?
                    .clone();
            }
            "--scenario" => {
                index += 1;
                cli.scenario = Some(
                    args.get(index)
                        .ok_or("--scenario needs a file path")?
                        .clone(),
                );
            }
            "--max-clients" => {
                index += 1;
                let raw = args.get(index).ok_or("--max-clients needs a value")?;
                cli.max_clients = raw
                    .parse::<usize>()
                    .map_err(|_| format!("invalid --max-clients {raw:?}"))?;
                if cli.max_clients == 0 {
                    return Err("--max-clients must be at least 1".into());
                }
            }
            "--no-wait-register" => cli.no_wait_register = true,
            flag if flag.starts_with('-') => return Err(format!("unknown flag {flag:?} (try --help)")),
            other => return Err(format!("unexpected argument {other:?} (try --help)")),
        }
        index += 1;
    }

    if cli.list_families {
        print_families();
        return Ok(());
    }
    serve(&cli)
}

fn print_families() {
    println!("family        type                                                        binary  json");
    let mut current = "";
    for family in FAMILY_TYPES {
        let name = family_of(family.type_name);
        if name != current {
            current = name;
            println!();
        }
        println!(
            "{:<13} {:<58} {:<7} {}",
            name,
            family.type_name,
            if family.binary_supported { "agent" } else { "-" },
            if family.json_supported { "agent" } else { "-" }
        );
    }
    let json_count = FAMILY_TYPES.iter().filter(|f| f.json_supported).count();
    let binary_count = FAMILY_TYPES
        .iter()
        .filter(|f| f.binary_supported)
        .count();
    println!();
    println!(
        "{} types: agent binary decoder {} / {}, agent json decoder {} / {}",
        FAMILY_TYPES.len(),
        binary_count,
        FAMILY_TYPES.len(),
        json_count,
        FAMILY_TYPES.len()
    );
    println!("binary = apollo::decode_any_ext (lunar:apollo path)");
    println!("json   = apollo_client::json_message match arms (apollo:json path)");
}

fn run_scenarios(args: &[String]) -> Result<(), String> {
    let mut agent = AgentMode::InProcess;
    let mut verbose = false;
    let mut target: Option<PathBuf> = None;
    let mut index = 0;
    while index < args.len() {
        match args[index].as_str() {
            "-h" | "--help" | "help" => {
                println!("{RUN_USAGE}");
                return Ok(());
            }
            "--verbose" | "-v" => verbose = true,
            "--agent" => {
                index += 1;
                let spec = args
                    .get(index)
                    .ok_or("--agent needs a value (in-process or a dll path)")?;
                if spec == "in-process" {
                    agent = AgentMode::InProcess;
                } else {
                    let path = PathBuf::from(spec);
                    if !path.is_file() {
                        return Err(format!(
                            "--agent {}: not a file (use `in-process` for the decoded-message model)",
                            path.display()
                        ));
                    }
                    agent = AgentMode::ExternalDll(path);
                }
            }
            flag if flag.starts_with('-') => {
                return Err(format!("unknown flag {flag:?} (try `run --help`)"))
            }
            other => {
                if target.is_some() {
                    return Err(format!("unexpected argument {other:?} (try `run --help`)"));
                }
                target = Some(PathBuf::from(other));
            }
        }
        index += 1;
    }
    let target = target.ok_or("run needs a scenario file or directory (try `run --help`)")?;
    let files = scenario_files(&target)?;
    let options = RunOptions {
        agent,
        verbose,
    };
    let mut failed_steps = 0usize;
    let mut total_steps = 0usize;
    for file in &files {
        let script = load_script(file).map_err(|e| e.to_string())?;
        let report = run_script(&script, &options);
        println!("{report}");
        if files.len() > 1 {
            println!();
        }
        failed_steps += report.failed();
        total_steps += report.steps.len();
    }
    if files.len() > 1 {
        println!(
            "{} scenario(s), {} step(s), {} failed",
            files.len(),
            total_steps,
            failed_steps
        );
    }
    if failed_steps > 0 {
        Err(format!("{failed_steps} step(s) failed"))
    } else {
        Ok(())
    }
}

fn scenario_files(target: &PathBuf) -> Result<Vec<PathBuf>, String> {
    if target.is_file() {
        return Ok(vec![target.clone()]);
    }
    if !target.is_dir() {
        return Err(format!("{}: not a file or directory", target.display()));
    }
    let mut files = Vec::new();
    let entries = std::fs::read_dir(target).map_err(|e| format!("{}: {e}", target.display()))?;
    for entry in entries {
        let path = entry.map_err(|e| format!("{}: {e}", target.display()))?.path();
        if path.is_file() && path.extension().and_then(|e| e.to_str()) == Some("json") {
            files.push(path);
        }
    }
    files.sort();
    if files.is_empty() {
        return Err(format!("{}: no *.json scenario files", target.display()));
    }
    Ok(files)
}

fn serve(cli: &Cli) -> Result<(), String> {
    let scenario: Vec<ScenarioMessage> = match &cli.scenario {
        Some(path) => load_scenario(path).map_err(|e| e.to_string())?,
        None => Vec::new(),
    };

    install_ctrl_c_handler();
    // stdin watcher: "quit"/"exit" (or EOF) requests a clean shutdown.
    std::thread::spawn(|| {
        let stdin = std::io::stdin();
        let mut lock = stdin.lock();
        let mut line = String::new();
        loop {
            line.clear();
            match lock.read_line(&mut line) {
                Ok(0) => break, // EOF
                Ok(_) => {
                    let trimmed = line.trim();
                    if trimmed == "quit" || trimmed == "exit" {
                        SHUTDOWN.store(true, Ordering::SeqCst);
                        break;
                    }
                }
                Err(_) => break,
            }
        }
    });

    let listener = TcpListener::bind(&cli.bind).map_err(|e| format!("bind {}: {e}", cli.bind))?;
    listener
        .set_nonblocking(true)
        .map_err(|e| format!("set_nonblocking: {e}"))?;
    println!(
        "[ojbs-apollo-mock] listening {} channels={} max_clients={} scenario_steps={} (Ctrl-C or 'quit' to stop)",
        listener
            .local_addr()
            .map(|a| a.to_string())
            .unwrap_or_else(|_| cli.bind.clone()),
        SUPPORTED_CHANNELS.join(","),
        cli.max_clients,
        scenario.len()
    );

    let scenario = Arc::new(scenario);
    let clients = Arc::new(AtomicUsize::new(0));
    while !SHUTDOWN.load(Ordering::SeqCst) {
        match listener.accept() {
            Ok((stream, peer)) => {
                let active = clients.load(Ordering::SeqCst);
                if active >= cli.max_clients {
                    eprintln!("[ojbs-apollo-mock] {peer}: refused (max clients reached)");
                    drop(stream);
                    continue;
                }
                let slot = ClientSlot::acquire(Arc::clone(&clients));
                println!("[ojbs-apollo-mock] {peer}: connected (client {})", active + 1);
                let steps = Arc::clone(&scenario);
                let push_on_connect = cli.no_wait_register;
                std::thread::spawn(move || {
                    // Held until the session thread ends, so a disconnected client
                    // frees its slot for the next connection.
                    let _slot = slot;
                    handle_client(stream, peer.to_string(), steps, push_on_connect);
                });
            }
            Err(ref e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                std::thread::sleep(Duration::from_millis(100));
            }
            Err(e) => {
                eprintln!("[ojbs-apollo-mock] accept: {e}");
                std::thread::sleep(Duration::from_millis(100));
            }
        }
    }
    println!("[ojbs-apollo-mock] shutdown requested, closing listener");
    Ok(())
}

/// One admitted client session. Dropping it (normal end or unwind) releases
/// the slot, so the admission count tracks live sessions instead of growing
/// for the lifetime of the process.
struct ClientSlot(Arc<AtomicUsize>);

impl ClientSlot {
    fn acquire(counter: Arc<AtomicUsize>) -> Self {
        counter.fetch_add(1, Ordering::SeqCst);
        Self(counter)
    }
}

impl Drop for ClientSlot {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Ordering::SeqCst);
    }
}

/// Encode one PluginMessage frame: `[string channel][payload]`.
fn plugin_frame(codec: &FrameCodec, channel: &str, payload: &[u8]) -> Result<Vec<u8>, String> {
    if payload.len() > MAX_PLUGIN_PAYLOAD {
        return Err(format!(
            "refusing to send {channel} payload of {} bytes (cap {MAX_PLUGIN_PAYLOAD})",
            payload.len()
        ));
    }
    let mut w = Writer::new();
    w.write_string(channel);
    w.write_bytes(payload);
    codec
        .encode(PLUGIN_MESSAGE_ID, &w.into_inner())
        .map_err(|e| e.to_string())
}

fn send_plugin(
    stream: &mut TcpStream,
    codec: &FrameCodec,
    channel: &str,
    payload: &[u8],
) -> Result<(), String> {
    let frame = plugin_frame(codec, channel, payload)?;
    stream
        .write_all(&frame)
        .map_err(|e| format!("write {channel}: {e}"))
}

fn push_scenario(
    stream: &mut TcpStream,
    codec: &FrameCodec,
    steps: &[ScenarioMessage],
    intersection: &[String],
    peer: &str,
) {
    for step in steps {
        match route(step, intersection) {
            Some((channel, payload)) => {
                match send_plugin(stream, codec, channel, &payload) {
                    Ok(()) => println!(
                        "[ojbs-apollo-mock] {peer} {}",
                        summary_line(channel, &step.message)
                    ),
                    Err(err) => eprintln!("[ojbs-apollo-mock] {peer} push failed: {err}"),
                }
            }
            None => eprintln!(
                "[ojbs-apollo-mock] {peer} skip {} (no route in intersection [{}])",
                step.message.type_name(),
                intersection.join(",")
            ),
        }
    }
}

/// Counts the bytes a frame read has taken, so a read timeout can be told apart
/// from a partially consumed frame (which must close the connection: the bytes
/// already read are gone).
struct CountingReader<R> {
    inner: R,
    consumed: u64,
}

impl<R: Read> Read for CountingReader<R> {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        let n = self.inner.read(buf)?;
        self.consumed += n as u64;
        Ok(n)
    }
}

/// Outcome of one non-blocking frame read.
enum PolledFrame {
    /// A complete frame.
    Frame(Frame),
    /// The read timed out before consuming anything: safe to try again.
    Idle,
    /// The connection is done (error, or a timeout mid-frame).
    Closed(FrameError),
}

fn poll_frame<R: Read>(reader: &mut CountingReader<R>, codec: &FrameCodec) -> PolledFrame {
    let before = reader.consumed;
    match read_frame(reader, codec) {
        Ok(frame) => PolledFrame::Frame(frame),
        Err(err) => {
            let idle = matches!(
                err,
                FrameError::Io { kind: ErrorKind::WouldBlock | ErrorKind::TimedOut, .. }
                    if reader.consumed == before
            );
            if idle {
                PolledFrame::Idle
            } else {
                PolledFrame::Closed(err)
            }
        }
    }
}

fn handle_client(
    mut stream: TcpStream,
    peer: String,
    scenario: Arc<Vec<ScenarioMessage>>,
    push_on_connect: bool,
) {
    let _ = stream.set_read_timeout(Some(POLL));
    let _ = stream.set_nodelay(true);
    let codec = FrameCodec::new();
    let mut session = Session::new();

    // Server REGISTER: name the channels this mock supports. A client that
    // recognises any of them (the agent does) replies with its own REGISTER
    // and its PlayerHandshakeMessage.
    let ours: Vec<String> = SUPPORTED_CHANNELS.iter().map(|s| s.to_string()).collect();
    let register = register_payload(&ours);
    if let Err(err) = send_plugin(&mut stream, &codec, REGISTER_CHANNEL, &register) {
        eprintln!("[ojbs-apollo-mock] {peer} send REGISTER failed: {err}");
        return;
    }
    println!(
        "[ojbs-apollo-mock] {peer} out REGISTER channels=\"{}\"",
        ours.join(",")
    );

    if push_on_connect && !scenario.is_empty() {
        push_scenario(&mut stream, &codec, &scenario, &ours, &peer);
    }

    let mut reader = CountingReader {
        inner: std::io::BufReader::new(match stream.try_clone() {
            Ok(clone) => clone,
            Err(err) => {
                eprintln!("[ojbs-apollo-mock] {peer} clone stream: {err}");
                return;
            }
        }),
        consumed: 0,
    };
    while !SHUTDOWN.load(Ordering::SeqCst) {
        let frame = match poll_frame(&mut reader, &codec) {
            PolledFrame::Frame(frame) => frame,
            PolledFrame::Idle => continue,
            PolledFrame::Closed(FrameError::Io {
                kind: ErrorKind::UnexpectedEof,
                ..
            }) => break,
            PolledFrame::Closed(other) => {
                eprintln!("[ojbs-apollo-mock] {peer} frame refused: {other}");
                break;
            }
        };
        if frame.id != PLUGIN_MESSAGE_ID {
            println!(
                "[ojbs-apollo-mock] {peer} in packet {:#x} {} bytes (ignored)",
                frame.id,
                frame.payload.len()
            );
            continue;
        }
        let mut cursor = Cursor::new(&frame.payload);
        let channel = match cursor.read_string(64) {
            Ok(channel) => channel,
            Err(err) => {
                eprintln!("[ojbs-apollo-mock] {peer} refused: bad plugin channel: {err}");
                continue;
            }
        };
        let payload = cursor.rest().to_vec();
        match handle_inbound(&mut session, &channel, &payload) {
            InboundAction::Summary(line) => {
                println!("[ojbs-apollo-mock] {peer} {line}");
            }
            InboundAction::Ignored(line) => {
                println!("[ojbs-apollo-mock] {peer} {line}");
            }
            InboundAction::Registered {
                offered,
                intersection,
            } => {
                println!(
                    "[ojbs-apollo-mock] {peer} in REGISTER channels=\"{}\" intersection=\"{}\"",
                    offered.join(","),
                    intersection.join(",")
                );
                if !scenario.is_empty() {
                    push_scenario(&mut stream, &codec, &scenario, &intersection, &peer);
                }
            }
            InboundAction::Refused(reason) => {
                eprintln!("[ojbs-apollo-mock] {peer} refused: {reason}");
                if payload.len() > MAX_PLUGIN_PAYLOAD {
                    break;
                }
            }
        }
    }
    let _ = stream.shutdown(std::net::Shutdown::Both);
    println!("[ojbs-apollo-mock] {peer} disconnected");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn help_and_list_families_run() {
        assert!(run(vec!["--help".into()]).is_ok());
        assert!(run(vec!["-h".into()]).is_ok());
        assert!(run(vec!["--list-families".into()]).is_ok());
    }

    #[test]
    fn rejects_unknown_flags() {
        assert!(run(vec!["--bogus".into()]).is_err());
        assert!(run(vec!["positional".into()]).is_err());
        assert!(run(vec!["--bind".into()]).is_err());
        assert!(run(vec!["--max-clients".into(), "0".into()]).is_err());
        assert!(run(vec!["--max-clients".into(), "x".into()]).is_err());
        assert!(run(vec!["--scenario".into(), "/nonexistent/scenario.json".into(), "--bind".into(), "127.0.0.1:0".into()]).is_err());
    }

    struct ScriptedReader {
        chunks: std::collections::VecDeque<Result<Vec<u8>, ErrorKind>>,
    }

    impl Read for ScriptedReader {
        fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
            match self.chunks.pop_front() {
                Some(Ok(bytes)) => {
                    let n = bytes.len().min(buf.len());
                    buf[..n].copy_from_slice(&bytes[..n]);
                    if n < bytes.len() {
                        self.chunks.push_front(Ok(bytes[n..].to_vec()));
                    }
                    Ok(n)
                }
                Some(Err(kind)) => Err(std::io::Error::new(kind, "scripted")),
                None => Ok(0),
            }
        }
    }

    #[test]
    fn a_timed_out_read_is_retried_only_when_nothing_was_consumed() {
        let codec = FrameCodec::new();
        let scripted = |chunks: Vec<Result<Vec<u8>, ErrorKind>>| CountingReader {
            inner: ScriptedReader {
                chunks: chunks.into(),
            },
            consumed: 0,
        };

        // Half a length prefix, then a timeout: retrying would resync on garbage.
        let mut reader = scripted(vec![Ok(vec![0x05]), Err(ErrorKind::TimedOut)]);
        assert!(matches!(
            poll_frame(&mut reader, &codec),
            PolledFrame::Closed(FrameError::Io { .. })
        ));

        // Timeout before any byte: an idle poll, safe to retry.
        let mut reader = scripted(vec![Err(ErrorKind::WouldBlock)]);
        assert!(matches!(poll_frame(&mut reader, &codec), PolledFrame::Idle));

        // A complete frame still decodes.
        let mut reader = scripted(vec![Ok(vec![0x01, 0x00])]);
        assert!(matches!(poll_frame(&mut reader, &codec), PolledFrame::Frame(_)));
    }

    #[test]
    fn client_slots_are_released_when_a_session_ends() {
        let counter = Arc::new(AtomicUsize::new(0));
        let first = ClientSlot::acquire(Arc::clone(&counter));
        assert_eq!(counter.load(Ordering::SeqCst), 1);
        // A second session would be refused at the limit of 1...
        assert!(counter.load(Ordering::SeqCst) >= 1);
        // ...until the first session thread ends.
        drop(first);
        assert_eq!(counter.load(Ordering::SeqCst), 0);
        let _second = ClientSlot::acquire(Arc::clone(&counter));
        assert_eq!(counter.load(Ordering::SeqCst), 1);
    }

    #[test]
    fn plugin_frame_carries_channel_and_payload() {
        let codec = FrameCodec::new();
        let frame = plugin_frame(&codec, "lunar:apollo", &[1, 2, 3]).unwrap();
        let decoded = codec.decode(&frame).unwrap();
        assert_eq!(decoded.id, PLUGIN_MESSAGE_ID);
        let mut cursor = Cursor::new(&decoded.payload);
        assert_eq!(cursor.read_string(64).unwrap(), "lunar:apollo");
        assert_eq!(cursor.rest(), &[1, 2, 3]);

        let oversized = vec![0u8; MAX_PLUGIN_PAYLOAD + 1];
        assert!(plugin_frame(&codec, "lunar:apollo", &oversized).is_err());
    }
}
