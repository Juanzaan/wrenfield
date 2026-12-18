//! Lunar server mappings (`servers.json`) parser.
//!
//! Lunar publishes `github.com/LunarClient/ServerMappings` (MIT) and serves the joined
//! result from `https://servermappings.lunarclientcdn.com/servers.json`. At the time of
//! writing the live file is ~5.1 MB / 1,499 entries and is a JSON **array** of objects
//! shaped like:
//!
//! ```json
//! {
//!   "id": "2b2t", "name": "2b2t",
//!   "addresses": ["2b2t.org"], "primaryAddress": "2b2t.org",
//!   "primaryColor": "#ceb19e", "secondaryColor": "#000000",
//!   "minecraftVersions": ["1.12.2", "1.16.5"], "primaryMinecraftVersion": "1.12.2",
//!   "regions": ["NA"], "primaryRegion": "NA",
//!   "gameTypes": ["Survival", "Anarchy"], "primaryGameType": "Anarchy",
//!   "images": { "logo": "https://…", "background": "https://…" },
//!   "description": "…", "localizedDescriptions": { "pt-BR": "…" },
//!   "inactive": false, "enriched": false
//! }
//! ```
//!
//! There is no `address`/`port`/`category` in the live file: the host is
//! `primaryAddress` (falling back to the first of `addresses`), a port rides on the host
//! when present, the category list is `gameTypes` and versions are
//! `minecraftVersions`. [`ServerEntry`] folds those into one stable shape and keeps
//! every unmodeled key in [`ServerEntry::extra`] (first 16 keys in sorted order, so the
//! result is deterministic).
//!
//! Tolerance rules: the root may also be an object with a `servers` array; unknown
//! keys are ignored (kept in `extra`); every field is optional except `name` and an
//! address; entries missing either are skipped rather than failing the whole file;
//! malformed JSON is still an error. Strings are clipped to [`MAX_TEXT_CHARS`],
//! versions/categories to their caps, and a file with more than [`MAX_SERVERS`]
//! entries is rejected with [`ServerMappingsError::Limit`] rather than truncated.
//!
//! Lookups are by host: [`ServerMappings::find_by_address`] lowercases, strips `www.`
//! and a trailing dot, accepts `host` or `host:port` (the port is parsed off and
//! ignored), and returns the **first** entry in file order when hosts are duplicated.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::fs;
use std::io;
use std::path::Path;

use serde::Deserialize;
use serde_json::Value;

/// Port used when neither the address nor an explicit `port` names one.
pub const DEFAULT_PORT: u16 = 25565;
/// Hard ceiling on entries in one file; more is an error, not a truncation.
pub const MAX_SERVERS: usize = 4096;
/// Per-entry ceiling on Minecraft versions (extra versions are dropped).
pub const MAX_VERSIONS: usize = 64;
/// Per-entry ceiling on categories (extra categories are dropped).
pub const MAX_CATEGORIES: usize = 32;
/// Ceiling in characters for every modeled text field.
pub const MAX_TEXT_CHARS: usize = 512;
const MAX_EXTRA_KEYS: usize = 16;

#[derive(Debug)]
pub enum ServerMappingsError {
    Json(serde_json::Error),
    Limit { what: &'static str, found: usize, max: usize },
    Io(io::Error),
}

impl fmt::Display for ServerMappingsError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ServerMappingsError::Json(e) => write!(f, "server mappings json error: {e}"),
            ServerMappingsError::Limit { what, found, max } => {
                write!(f, "server mappings limit: {what} has {found} entries, max is {max}")
            }
            ServerMappingsError::Io(e) => write!(f, "server mappings io error: {e}"),
        }
    }
}

impl std::error::Error for ServerMappingsError {}

impl From<serde_json::Error> for ServerMappingsError {
    fn from(e: serde_json::Error) -> Self {
        ServerMappingsError::Json(e)
    }
}

