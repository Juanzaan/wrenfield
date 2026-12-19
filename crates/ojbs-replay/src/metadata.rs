//! Metadata for both containers.
//!
//! Both schemas are read tolerantly: every field is optional or defaulted, and
//! anything this crate does not model is kept in `extra` so a round trip does
//! not silently drop a newer recorder's fields.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::codec::Compression;

/// `fileFormat` written by upstream ReplayMod.
pub const MCPR_FILE_FORMAT: &str = "MCPR";
/// `fileFormatVersion` this crate writes and reads natively.
pub const MCPR_FILE_FORMAT_VERSION: i32 = 14;
/// Protocol number for 1.8.9.
pub const PROTOCOL_1_8_9: i32 = 47;
/// `minecraftVersion` a 1.8.9 recording carries.
pub const MC_VERSION_1_8_9: &str = "1.8.9";

/// `metaData.json` - upstream ReplayMod, file format version 14.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct McprMetadata {
    #[serde(default)]
    pub singleplayer: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub server_name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub custom_server_name: Option<String>,
    /// Length in milliseconds.
    #[serde(default)]
    pub duration: i64,
    /// Recording start, milliseconds since the epoch.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub date: Option<i64>,
    #[serde(default)]
    pub mcversion: String,
    #[serde(default = "default_file_format")]
    pub file_format: String,
    #[serde(default = "default_file_format_version")]
    pub file_format_version: i32,
    #[serde(default)]
    pub protocol: i32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub generator: Option<String>,
    /// The recorder's own entity id.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub self_id: Option<i64>,
    #[serde(default)]
    pub players: Vec<String>,
    #[serde(flatten)]
    pub extra: BTreeMap<String, Value>,
}

fn default_file_format() -> String {
    MCPR_FILE_FORMAT.to_owned()
}

fn default_file_format_version() -> i32 {
    MCPR_FILE_FORMAT_VERSION
}

impl Default for McprMetadata {
    fn default() -> Self {
        Self {
            singleplayer: false,
            server_name: None,
            custom_server_name: None,
            duration: 0,
            date: None,
            mcversion: MC_VERSION_1_8_9.to_owned(),
            file_format: MCPR_FILE_FORMAT.to_owned(),
            file_format_version: MCPR_FILE_FORMAT_VERSION,
            protocol: PROTOCOL_1_8_9,
            generator: None,
            self_id: None,
            players: Vec::new(),
            extra: BTreeMap::new(),
        }
    }
}

impl McprMetadata {
    /// The best human-facing server label the file offers.
    pub fn server_label(&self) -> Option<&str> {
        self.custom_server_name
            .as_deref()
            .or(self.server_name.as_deref())
    }

    /// Whether the declared format version is one this crate writes natively.
    pub fn is_native_version(&self) -> bool {
        self.file_format_version == MCPR_FILE_FORMAT_VERSION
    }
}

/// One keyframe's metadata. The map key in `metadata.json` is the stream id.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SnapshotData {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub duration: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub timestamp: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    #[serde(flatten)]
    pub extra: BTreeMap<String, Value>,
}

/// `metadata.json` - Lunar Rewind (`Rewind2`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RewindMetadata {
    /// UUID string, random per recording.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub id: Option<String>,
    #[serde(default)]
    pub recorder_version: i32,
    #[serde(default)]
    pub rewind_protocol_version: i32,
    #[serde(default = "default_mc_version")]
    pub minecraft_version: String,
    #[serde(default = "default_protocol")]
    pub minecraft_protocol_version: i32,
    /// Length in milliseconds, `-1` when unknown.
    #[serde(default = "default_minus_one")]
    pub duration: i64,
    /// Recording start, milliseconds since the epoch, `-1` when unknown.
    #[serde(default = "default_minus_one")]
    pub timestamp: i64,
    /// Cut markers, milliseconds.
    #[serde(default)]
    pub markers: Vec<i64>,
    /// Snapshot id -> metadata. Keys are decimal milliseconds in the tree map.
    #[serde(default)]
    pub snapshots: BTreeMap<String, SnapshotData>,
    #[serde(default = "default_player_name")]
    pub player_name: String,
    #[serde(
        default,
        rename = "playerUUID",
        alias = "playerUuid",
        skip_serializing_if = "Option::is_none"
    )]
    pub player_uuid: Option<String>,
    #[serde(default)]
    pub locations: BTreeMap<String, String>,
    #[serde(default)]
    pub shadow: bool,
    #[serde(default)]
    pub external_mods: BTreeMap<String, String>,
    #[serde(default = "default_compression")]
    pub main_compression: Compression,
    #[serde(default = "default_compression")]
    pub snapshots_compression: Compression,
    #[serde(flatten)]
    pub extra: BTreeMap<String, Value>,
}

