//! Saved servers for the Servers tab: `%APPDATA%\ojbs\servers.json`, plus the 1.8.9 server
//! list ping (protocol 47 status request) that fills in each entry's MOTD, player counts,
//! version and latency.
//!
//! The file is our own (never Lunar's) and holds a JSON array of
//! `{ "name": String, "address": String, "port"?: u16, "note"?: String }`. A missing file is
//! seeded with a couple of sensible defaults; a corrupt file is reported without being
//! overwritten until the user saves from the UI.
//!
//! `ojbs-proto` carries the same status ping (`ojbs_proto::status::ping`), but `ojbs-launch`
//! does not depend on that crate; the wire code below is kept local so this crate adds no
//! dependency. If the parent session adds `ojbs-proto` to `Cargo.toml`, this implementation can
//! be replaced by a thin wrapper without changing the [`ServerStatus`] / [`PingCache`] API.

use std::collections::HashMap;
use std::fs;
use std::io::{Read, Write};
use std::net::{TcpStream, ToSocketAddrs};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::config::atomic_write;

/// Default Minecraft port used when an entry has no explicit `port`.
pub const DEFAULT_PORT: u16 = 25565;
pub const MAX_NAME_LEN: usize = 48;
pub const MAX_ADDRESS_LEN: usize = 128;
pub const MAX_NOTE_LEN: usize = 120;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ServerEntry {
    pub name: String,
    pub address: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub port: Option<u16>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
}

impl Default for ServerEntry {
    fn default() -> Self {
        Self {
            name: String::new(),
            address: String::new(),
            port: None,
            note: None,
        }
    }
}

impl ServerEntry {
    /// `address:port` for list captions (port shown only when explicitly set).
    pub fn address_label(&self) -> String {
        match self.port {
            Some(p) => format!("{}:{p}", self.address),
            None => self.address.clone(),
        }
    }

    /// Effective port: the stored one or [`DEFAULT_PORT`].
    pub fn effective_port(&self) -> u16 {
        self.port.unwrap_or(DEFAULT_PORT)
    }
}

/// Outcome of loading `servers.json`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ServerLoad {
    pub entries: Vec<ServerEntry>,
    /// True when the file was missing and the defaults were written to disk.
    pub created: bool,
    pub error: Option<String>,
}

/// `<data_dir>\servers.json` (normally `%APPDATA%\ojbs\servers.json`).
pub fn servers_path(data_dir: &Path) -> PathBuf {
    data_dir.join("servers.json")
}

/// Small starter list written on first run.
pub fn default_servers() -> Vec<ServerEntry> {
    vec![
        ServerEntry {
            name: "Hypixel".to_string(),
            address: "mc.hypixel.net".to_string(),
            port: None,
            note: Some("Hypixel Network".to_string()),
        },
        ServerEntry {
            name: "AstralMC".to_string(),
            address: "astralmc.cc".to_string(),
            port: None,
            note: Some("AstralMC".to_string()),
        },
    ]
}

/// Tolerant parse of a `servers.json` document: top-level array (or `{ "servers": [...] }`).
/// Entries without a usable address are skipped; a string port is accepted.
pub fn parse_servers(root: &Value) -> Result<Vec<ServerEntry>, String> {
    let items = match root {
        Value::Array(items) => items,
        Value::Object(map) => match map.get("servers") {
            Some(Value::Array(items)) => items,
            _ => return Err("expected a JSON array of servers".to_string()),
        },
        _ => return Err("expected a JSON array of servers".to_string()),
    };
    let mut entries = Vec::new();
    for item in items {
        let Some(obj) = item.as_object() else {
            continue;
        };
        let text = |key: &str| -> String {
            obj.get(key)
                .and_then(Value::as_str)
                .map(str::trim)
                .unwrap_or("")
                .to_string()
        };
        let address = text("address");
        if address.is_empty() {
            continue;
        }
        let raw_name = text("name");
        let name = if raw_name.is_empty() {
            address.clone()
        } else {
            raw_name
        };
        let port = match obj.get("port") {
            Some(Value::Number(n)) => n.as_u64().and_then(|p| u16::try_from(p).ok()).filter(|p| *p > 0),
            Some(Value::String(s)) => s.trim().parse::<u16>().ok().filter(|p| *p > 0),
            _ => None,
        };
        let note = text("note");
        entries.push(ServerEntry {
            name,
            address,
            port,
            note: (!note.is_empty()).then_some(note),
        });
    }
    Ok(entries)
}