impl From<io::Error> for ServerMappingsError {
    fn from(e: io::Error) -> Self {
        ServerMappingsError::Io(e)
    }
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct ServerMappings {
    pub servers: Vec<ServerEntry>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ServerEntry {
    pub id: String,
    pub name: String,
    /// Connect host, lowercased, without `www.`, a trailing dot or a port.
    pub address: String,
    pub port: u16,
    pub region: Option<String>,
    /// `primaryColor` as `0xRRGGBB` (or `0xAARRGGBB` when the source had eight hex digits).
    pub primary_color: Option<u32>,
    pub logo: Option<String>,
    pub background: Option<String>,
    pub categories: Vec<String>,
    pub versions: Vec<String>,
    /// Keys this parser did not model, capped at 16 (sorted).
    pub extra: BTreeMap<String, Value>,
}

impl Default for ServerEntry {
    fn default() -> Self {
        Self {
            id: String::new(),
            name: String::new(),
            address: String::new(),
            port: DEFAULT_PORT,
            region: None,
            primary_color: None,
            logo: None,
            background: None,
            categories: Vec::new(),
            versions: Vec::new(),
            extra: BTreeMap::new(),
        }
    }
}

impl ServerMappings {
    /// Parses the CDN payload. Accepts a bare array or an object with a `servers` array,
    /// a leading UTF-8 BOM, and unknown keys everywhere. Entries without a `name` or an
    /// address are skipped; malformed JSON and oversized files are errors.
    pub fn from_json(text: &str) -> Result<Self, ServerMappingsError> {
        let text = text.strip_prefix('\u{feff}').unwrap_or(text);
        let root: Value = serde_json::from_str(text)?;
        let entries = match root {
            Value::Array(entries) => entries,
            Value::Object(mut map) => match map.remove("servers") {
                Some(Value::Array(entries)) => entries,
                _ => {
                    return Err(ServerMappingsError::Json(serde_json::Error::io(
                        io::Error::new(
                            io::ErrorKind::InvalidData,
                            "server mappings root must be an array or an object with a \"servers\" array",
                        ),
                    )))
                }
            },
            _ => {
                return Err(ServerMappingsError::Json(serde_json::Error::io(
                    io::Error::new(
                        io::ErrorKind::InvalidData,
                        "server mappings root must be an array or an object with a \"servers\" array",
                    ),
                )))
            }
        };

        if entries.len() > MAX_SERVERS {
            return Err(ServerMappingsError::Limit {
                what: "servers",
                found: entries.len(),
                max: MAX_SERVERS,
            });
        }

        let mut servers = Vec::with_capacity(entries.len());
        for value in entries {
            if !value.is_object() {
                continue;
            }
            let raw: RawEntry = serde_json::from_value(value)?;
            if let Some(entry) = raw.normalize() {
                servers.push(entry);
            }
        }
        Ok(Self { servers })
    }

    pub fn load(path: &Path) -> Result<Self, ServerMappingsError> {
        let text = fs::read_to_string(path)?;
        Self::from_json(&text)
    }

    pub fn len(&self) -> usize {
        self.servers.len()
    }

    pub fn is_empty(&self) -> bool {
        self.servers.is_empty()
    }

    /// Host lookup: case-insensitive, `www.` and trailing dot stripped, `host:port`
    /// accepted with the port ignored. Duplicate hosts return the first entry in file
    /// order.
    pub fn find_by_address(&self, address: &str) -> Option<&ServerEntry> {
        let (host, _port) = split_address(address);
        if host.is_empty() {
            return None;
        }
        self.servers.iter().find(|entry| entry.address == host)
    }

    /// Entries carrying `category`, compared case-insensitively (`gameTypes` feed the
    /// category list).
    pub fn by_category<'a>(&'a self, category: &str) -> impl Iterator<Item = &'a ServerEntry> {
        let wanted = category.trim().to_string();
        self.servers.iter().filter(move |entry| {
            entry
                .categories
                .iter()
                .any(|c| c.eq_ignore_ascii_case(&wanted))
        })
    }
}

#[derive(Debug, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct RawEntry {
    id: String,
    #[serde(deserialize_with = "de_opt_string")]
    name: Option<String>,
    #[serde(deserialize_with = "de_opt_string")]
    address: Option<String>,
    #[serde(deserialize_with = "de_opt_string")]
    ip: Option<String>,
    port: Option<Value>,
    primary_color: Option<Value>,
    #[serde(deserialize_with = "de_opt_string")]
    region: Option<String>,
    #[serde(deserialize_with = "de_opt_string")]
    primary_region: Option<String>,
    #[serde(deserialize_with = "de_string_list")]
    regions: Vec<String>,
    #[serde(deserialize_with = "de_opt_string")]
    logo: Option<String>,
    #[serde(deserialize_with = "de_opt_string")]
    background: Option<String>,
    images: Option<Value>,
    #[serde(deserialize_with = "de_opt_string")]
    category: Option<String>,
    #[serde(deserialize_with = "de_string_list")]
    categories: Vec<String>,
    #[serde(deserialize_with = "de_string_list")]
    game_types: Vec<String>,
    #[serde(deserialize_with = "de_string_list")]
    versions: Vec<String>,
    #[serde(deserialize_with = "de_string_list")]
    minecraft_versions: Vec<String>,
    #[serde(flatten)]
    extra: BTreeMap<String, Value>,
}