fn default_mc_version() -> String {
    "Unknown".to_owned()
}

fn default_player_name() -> String {
    "Unknown".to_owned()
}

const fn default_protocol() -> i32 {
    -1
}

const fn default_minus_one() -> i64 {
    -1
}

fn default_compression() -> Compression {
    Compression::Zlib
}

impl Default for RewindMetadata {
    fn default() -> Self {
        Self {
            id: None,
            recorder_version: 0,
            rewind_protocol_version: 0,
            minecraft_version: default_mc_version(),
            minecraft_protocol_version: default_protocol(),
            duration: -1,
            timestamp: -1,
            markers: Vec::new(),
            snapshots: BTreeMap::new(),
            player_name: default_player_name(),
            player_uuid: None,
            locations: BTreeMap::new(),
            shadow: false,
            external_mods: BTreeMap::new(),
            main_compression: Compression::Zlib,
            snapshots_compression: Compression::Zlib,
            extra: BTreeMap::new(),
        }
    }
}

impl RewindMetadata {
    /// A metadata block for a 1.8.9 recording.
    pub fn new_1_8_9(duration: i64, timestamp: i64) -> Self {
        Self {
            minecraft_version: MC_VERSION_1_8_9.to_owned(),
            minecraft_protocol_version: PROTOCOL_1_8_9,
            duration,
            timestamp,
            ..Self::default()
        }
    }

    /// Snapshot ids in key order (the tree map is ordered by its string key).
    pub fn snapshot_ids(&self) -> Vec<&str> {
        self.snapshots.keys().map(String::as_str).collect()
    }
}

/// One entry from `markers.json`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Marker {
    #[serde(default)]
    pub time: i64,
    #[serde(default)]
    pub name: String,
    #[serde(flatten)]
    pub extra: BTreeMap<String, Value>,
}

/// Which container was found.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReplayFormat {
    /// Lunar Rewind: `metadata.json` + `packets.dat` (+ `snapshots/`).
    LunarRewind,
    /// Upstream ReplayMod: `metaData.json` + `recording.tmcpr`.
    UpstreamMcpr,
}

impl ReplayFormat {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::LunarRewind => "lunar-rewind",
            Self::UpstreamMcpr => "upstream-mcpr",
        }
    }

    /// Format chosen by an output path's extension.
    pub fn from_extension(ext: &str) -> Option<Self> {
        match ext.to_ascii_lowercase().as_str() {
            "rewind" => Some(Self::LunarRewind),
            "mcpr" => Some(Self::UpstreamMcpr),
            _ => None,
        }
    }

    pub fn extension(&self) -> &'static str {
        match self {
            Self::LunarRewind => "rewind",
            Self::UpstreamMcpr => "mcpr",
        }
    }
}