/// Load `servers.json`. Missing file → write [`default_servers`] and report `created`.
/// Corrupt file → defaults returned with `error` set and the file left untouched.
pub fn load_servers(path: &Path) -> ServerLoad {
    match fs::read(path) {
        Ok(bytes) => match serde_json::from_slice::<Value>(&bytes) {
            Ok(root) => match parse_servers(&root) {
                Ok(entries) => ServerLoad {
                    entries,
                    created: false,
                    error: None,
                },
                Err(e) => ServerLoad {
                    entries: default_servers(),
                    created: false,
                    error: Some(format!("{}: {e}; showing defaults", path.display())),
                },
            },
            Err(e) => ServerLoad {
                entries: default_servers(),
                created: false,
                error: Some(format!(
                    "{} is not valid JSON ({e}); showing defaults without overwriting it",
                    path.display()
                )),
            },
        },
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            let entries = default_servers();
            let error = match save_servers(path, &entries) {
                Ok(()) => None,
                Err(write_err) => Some(format!("could not create {}: {write_err}", path.display())),
            };
            ServerLoad {
                entries,
                created: true,
                error,
            }
        }
        Err(e) => ServerLoad {
            entries: default_servers(),
            created: false,
            error: Some(format!("could not read {}: {e}; showing defaults", path.display())),
        },
    }
}

/// Persist the server list atomically (temp file + rename) as a pretty JSON array.
pub fn save_servers(path: &Path, entries: &[ServerEntry]) -> Result<(), String> {
    let json = serde_json::to_vec_pretty(entries).map_err(|e| format!("serialize servers: {e}"))?;
    atomic_write(path, &json)
}

/// Validate the add/edit form fields into a [`ServerEntry`].
pub fn form_to_entry(
    name: &str,
    address: &str,
    port_text: &str,
    note: &str,
) -> Result<ServerEntry, String> {
    let address = address.trim();
    if address.is_empty() {
        return Err("Server address is required (for example mc.hypixel.net).".to_string());
    }
    if address.len() > MAX_ADDRESS_LEN {
        return Err(format!("Server address must be at most {MAX_ADDRESS_LEN} characters."));
    }
    if address.chars().any(|c| c.is_whitespace() || c.is_control()) {
        return Err("Server address cannot contain spaces.".to_string());
    }
    let port_text = port_text.trim();
    let port = if port_text.is_empty() {
        None
    } else {
        let parsed: u16 = port_text
            .parse()
            .map_err(|_| "Port must be a number between 1 and 65535 (or blank for 25565).".to_string())?;
        if parsed == 0 {
            return Err("Port must be a number between 1 and 65535 (or blank for 25565).".to_string());
        }
        Some(parsed)
    };
    let name = name.trim();
    if name.len() > MAX_NAME_LEN {
        return Err(format!("Server name must be at most {MAX_NAME_LEN} characters."));
    }
    let note = note.trim();
    if note.len() > MAX_NOTE_LEN {
        return Err(format!("Note must be at most {MAX_NOTE_LEN} characters."));
    }
    Ok(ServerEntry {
        name: if name.is_empty() {
            address.to_string()
        } else {
            name.to_string()
        },
        address: address.to_string(),
        port,
        note: (!note.is_empty()).then(|| note.to_string()),
    })
}

/// Apply a saved entry: replace `editing` when it is a valid index, otherwise append.
/// Returns the index of the saved entry.
pub fn upsert_server(entries: &mut Vec<ServerEntry>, editing: Option<usize>, entry: ServerEntry) -> usize {
    match editing {
        Some(index) if index < entries.len() => {
            entries[index] = entry;
            index
        }
        _ => {
            entries.push(entry);
            entries.len() - 1
        }
    }
}

/// Extra game args for `net.minecraft.client.main.Main`: `--server <address> --port <port>`.
/// Minecraft 1.8.9 parses both options and connects on startup (quickplay join).
pub fn quickplay_args(entry: &ServerEntry) -> Vec<String> {
    vec![
        "--server".to_string(),
        entry.address.clone(),
        "--port".to_string(),
        entry.effective_port().to_string(),
    ]
}

// ---------------------------------------------------------------------------
// Server list ping (1.8.9 / protocol 47 status request)
// ---------------------------------------------------------------------------

/// Protocol version sent in the handshake (Minecraft 1.8.9).
pub const PROTOCOL_1_8_9: i32 = 47;
/// Timeout used by the Servers tab for connect, read and write.
pub const PING_TIMEOUT: Duration = Duration::from_secs(3);
/// Largest status frame accepted (a base64 favicon is the bulk of it).
pub const MAX_STATUS_FRAME: usize = 2 * 1024 * 1024;
/// Largest status JSON string accepted.
pub const MAX_STATUS_JSON_BYTES: usize = 1024 * 1024;
const MAX_VARINT_BYTES: usize = 5;

/// One successful server list ping.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ServerStatus {
    pub version_name: String,
    pub protocol: i32,
    pub players_online: i32,
    pub players_max: i32,
    /// MOTD flattened to plain text with `§` colour codes stripped.
    pub motd: String,
    /// MOTD flattened with `§` codes kept, for a future coloured renderer.
    pub motd_raw: String,
    pub favicon: Option<String>,
    /// Measured ping/pong round trip.
    pub latency_ms: u64,
}

impl ServerStatus {
    /// `online/max` for a list row.
    pub fn players_label(&self) -> String {
        format!("{}/{}", self.players_online, self.players_max)
    }

    pub fn latency_label(&self) -> String {
        format!("{} ms", self.latency_ms)
    }