impl RawEntry {
    fn normalize(self) -> Option<ServerEntry> {
        let name = clip_text(self.name?.trim());
        if name.is_empty() {
            return None;
        }

        let raw_address = self
            .address
            .or(self.ip)
            .or_else(|| extra_text(&self.extra, "primaryAddress"))
            .or_else(|| extra_first_text(&self.extra, "addresses"))?;
        let (address, embedded_port) = split_address(&raw_address);
        if address.is_empty() {
            return None;
        }

        // An explicit port inside the address string is the most specific value.
        let port = embedded_port
            .or_else(|| self.port.as_ref().and_then(parse_port))
            .unwrap_or(DEFAULT_PORT);

        let region = self
            .region
            .or(self.primary_region)
            .or_else(|| self.regions.first().cloned())
            .map(|text| clip_text(text.trim()))
            .filter(|text| !text.is_empty());

        let primary_color = self.primary_color.as_ref().and_then(parse_color);

        let logo = self
            .logo
            .or_else(|| images_text(&self.images, "logo"))
            .map(|text| clip_text(text.trim()))
            .filter(|text| !text.is_empty());
        let background = self
            .background
            .or_else(|| images_text(&self.images, "background"))
            .map(|text| clip_text(text.trim()))
            .filter(|text| !text.is_empty());

        let categories = normalize_list(
            self.categories
                .into_iter()
                .chain(self.category)
                .chain(self.game_types),
            MAX_CATEGORIES,
        );
        let versions = normalize_list(
            self.versions.into_iter().chain(self.minecraft_versions),
            MAX_VERSIONS,
        );

        let id = {
            let id = clip_text(self.id.trim());
            if id.is_empty() {
                address.clone()
            } else {
                id
            }
        };
        let extra = self.extra.into_iter().take(MAX_EXTRA_KEYS).collect();

        Some(ServerEntry {
            id,
            name,
            address,
            port,
            region,
            primary_color,
            logo,
            background,
            categories,
            versions,
            extra,
        })
    }
}

fn de_opt_string<'de, D>(deserializer: D) -> Result<Option<String>, D::Error>
where
    D: serde::Deserializer<'de>,
{
    let value = Option::<Value>::deserialize(deserializer)?;
    Ok(match value {
        Some(Value::String(text)) => Some(text),
        Some(Value::Number(number)) => Some(number.to_string()),
        Some(Value::Bool(flag)) => Some(flag.to_string()),
        _ => None,
    })
}

fn de_string_list<'de, D>(deserializer: D) -> Result<Vec<String>, D::Error>
where
    D: serde::Deserializer<'de>,
{
    let value = Option::<Value>::deserialize(deserializer)?;
    let mut out = Vec::new();
    match value {
        Some(Value::Array(items)) => {
            for item in items {
                if let Value::String(text) = item {
                    out.push(text);
                }
            }
        }
        Some(Value::String(text)) => out.push(text),
        _ => {}
    }
    Ok(out)
}

/// Splits `host`, `host:port`, `[v6]:port` or a URL into a normalized host and port.
fn split_address(input: &str) -> (String, Option<u16>) {
    let mut text = input.trim().to_ascii_lowercase();
    if let Some(index) = text.find("://") {
        text = text[index + 3..].to_string();
    }
    if let Some(index) = text.find(|c| c == '/' || c == '?' || c == '#') {
        text.truncate(index);
    }
    if text.starts_with('[') {
        if let Some(end) = text.find(']') {
            let host = normalize_host(&text[1..end]);
            let port = text[end + 1..]
                .strip_prefix(':')
                .and_then(|part| part.parse::<u16>().ok())
                .filter(|port| *port > 0);
            return (host, port);
        }
    }
    if text.matches(':').count() == 1 {
        let (host, port) = text.rsplit_once(':').expect("one colon guarantees a split");
        let port = port.parse::<u16>().ok().filter(|port| *port > 0);
        return (normalize_host(host), port);
    }
    (normalize_host(&text), None)
}

