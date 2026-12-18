//! Saved servers for the Servers tab: `%APPDATA%\ojbs\servers.json`.
//!
//! The file is our own (never Lunar's) and holds a JSON array of
//! `{ "name": String, "address": String, "port"?: u16, "note"?: String }`. A missing file is
//! seeded with a couple of sensible defaults; a corrupt file is reported without being
//! overwritten until the user saves from the UI.

use std::fs;
use std::path::{Path, PathBuf};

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
}