    /// First MOTD line (the MOTD may be two lines separated by `\n`).
    pub fn motd_first_line(&self) -> &str {
        self.motd.lines().next().unwrap_or("")
    }
}

/// Per-entry ping state for the Servers tab.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum PingState {
    /// Never pinged in this session.
    #[default]
    Idle,
    /// A ping is in flight (the UI shows "pinging...").
    Pinging,
    Online(ServerStatus),
    Offline(String),
}

impl PingState {
    pub fn is_pinging(&self) -> bool {
        matches!(self, Self::Pinging)
    }

    pub fn status(&self) -> Option<&ServerStatus> {
        match self {
            Self::Online(status) => Some(status),
            _ => None,
        }
    }

    /// One-line caption for a server row.
    pub fn label(&self) -> String {
        match self {
            Self::Idle => "not pinged".to_string(),
            Self::Pinging => "pinging...".to_string(),
            Self::Online(status) => format!(
                "online · {} players · {} · {}",
                status.players_label(),
                status.latency_label(),
                status.version_name
            ),
            Self::Offline(error) => format!("offline · {error}"),
        }
    }
}

/// Cache key: address case-insensitive, effective port.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
struct PingKey {
    address: String,
    port: u16,
}

impl PingKey {
    fn for_entry(entry: &ServerEntry) -> Self {
        Self {
            address: entry.address.trim().to_ascii_lowercase(),
            port: entry.effective_port(),
        }
    }
}

/// One ping result per saved entry, keyed by `(address, port)`.
///
/// The GUI flow is [`Self::mark_pinging`] → run [`ping_server`] off the UI thread →
/// [`Self::store`] when the result comes back; [`Self::refresh`] does that inline for tests and
/// simple callers, and [`Self::refresh_with`] takes the ping function so tests can inject one.
#[derive(Debug, Clone, Default)]
pub struct PingCache {
    entries: HashMap<PingKey, PingState>,
}

impl PingCache {
    pub fn state(&self, entry: &ServerEntry) -> PingState {
        self.entries
            .get(&PingKey::for_entry(entry))
            .cloned()
            .unwrap_or_default()
    }

    /// Mark an entry as in flight. False when it already was (the UI keeps one ping per row).
    pub fn mark_pinging(&mut self, entry: &ServerEntry) -> bool {
        let slot = self.entries.entry(PingKey::for_entry(entry)).or_default();
        if *slot == PingState::Pinging {
            return false;
        }
        *slot = PingState::Pinging;
        true
    }

    /// Store a finished result and return the new state.
    pub fn store(&mut self, entry: &ServerEntry, result: Result<ServerStatus, String>) -> PingState {
        let state = match result {
            Ok(status) => PingState::Online(status),
            Err(error) => PingState::Offline(error),
        };
        self.entries.insert(PingKey::for_entry(entry), state.clone());
        state
    }

    /// Drop one cached result (the next read is `Idle`).
    pub fn invalidate(&mut self, entry: &ServerEntry) {
        self.entries.remove(&PingKey::for_entry(entry));
    }

    pub fn clear(&mut self) {
        self.entries.clear();
    }

    /// Ping an entry with an injected implementation, replacing the cached result.
    pub fn refresh_with<F>(&mut self, entry: &ServerEntry, timeout: Duration, ping: F) -> PingState
    where
        F: FnOnce(&str, u16, Duration) -> Result<ServerStatus, String>,
    {
        self.mark_pinging(entry);
        let result = ping(entry.address.trim(), entry.effective_port(), timeout);
        self.store(entry, result)
    }

    /// Ping an entry over the network with [`PING_TIMEOUT`].
    pub fn refresh(&mut self, entry: &ServerEntry) -> PingState {
        self.refresh_with(entry, PING_TIMEOUT, ping_server)
    }
}

fn io_message(context: &str, error: std::io::Error) -> String {
    match error.kind() {
        std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut => {
            format!("{context}: timed out")
        }
        std::io::ErrorKind::UnexpectedEof => format!("{context}: connection closed"),
        _ => format!("{context}: {error}"),
    }
}

fn write_varint(out: &mut Vec<u8>, value: i32) {
    let mut v = value as u32;
    loop {
        let byte = (v & 0x7f) as u8;
        v >>= 7;
        if v == 0 {
            out.push(byte);
            return;
        }
        out.push(byte | 0x80);
    }
}

fn read_varint<R: Read>(reader: &mut R) -> Result<i32, String> {
    let mut value: u32 = 0;
    for shift in 0..MAX_VARINT_BYTES {
        let mut byte = [0u8; 1];
        reader
            .read_exact(&mut byte)
            .map_err(|e| io_message("read VarInt", e))?;
        value |= u32::from(byte[0] & 0x7f) << (shift * 7);
        if byte[0] & 0x80 == 0 {
            return Ok(value as i32);
        }
    }
    Err("malformed VarInt (more than 5 bytes)".to_string())
}