fn normalize_host(host: &str) -> String {
    let host = host.trim().trim_end_matches('.');
    let host = host.strip_prefix("www.").unwrap_or(host);
    host.to_ascii_lowercase()
}

fn parse_port(value: &Value) -> Option<u16> {
    match value {
        Value::Number(number) => number
            .as_u64()
            .and_then(|port| u16::try_from(port).ok())
            .filter(|port| *port > 0),
        Value::String(text) => text
            .trim()
            .parse::<u16>()
            .ok()
            .filter(|port| *port > 0),
        _ => None,
    }
}

fn parse_color(value: &Value) -> Option<u32> {
    match value {
        Value::Number(number) => number.as_u64().and_then(|color| u32::try_from(color).ok()),
        Value::String(text) => {
            let hex = text.trim().trim_start_matches('#');
            let hex = hex.strip_prefix("0x").unwrap_or(hex);
            match hex.len() {
                3 => {
                    let mut out = 0u32;
                    for c in hex.chars() {
                        let digit = c.to_digit(16)?;
                        out = (out << 8) | (digit * 0x11);
                    }
                    Some(out)
                }
                6 | 8 => u32::from_str_radix(hex, 16).ok(),
                _ => None,
            }
        }
        _ => None,
    }
}

fn images_text(images: &Option<Value>, key: &str) -> Option<String> {
    images.as_ref()?.as_object()?.get(key)?.as_str().map(str::to_owned)
}

fn extra_text(extra: &BTreeMap<String, Value>, key: &str) -> Option<String> {
    extra.get(key)?.as_str().map(str::to_owned)
}

fn extra_first_text(extra: &BTreeMap<String, Value>, key: &str) -> Option<String> {
    match extra.get(key)? {
        Value::String(text) => Some(text.clone()),
        Value::Array(items) => items.iter().find_map(Value::as_str).map(str::to_owned),
        _ => None,
    }
}

fn normalize_list(items: impl IntoIterator<Item = String>, max: usize) -> Vec<String> {
    let mut out = Vec::new();
    let mut seen = BTreeSet::new();
    for item in items {
        let text = clip_text(item.trim());
        if text.is_empty() {
            continue;
        }
        if !seen.insert(text.to_ascii_lowercase()) {
            continue;
        }
        out.push(text);
        if out.len() >= max {
            break;
        }
    }
    out
}