impl std::fmt::Display for ReplayFormat {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.as_str())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn upstream_metadata_reads_a_v14_document() {
        let json = r#"{
            "singleplayer": true,
            "serverName": "mc.example.net",
            "duration": 125500,
            "date": 1700000000000,
            "mcversion": "1.8.9",
            "fileFormat": "MCPR",
            "fileFormatVersion": 14,
            "protocol": 47,
            "generator": "ReplayMod v2.6.19",
            "selfId": -1234567,
            "players": ["069a79f4-44e9-4726-a5be-fca90e38aaf5"],
            "futureField": {"nested": [1, 2, 3]}
        }"#;
        let meta: McprMetadata = serde_json::from_str(json).unwrap();
        assert_eq!(meta.file_format, "MCPR");
        assert_eq!(meta.file_format_version, 14);
        assert_eq!(meta.protocol, PROTOCOL_1_8_9);
        assert_eq!(meta.duration, 125500);
        assert!(meta.singleplayer);
        assert_eq!(meta.server_label(), Some("mc.example.net"));
        assert_eq!(meta.players.len(), 1);
        assert!(meta.is_native_version());
        // The unknown field survived into `extra` and re-serialises.
        assert!(meta.extra.contains_key("futureField"));
        let back = serde_json::to_string(&meta).unwrap();
        assert!(back.contains("futureField"));
    }

    #[test]
    fn upstream_metadata_survives_an_empty_document() {
        let meta: McprMetadata = serde_json::from_str("{}").unwrap();
        assert_eq!(meta.file_format, "MCPR");
        assert_eq!(meta.file_format_version, MCPR_FILE_FORMAT_VERSION);
        assert_eq!(meta.duration, 0);
        assert!(meta.server_label().is_none());
    }

    #[test]
    fn rewind_metadata_reads_a_rewind2_document() {
        let json = r#"{
            "id": "6f1c8f0e-2a4b-4b9d-8c2e-3f0a5b7d9e11",
            "recorderVersion": 0,
            "rewindProtocolVersion": 0,
            "minecraftVersion": "1.8.9",
            "minecraftProtocolVersion": 47,
            "duration": 61000,
            "timestamp": 1700000000000,
            "markers": [0, 1500],
            "snapshots": {"0": {"id": "snap0"}, "30000": {"id": "snap1", "duration": 30000}},
            "playerName": "killywilly",
            "playerUUID": "069a79f4-44e9-4726-a5be-fca90e38aaf5",
            "locations": {"LIVE_EXPERIENCE": "multiplayer"},
            "shadow": false,
            "externalMods": {"lunar": "2.0"},
            "mainCompression": "zlib",
            "snapshotsCompression": "zlib",
            "unknownKnob": 7
        }"#;
        let meta: RewindMetadata = serde_json::from_str(json).unwrap();
        assert_eq!(meta.minecraft_version, "1.8.9");
        assert_eq!(meta.minecraft_protocol_version, 47);
        assert_eq!(meta.duration, 61000);
        assert_eq!(meta.markers, vec![0, 1500]);
        assert_eq!(meta.snapshot_ids(), vec!["0", "30000"]);
        assert_eq!(meta.player_name, "killywilly");
        assert_eq!(
            meta.player_uuid.as_deref(),
            Some("069a79f4-44e9-4726-a5be-fca90e38aaf5")
        );
        assert_eq!(meta.main_compression, Compression::Zlib);
        assert_eq!(meta.external_mods.get("lunar").map(String::as_str), Some("2.0"));
        assert!(meta.extra.contains_key("unknownKnob"));
    }

    #[test]
    fn rewind_metadata_defaults_match_the_re_table() {
        let meta: RewindMetadata = serde_json::from_str("{}").unwrap();
        assert_eq!(meta.recorder_version, 0);
        assert_eq!(meta.rewind_protocol_version, 0);
        assert_eq!(meta.minecraft_version, "Unknown");
        assert_eq!(meta.minecraft_protocol_version, -1);
        assert_eq!(meta.duration, -1);
        assert_eq!(meta.timestamp, -1);
        assert_eq!(meta.player_name, "Unknown");
        assert!(meta.player_uuid.is_none());
        assert!(!meta.shadow);
        assert_eq!(meta.main_compression, Compression::Zlib);
        assert_eq!(meta.snapshots_compression, Compression::Zlib);
    }

    #[test]
    fn markers_and_unknown_compression_tags_are_tolerated() {
        let markers: Vec<Marker> =
            serde_json::from_str(r#"[{"time":0,"name":"START_CUT"},{"time":900,"name":"END_CUT","x":1}]"#)
                .unwrap();
        assert_eq!(markers.len(), 2);
        assert_eq!(markers[1].time, 900);
        assert!(markers[1].extra.contains_key("x"));

        let meta: RewindMetadata =
            serde_json::from_str(r#"{"mainCompression":"brotli"}"#).unwrap();
        assert_eq!(meta.main_compression, Compression::Unknown("brotli".into()));
    }

    #[test]
    fn format_extensions_map_both_ways() {
        assert_eq!(
            ReplayFormat::from_extension("MCPR"),
            Some(ReplayFormat::UpstreamMcpr)
        );
        assert_eq!(
            ReplayFormat::from_extension("rewind"),
            Some(ReplayFormat::LunarRewind)
        );
        assert_eq!(ReplayFormat::from_extension("zip"), None);
        assert_eq!(ReplayFormat::LunarRewind.extension(), "rewind");
        assert_eq!(ReplayFormat::UpstreamMcpr.as_str(), "upstream-mcpr");
    }
}