fn write_string(out: &mut Vec<u8>, text: &str) {
    write_varint(out, text.len() as i32);
    out.extend_from_slice(text.as_bytes());
}

fn read_string<R: Read>(reader: &mut R, max: usize) -> Result<String, String> {
    let len = read_varint(reader)?;
    if len < 0 || len as usize > max {
        return Err(format!("string length {len} is out of range (max {max})"));
    }
    let mut buf = vec![0u8; len as usize];
    reader
        .read_exact(&mut buf)
        .map_err(|e| io_message("read string", e))?;
    String::from_utf8(buf).map_err(|e| format!("string is not UTF-8: {e}"))
}

fn write_packet(stream: &mut TcpStream, id: i32, body: &[u8]) -> Result<(), String> {
    let mut payload = Vec::with_capacity(body.len() + 5);
    write_varint(&mut payload, id);
    payload.extend_from_slice(body);
    let mut frame = Vec::with_capacity(payload.len() + 5);
    write_varint(&mut frame, payload.len() as i32);
    frame.extend_from_slice(&payload);
    stream
        .write_all(&frame)
        .map_err(|e| io_message("send", e))
}

/// Read one frame, check the packet id and return the payload after the id.
fn read_packet(stream: &mut TcpStream, expected_id: i32) -> Result<Vec<u8>, String> {
    let len = read_varint(stream)?;
    if len < 0 || len as usize > MAX_STATUS_FRAME {
        return Err(format!(
            "status frame length {len} is too large (max {MAX_STATUS_FRAME})"
        ));
    }
    let mut frame = vec![0u8; len as usize];
    stream
        .read_exact(&mut frame)
        .map_err(|e| io_message("read status frame", e))?;
    let mut payload = &frame[..];
    let id = read_varint(&mut payload)?;
    if id != expected_id {
        return Err(format!("unexpected packet id {id} (expected {expected_id})"));
    }
    Ok(payload.to_vec())
}

fn nonce() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|elapsed| elapsed.as_millis() as i64)
        .unwrap_or(0)
}

/// Ping `host:port` with the 1.8.9 status handshake and a ping/pong round trip.
///
/// `timeout` bounds connect, read and write. DNS resolution is not bounded (same limitation
/// as `ojbs_proto::status::ping`). Errors are one-line messages suitable for the UI.
pub fn ping_server(host: &str, port: u16, timeout: Duration) -> Result<ServerStatus, String> {
    let host = host.trim();
    if host.is_empty() {
        return Err("server address is empty".to_string());
    }
    let addresses = (host, port)
        .to_socket_addrs()
        .map_err(|e| format!("resolve {host}:{port}: {e}"))?;
    let mut stream = None;
    let mut last_error = None;
    for address in addresses {
        match TcpStream::connect_timeout(&address, timeout) {
            Ok(connected) => {
                stream = Some(connected);
                break;
            }
            Err(e) => last_error = Some(e),
        }
    }
    let mut stream = match (stream, last_error) {
        (Some(stream), _) => stream,
        (None, Some(e)) => return Err(io_message(&format!("connect {host}:{port}"), e)),
        (None, None) => return Err(format!("no addresses resolved for {host}")),
    };
    stream
        .set_read_timeout(Some(timeout))
        .map_err(|e| io_message("set read timeout", e))?;
    stream
        .set_write_timeout(Some(timeout))
        .map_err(|e| io_message("set write timeout", e))?;
    let _ = stream.set_nodelay(true);

    // Handshake: protocol 47, host, port, next state = status (1).
    let mut handshake = Vec::new();
    write_varint(&mut handshake, PROTOCOL_1_8_9);
    write_string(&mut handshake, host);
    handshake.extend_from_slice(&port.to_be_bytes());
    write_varint(&mut handshake, 1);
    write_packet(&mut stream, 0, &handshake)?;

    // Status request: id 0, empty body.
    write_packet(&mut stream, 0, &[])?;

    let mut payload = &read_packet(&mut stream, 0)?[..];
    let json = read_string(&mut payload, MAX_STATUS_JSON_BYTES)?;
    let mut status = parse_status_json(&json)?;

    // Ping/pong for the latency figure the server list shows.
    let payload = nonce();
    let started = Instant::now();
    write_packet(&mut stream, 1, &payload.to_be_bytes())?;
    let mut pong = &read_packet(&mut stream, 1)?[..];
    let mut received = [0u8; 8];
    pong.read_exact(&mut received)
        .map_err(|e| io_message("read pong", e))?;
    let received = i64::from_be_bytes(received);
    if received != payload {
        return Err(format!(
            "pong payload mismatch: sent {payload}, received {received}"
        ));
    }
    status.latency_ms = u64::try_from(started.elapsed().as_millis()).unwrap_or(u64::MAX);
    Ok(status)
}