fn clip_text(text: &str) -> String {
    if text.chars().count() <= MAX_TEXT_CHARS {
        text.to_string()
    } else {
        text.chars().take(MAX_TEXT_CHARS).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FIXTURE: &str = r##"[
      {
        "id": "example",
        "name": "Example Network",
        "addresses": ["example.net", "mc.example.net"],
        "primaryAddress": "Play.Example.NET",
        "primaryColor": "#12AB34",
        "secondaryColor": "#000000",
        "minecraftVersions": ["1.8.9", "1.20.6"],
        "regions": ["EU", "NA"],
        "gameTypes": ["PvP", "Survival"],
        "images": {
          "logo": "https://cdn.example/logo.png",
          "background": "https://cdn.example/bg.png",
          "logo-32": "https://cdn.example/logo-32.png"
        },
        "description": "An example.",
        "futureField": {"nested": true}
      },
      {
        "id": "second",
        "name": "Second",
        "ip": "second.example.org",
        "port": "25566",
        "category": "Skyblock",
        "versions": ["1.21"],
        "regions": ["AS"]
      }
    ]"##;

    #[test]
    fn parses_fixture_and_maps_real_fields() {
        let mappings = ServerMappings::from_json(FIXTURE).unwrap();
        assert_eq!(mappings.len(), 2);
        assert!(!mappings.is_empty());

        let first = &mappings.servers[0];
        assert_eq!(first.id, "example");
        assert_eq!(first.name, "Example Network");
        // primaryAddress wins and is normalized.
        assert_eq!(first.address, "play.example.net");
        assert_eq!(first.port, DEFAULT_PORT);
        assert_eq!(first.region.as_deref(), Some("EU"));
        assert_eq!(first.primary_color, Some(0x12AB34));
        assert_eq!(first.logo.as_deref(), Some("https://cdn.example/logo.png"));
        assert_eq!(first.background.as_deref(), Some("https://cdn.example/bg.png"));
        assert_eq!(first.categories, ["PvP", "Survival"]);
        assert_eq!(first.versions, ["1.8.9", "1.20.6"]);
        assert!(first.extra.contains_key("description"));
        assert!(first.extra.contains_key("futureField"));
        assert!(first.extra.contains_key("addresses"));
        assert!(first.extra.contains_key("primaryAddress"));

        let second = &mappings.servers[1];
        assert_eq!(second.address, "second.example.org");
        assert_eq!(second.port, 25566);
        assert_eq!(second.categories, ["Skyblock"]);
        assert_eq!(second.region.as_deref(), Some("AS"));
    }

    #[test]
    fn accepts_wrapped_object_root_and_bom() {
        let json = "\u{feff}{\"servers\":[{\"name\":\"A\",\"address\":\"a.example.net\"}],\"other\":1}";
        let mappings = ServerMappings::from_json(json).unwrap();
        assert_eq!(mappings.len(), 1);
        assert_eq!(mappings.servers[0].id, "a.example.net");
    }

    #[test]
    fn lookup_normalizes_case_port_and_www() {
        let mappings = ServerMappings::from_json(
            r#"[{"id":"a","name":"A","address":"MC.Example.NET"}]"#,
        )
        .unwrap();
        assert_eq!(mappings.servers[0].address, "mc.example.net");
        for query in [
            "MC.Example.NET",
            "mc.example.net",
            "mc.example.net:25566",
            "www.mc.example.net",
            " www.mc.example.net. ",
        ] {
            assert_eq!(
                mappings.find_by_address(query).map(|entry| entry.id.as_str()),
                Some("a"),
                "query {query:?} should resolve"
            );
        }
        assert!(mappings.find_by_address("other.example.net").is_none());
        assert!(mappings.find_by_address("").is_none());
    }

    #[test]
    fn duplicate_addresses_first_wins() {
        let mappings = ServerMappings::from_json(
            r#"[
                {"id":"first","name":"First","address":"dup.example.net"},
                {"id":"second","name":"Second","address":"dup.example.net"}
            ]"#,
        )
        .unwrap();
        // Both entries are kept; lookup returns the first in file order.
        assert_eq!(mappings.len(), 2);
        assert_eq!(mappings.find_by_address("dup.example.net").unwrap().id, "first");
    }

    #[test]
    fn port_defaults_and_overrides() {
        let mappings = ServerMappings::from_json(
            r#"[
                {"name":"a","address":"a.example.net"},
                {"name":"b","address":"b.example.net","port":25566},
                {"name":"c","address":"c.example.net","port":"25567"},
                {"name":"d","address":"d.example.net:25568","port":25569},
                {"name":"e","address":"e.example.net","port":0},
                {"name":"f","address":"f.example.net","port":"nope"}
            ]"#,
        )
        .unwrap();
        let ports: Vec<u16> = mappings.servers.iter().map(|entry| entry.port).collect();
        assert_eq!(ports, [25565, 25566, 25567, 25568, 25565, 25565]);
        assert_eq!(mappings.servers[3].address, "d.example.net");
    }

    #[test]
    fn colors_accept_hex_and_numbers() {
        let mappings = ServerMappings::from_json(
            r##"[
                {"name":"a","address":"a.example.net","primaryColor":"#12AB34"},
                {"name":"b","address":"b.example.net","primaryColor":"#abc"},
                {"name":"c","address":"c.example.net","primaryColor":"#FF12AB34"},
                {"name":"d","address":"d.example.net","primaryColor":1193046},
                {"name":"e","address":"e.example.net","primaryColor":"not a color"}
            ]"##,
        )
        .unwrap();
        let colors: Vec<Option<u32>> = mappings
            .servers
            .iter()
            .map(|entry| entry.primary_color)
            .collect();
        assert_eq!(
            colors,
            [Some(0x12AB34), Some(0xAABBCC), Some(0xFF12AB34), Some(0x123456), None]
        );
    }

    #[test]
    fn unknown_fields_are_ignored_and_extra_is_bounded() {
        let mut entry =
            String::from(r#"{"name":"x","address":"x.example.net","nested":{"a":[1,2]}"#);
        for i in 0..24 {
            entry.push_str(&format!(r#","u{i}":{i}"#));
        }
        entry.push('}');
        let mappings = ServerMappings::from_json(&format!("[{entry}]")).unwrap();
        let extra = &mappings.servers[0].extra;
        assert_eq!(extra.len(), MAX_EXTRA_KEYS);
        assert!(extra.contains_key("nested"));
        assert!(extra.contains_key("u0"));
    }

    #[test]
    fn entries_without_name_or_address_are_skipped() {
        let mappings = ServerMappings::from_json(
            r#"[
                {"id":"a","name":"A"},
                {"id":"b","address":"b.example.net"},
                {"id":"c","name":"C","address":"c.example.net"},
                42
            ]"#,
        )
        .unwrap();
        assert_eq!(mappings.len(), 1);
        assert_eq!(mappings.servers[0].id, "c");
    }

    #[test]
    fn caps_bound_lists_text_and_server_count() {
        let entry = r#"{"name":"s","address":"s.example.net"}"#;
        let json = format!(
            "[{}]",
            std::iter::repeat(entry)
                .take(MAX_SERVERS + 1)
                .collect::<Vec<_>>()
                .join(",")
        );
        assert!(matches!(
            ServerMappings::from_json(&json),
            Err(ServerMappingsError::Limit {
                what: "servers",
                ..
            })
        ));

        let versions = (0..MAX_VERSIONS + 10)
            .map(|i| format!("\"1.20.{i}\""))
            .collect::<Vec<_>>()
            .join(",");
        let json =
            format!(r#"[{{"name":"v","address":"v.example.net","minecraftVersions":[{versions}]}}]"#);
        let mappings = ServerMappings::from_json(&json).unwrap();
        assert_eq!(mappings.servers[0].versions.len(), MAX_VERSIONS);

        let categories = (0..MAX_CATEGORIES + 10)
            .map(|i| format!("\"cat{i}\""))
            .collect::<Vec<_>>()
            .join(",");
        let json = format!(r#"[{{"name":"c","address":"c.example.net","gameTypes":[{categories}]}}]"#);
        let mappings = ServerMappings::from_json(&json).unwrap();
        assert_eq!(mappings.servers[0].categories.len(), MAX_CATEGORIES);

        let long = "x".repeat(MAX_TEXT_CHARS * 3);
        let json = format!(r#"[{{"name":"{long}","address":"l.example.net"}}]"#);
        let mappings = ServerMappings::from_json(&json).unwrap();
        assert_eq!(mappings.servers[0].name.chars().count(), MAX_TEXT_CHARS);
    }

    #[test]
    fn by_category_is_case_insensitive() {
        let mappings = ServerMappings::from_json(FIXTURE).unwrap();
        assert_eq!(mappings.by_category("pvp").count(), 1);
        assert_eq!(mappings.by_category("  SURVIVAL ").count(), 1);
        assert_eq!(mappings.by_category("skyblock").count(), 1);
        assert_eq!(mappings.by_category("missing").count(), 0);
        assert_eq!(mappings.by_category("").count(), 0);
    }

    #[test]
    fn malformed_json_and_bad_roots_are_json_errors() {
        for bad in ["{ nope", "", "42", r#"{"data":[]}"#, r#"[1,2,3"#] {
            assert!(
                matches!(ServerMappings::from_json(bad), Err(ServerMappingsError::Json(_))),
                "{bad:?} should be a json error"
            );
        }
        assert!(matches!(
            ServerMappings::load(Path::new("Z:\\definitely\\missing\\servers.json")),
            Err(ServerMappingsError::Io(_))
        ));
    }

    /// Runs only when the sample fixture is checked in; never touches the network.
    #[test]
    fn parses_live_sample_fixture_when_present() {
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/data/servers-sample.json");
        if !path.exists() {
            eprintln!("skipping: {} not present", path.display());
            return;
        }
        let mappings = ServerMappings::load(&path).unwrap();
        assert!(mappings.len() >= 3, "sample fixture should hold a few servers");
        assert!(!mappings.is_empty());
        for entry in &mappings.servers {
            assert!(!entry.address.is_empty());
            assert!(!entry.name.is_empty());
            assert_eq!(
                mappings.find_by_address(&entry.address).map(|found| &found.id),
                Some(&entry.id),
                "every stored address resolves to its own entry"
            );
        }
        assert!(mappings.by_category("Survival").count() > 0);
    }
}