/// Parse the status JSON tolerantly: missing or mistyped fields fall back to defaults.
pub fn parse_status_json(json: &str) -> Result<ServerStatus, String> {
    let value: Value =
        serde_json::from_str(json).map_err(|e| format!("invalid status JSON: {e}"))?;
    let version = value.get("version");
    let players = value.get("players");
    let motd_raw = value
        .get("description")
        .map(motd_text)
        .unwrap_or_default()
        .replace('\r', "");
    let int_field = |parent: Option<&Value>, key: &str| -> Option<i64> {
        parent?.get(key)?.as_i64()
    };
    Ok(ServerStatus {
        version_name: version
            .and_then(|v| v.get("name"))
            .and_then(Value::as_str)
            .unwrap_or("unknown")
            .to_string(),
        protocol: int_field(version, "protocol")
            .map(|v| v.clamp(i64::from(i32::MIN), i64::from(i32::MAX)) as i32)
            .unwrap_or(-1),
        players_online: int_field(players, "online")
            .map(|v| v.clamp(0, i64::from(i32::MAX)) as i32)
            .unwrap_or(0),
        players_max: int_field(players, "max")
            .map(|v| v.clamp(0, i64::from(i32::MAX)) as i32)
            .unwrap_or(0),
        motd: strip_color_codes(&motd_raw),
        motd_raw,
        favicon: value.get("favicon").and_then(Value::as_str).map(str::to_string),
        latency_ms: 0,
    })
}

/// Flatten a 1.8 chat component (string, object with `text`/`extra`, or array).
fn motd_text(description: &Value) -> String {
    fn flatten(value: &Value, out: &mut String) {
        match value {
            Value::String(text) => out.push_str(text),
            Value::Array(parts) => {
                for part in parts {
                    flatten(part, out);
                }
            }
            Value::Object(map) => {
                if let Some(text) = map.get("text").and_then(Value::as_str) {
                    out.push_str(text);
                }
                if let Some(extra) = map.get("extra") {
                    flatten(extra, out);
                }
            }
            _ => {}
        }
    }
    let mut out = String::new();
    flatten(description, &mut out);
    out
}

/// Remove legacy `§`-prefixed formatting codes (`§a`, `§l`, `§r`, ...).
pub fn strip_color_codes(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut chars = text.chars();
    while let Some(ch) = chars.next() {
        if ch == '§' {
            chars.next();
        } else {
            out.push(ch);
        }
    }
    out
}

// Wiring note for `app.rs` / `worker.rs` (owned by the parent session, not edited here):
// - hold `PingCache` next to `servers: Vec<ServerEntry>` in `App`;
// - on `paint_servers`, show `cache.state(entry).label()` under each row (and "pinging..."
//   while `is_pinging()`), plus a per-row Refresh button;
// - Refresh: `cache.mark_pinging(&entry)`, spawn a `std::thread` that runs
//   `servers::ping_server(&entry.address, entry.effective_port(), servers::PING_TIMEOUT)`
//   and posts the result back (the accounts token worker shows the channel pattern), then
//   `cache.store(&entry, result)` on the UI thread;
// - `cache.invalidate(&entry)` when a saved server's address/port changes or it is removed.

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU32, Ordering};

    static NEXT: AtomicU32 = AtomicU32::new(0);

    struct TempDir(PathBuf);

    impl TempDir {
        fn new(tag: &str) -> Self {
            let n = NEXT.fetch_add(1, Ordering::Relaxed);
            let dir = std::env::temp_dir().join(format!(
                "ojbs-gui-servers-{}-{}-{}",
                std::process::id(),
                tag,
                n
            ));
            let _ = fs::remove_dir_all(&dir);
            fs::create_dir_all(&dir).unwrap();
            Self(dir)
        }
    }

    impl Drop for TempDir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn missing_file_is_seeded_with_defaults_and_round_trips() {
        let tmp = TempDir::new("seed");
        let path = servers_path(&tmp.0);
        assert!(!path.exists());
        let first = load_servers(&path);
        assert!(first.created);
        assert!(first.error.is_none());
        assert_eq!(first.entries, default_servers());
        assert_eq!(first.entries.len(), 2);
        assert_eq!(first.entries[0].address, "mc.hypixel.net");
        assert_eq!(first.entries[1].address, "astralmc.cc");
        assert!(path.is_file());

        let second = load_servers(&path);
        assert!(!second.created);
        assert!(second.error.is_none());
        assert_eq!(second.entries, first.entries);

        // Stored JSON is a plain array with optional keys omitted.
        let root: Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
        assert!(root.is_array());
        assert!(root[0].get("port").is_none());
        assert!(root[0].get("note").is_some());

        // Explicit empty list is respected (not re-seeded).
        save_servers(&path, &[]).unwrap();
        let empty = load_servers(&path);
        assert!(empty.entries.is_empty());
        assert!(!empty.created);
    }

    #[test]
    fn parse_is_tolerant_of_shapes_and_junk() {
        let root = serde_json::json!([
            "junk",
            {"name": "Hypixel", "address": " mc.hypixel.net ", "port": 25565, "note": " main "},
            {"address": "astralmc.cc", "port": "25566"},
            {"address": "badport.example", "port": 70000},
            {"address": "zeroport.example", "port": 0},
            {"name": "NoAddress", "port": 1234},
            {"address": "noted.example", "note": ""}
        ]);
        let entries = parse_servers(&root).unwrap();
        assert_eq!(entries.len(), 5);
        assert_eq!(entries[0].name, "Hypixel");
        assert_eq!(entries[0].address, "mc.hypixel.net");
        assert_eq!(entries[0].port, Some(25565));
        assert_eq!(entries[0].note.as_deref(), Some("main"));
        assert_eq!(entries[0].address_label(), "mc.hypixel.net:25565");
        assert_eq!(entries[1].name, "astralmc.cc", "name defaults to address");
        assert_eq!(entries[1].port, Some(25566));
        assert_eq!(entries[2].port, None, "out-of-range port dropped");
        assert_eq!(entries[3].port, None, "port 0 dropped");
        assert_eq!(entries[4].note, None, "empty note dropped");
        assert_eq!(entries[4].effective_port(), 25565);

        // Wrapped object form and bad roots.
        let wrapped = serde_json::json!({"servers": [{"address": "a.example"}]});
        assert_eq!(parse_servers(&wrapped).unwrap()[0].address, "a.example");
        assert!(parse_servers(&serde_json::json!({"nope": []})).is_err());
        assert!(parse_servers(&serde_json::json!("x")).is_err());
    }

    #[test]
    fn corrupt_file_falls_back_without_overwriting() {
        let tmp = TempDir::new("corrupt");
        let path = servers_path(&tmp.0);
        fs::write(&path, b"{ not json").unwrap();
        let load = load_servers(&path);
        assert!(!load.created);
        assert!(load.error.unwrap().contains("not valid JSON"));
        assert_eq!(load.entries, default_servers());
        assert_eq!(fs::read(&path).unwrap(), b"{ not json", "corrupt file preserved");

        fs::write(&path, br#"{"nope": true}"#).unwrap();
        let load = load_servers(&path);
        assert!(load.error.unwrap().contains("expected a JSON array"));
        assert_eq!(load.entries, default_servers());
    }

    #[test]
    fn form_validation_normalizes_and_rejects_bad_input() {
        let entry = form_to_entry("  Hypixel ", " mc.hypixel.net ", " 25565 ", " main ").unwrap();
        assert_eq!(entry.name, "Hypixel");
        assert_eq!(entry.address, "mc.hypixel.net");
        assert_eq!(entry.port, Some(25565));
        assert_eq!(entry.note.as_deref(), Some("main"));

        let minimal = form_to_entry("", "astralmc.cc", "", "").unwrap();
        assert_eq!(minimal.name, "astralmc.cc");
        assert_eq!(minimal.port, None);
        assert_eq!(minimal.note, None);

        assert!(form_to_entry("x", "   ", "", "").unwrap_err().contains("address is required"));
        assert!(form_to_entry("x", "bad host", "", "").unwrap_err().contains("spaces"));
        assert!(form_to_entry("x", "a".repeat(129).as_str(), "", "").unwrap_err().contains("at most 128"));
        assert!(form_to_entry("x", "host", "99999", "").unwrap_err().contains("Port must be"));
        assert!(form_to_entry("x", "host", "0", "").unwrap_err().contains("Port must be"));
        assert!(form_to_entry("x", "host", "abc", "").unwrap_err().contains("Port must be"));
        assert!(form_to_entry("n".repeat(49).as_str(), "host", "", "").unwrap_err().contains("name"));
        assert!(form_to_entry("", "host", "", &"n".repeat(121)).is_err());
    }

    #[test]
    fn upsert_replaces_or_appends_and_quickplay_args_use_port() {
        let mut list = default_servers();
        let edited = ServerEntry {
            name: "Hypixel".into(),
            address: "mc.hypixel.net".into(),
            port: Some(25566),
            note: None,
        };
        let idx = upsert_server(&mut list, Some(0), edited.clone());
        assert_eq!(idx, 0);
        assert_eq!(list[0], edited);
        assert_eq!(list.len(), 2);

        let added = ServerEntry {
            name: "Local".into(),
            address: "127.0.0.1".into(),
            port: Some(25567),
            note: Some("test".into()),
        };
        let idx = upsert_server(&mut list, None, added.clone());
        assert_eq!(idx, 2);
        assert_eq!(list[2], added);
        // Stale index falls back to append.
        let stale = upsert_server(&mut list, Some(99), ServerEntry { name: "X".into(), address: "x.example".into(), ..Default::default() });
        assert_eq!(stale, 3);

        assert_eq!(
            quickplay_args(&list[0]),
            vec!["--server", "mc.hypixel.net", "--port", "25566"]
        );
        assert_eq!(
            quickplay_args(&list[1]),
            vec!["--server", "astralmc.cc", "--port", "25565"],
            "absent port defaults to 25565"
        );
    }

    // -- ping -----------------------------------------------------------------

    use std::net::{SocketAddr, TcpListener};
    use std::thread::{self, JoinHandle};

    /// Bind an ephemeral port and run `handler` for the first connection.
    fn mock_server<F>(handler: F) -> (SocketAddr, JoinHandle<()>)
    where
        F: FnOnce(TcpStream) + Send + 'static,
    {
        let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
        let addr = listener.local_addr().unwrap();
        let handle = thread::spawn(move || {
            let (stream, _) = listener.accept().unwrap();
            stream.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
            stream.set_write_timeout(Some(Duration::from_secs(5))).unwrap();
            handler(stream);
        });
        (addr, handle)
    }

    /// Read one length-prefixed client packet (payload including the id).
    fn read_client_packet(stream: &mut TcpStream) -> Vec<u8> {
        let len = read_varint(stream).unwrap();
        let mut buf = vec![0u8; len as usize];
        stream.read_exact(&mut buf).unwrap();
        buf
    }

    /// Consume the handshake + status request, asserting the 1.8.9 handshake shape.
    fn expect_handshake(stream: &mut TcpStream) -> u16 {
        let port = stream.local_addr().unwrap().port();
        let handshake = read_client_packet(stream);
        let mut slice = &handshake[..];
        assert_eq!(read_varint(&mut slice).unwrap(), 0, "handshake id");
        assert_eq!(read_varint(&mut slice).unwrap(), PROTOCOL_1_8_9);
        assert_eq!(read_string(&mut slice, 255).unwrap(), "127.0.0.1");
        let mut raw_port = [0u8; 2];
        slice.read_exact(&mut raw_port).unwrap();
        assert_eq!(u16::from_be_bytes(raw_port), port, "handshake port");
        assert_eq!(read_varint(&mut slice).unwrap(), 1, "next state = status");
        assert!(slice.is_empty());

        let request = read_client_packet(stream);
        assert_eq!(request, vec![0], "status request is id 0 with an empty body");
        port
    }

    fn write_status(stream: &mut TcpStream, json: &str) {
        let mut body = Vec::new();
        write_string(&mut body, json);
        write_packet(stream, 0, &body).unwrap();
    }

    /// Read the client ping and echo its nonce back as the pong.
    fn echo_ping(stream: &mut TcpStream) {
        let ping = read_client_packet(stream);
        let mut slice = &ping[..];
        assert_eq!(read_varint(&mut slice).unwrap(), 1, "ping id");
        let mut nonce = [0u8; 8];
        slice.read_exact(&mut nonce).unwrap();
        write_packet(stream, 1, &nonce).unwrap();
    }

    #[test]
    fn ping_reads_status_from_a_local_server() {
        let (addr, handle) = mock_server(|mut stream| {
            expect_handshake(&mut stream);
            write_status(
                &mut stream,
                r#"{"version":{"name":"1.8.9","protocol":47},"players":{"max":500,"online":12},"description":{"text":"§aWelcome ","extra":[{"text":"home"}]},"favicon":"data:image/png;base64,AAAA"}"#,
            );
            echo_ping(&mut stream);
        });
        let status = ping_server("127.0.0.1", addr.port(), Duration::from_secs(2)).unwrap();
        assert_eq!(status.version_name, "1.8.9");
        assert_eq!(status.protocol, 47);
        assert_eq!((status.players_online, status.players_max), (12, 500));
        assert_eq!(status.players_label(), "12/500");
        assert_eq!(status.motd, "Welcome home");
        assert_eq!(status.motd_raw, "§aWelcome home");
        assert_eq!(status.favicon.as_deref(), Some("data:image/png;base64,AAAA"));
        assert!(status.latency_label().ends_with(" ms"));
        handle.join().unwrap();
    }

    #[test]
    fn ping_times_out_when_the_server_never_answers() {
        let (addr, handle) = mock_server(|mut stream| {
            let _ = read_client_packet(&mut stream);
            let _ = read_client_packet(&mut stream);
            thread::sleep(Duration::from_millis(400));
        });
        let started = Instant::now();
        let err = ping_server("127.0.0.1", addr.port(), Duration::from_millis(120)).unwrap_err();
        assert!(err.contains("timed out"), "{err}");
        assert!(started.elapsed() < Duration::from_secs(2));
        handle.join().unwrap();
    }

    #[test]
    fn ping_rejects_malformed_responses() {
        // Well-framed packet whose JSON is garbage.
        let (addr, handle) = mock_server(|mut stream| {
            expect_handshake(&mut stream);
            write_status(&mut stream, "not json");
        });
        let err = ping_server("127.0.0.1", addr.port(), Duration::from_secs(2)).unwrap_err();
        assert!(err.contains("invalid status JSON"), "{err}");
        handle.join().unwrap();

        // Declared length is far beyond the cap: rejected before allocating.
        let (addr, handle) = mock_server(|mut stream| {
            expect_handshake(&mut stream);
            let mut frame = Vec::new();
            write_varint(&mut frame, (MAX_STATUS_FRAME + 1) as i32);
            stream.write_all(&frame).unwrap();
        });
        let err = ping_server("127.0.0.1", addr.port(), Duration::from_secs(2)).unwrap_err();
        assert!(err.contains("too large"), "{err}");
        handle.join().unwrap();

        // Truncated frame: the server closes mid-packet.
        let (addr, handle) = mock_server(|mut stream| {
            expect_handshake(&mut stream);
            let mut frame = Vec::new();
            write_varint(&mut frame, 32);
            frame.extend_from_slice(&[0]);
            stream.write_all(&frame).unwrap();
        });
        let err = ping_server("127.0.0.1", addr.port(), Duration::from_secs(2)).unwrap_err();
        assert!(err.contains("connection closed") || err.contains("read status frame"), "{err}");
        handle.join().unwrap();
    }

    #[test]
    fn ping_rejects_a_wrong_pong() {
        let (addr, handle) = mock_server(|mut stream| {
            expect_handshake(&mut stream);
            write_status(&mut stream, r#"{"version":{"name":"1.8.9"},"description":"hi"}"#);
            let _ping = read_client_packet(&mut stream);
            write_packet(&mut stream, 1, &0i64.to_be_bytes()).unwrap();
        });
        let err = ping_server("127.0.0.1", addr.port(), Duration::from_secs(2)).unwrap_err();
        assert!(err.contains("pong payload mismatch"), "{err}");
        handle.join().unwrap();
    }

    #[test]
    fn cache_marks_pinging_caches_results_and_refreshes() {
        let entry = ServerEntry {
            name: "Local".into(),
            address: "127.0.0.1".into(),
            port: Some(25565),
            note: None,
        };
        let mut cache = PingCache::default();
        assert_eq!(cache.state(&entry), PingState::Idle);
        assert_eq!(cache.state(&entry).label(), "not pinged");

        let mut calls = 0;
        let first = cache.refresh_with(&entry, Duration::from_millis(1), |host, port, _| {
            calls += 1;
            assert_eq!((host, port), ("127.0.0.1", 25565));
            Ok(ServerStatus { motd: "first".into(), ..Default::default() })
        });
        assert_eq!(calls, 1);
        assert!(matches!(&first, PingState::Online(s) if s.motd == "first"));
        // Reading the cache does not ping again.
        assert!(matches!(cache.state(&entry), PingState::Online(s) if s.motd == "first"));
        assert_eq!(calls, 1);

        // Refresh replaces the cached value.
        let second = cache.refresh_with(&entry, Duration::from_millis(1), |_, _, _| {
            calls += 1;
            Ok(ServerStatus { motd: "second".into(), ..Default::default() })
        });
        assert_eq!(calls, 2);
        assert!(matches!(&second, PingState::Online(s) if s.motd == "second"));

        // Failures are cached and a later refresh recovers.
        let failed = cache.refresh_with(&entry, Duration::from_millis(1), |_, _, _| {
            Err("connection refused".into())
        });
        assert_eq!(failed, PingState::Offline("connection refused".into()));
        assert!(cache.state(&entry).label().contains("offline"));
        assert!(matches!(
            cache.refresh_with(&entry, Duration::from_millis(1), |_, _, _| Ok(ServerStatus::default())),
            PingState::Online(_)
        ));

        // One ping in flight per entry; invalidate drops the cache.
        assert!(cache.mark_pinging(&entry));
        assert!(!cache.mark_pinging(&entry));
        assert_eq!(cache.state(&entry), PingState::Pinging);
        assert!(cache.state(&entry).is_pinging());
        cache.invalidate(&entry);
        assert_eq!(cache.state(&entry), PingState::Idle);
        cache.clear();
    }

    #[test]
    fn motd_flattening_strips_codes_and_survives_junk() {
        let status = parse_status_json(
            r#"{"description":["§cA",{"text":"B","extra":["C",{"text":"D"}]}]}"#,
        )
        .unwrap();
        assert_eq!(status.motd, "ABCD");
        assert_eq!(status.motd_raw, "§cABCD");

        let status = parse_status_json(r#"{"description":"line one\nline two"}"#).unwrap();
        assert_eq!(status.motd_first_line(), "line one");
        assert_eq!(status.motd.lines().count(), 2);

        let status = parse_status_json("{}").unwrap();
        assert_eq!(status.version_name, "unknown");
        assert_eq!(status.protocol, -1);
        assert_eq!((status.players_online, status.players_max), (0, 0));
        assert_eq!(status.motd, "");

        let status = parse_status_json(
            r#"{"version":{"name":7,"protocol":"x"},"players":{"online":-4,"max":true},"description":9,"favicon":3}"#,
        )
        .unwrap();
        assert_eq!(status.version_name, "unknown");
        assert_eq!(status.protocol, -1);
        assert_eq!(status.players_online, 0, "negative player counts clamp to 0");
        assert_eq!(status.favicon, None);

        assert_eq!(strip_color_codes("§x§y"), "");
        assert_eq!(strip_color_codes("plain §"), "plain ");
        assert!(parse_status_json("nope").unwrap_err().contains("invalid status JSON"));
    }
}
