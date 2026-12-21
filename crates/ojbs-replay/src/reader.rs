//! Reading both containers.
//!
//! One [`Replay`] value holds the format, the parsed metadata, the sidecars and
//! the source container. Packet streams are opened on demand and yielded as a
//! single [`ReplayPacket`] shape whichever format produced them, so a caller
//! that only wants "the packets in order" never branches on the container.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use serde::Serialize;

use crate::container::{Container, ContainerKind};
use crate::error::{ReplayError, Result};
use crate::limits::Limits;
use crate::metadata::{
    Marker, McprMetadata, ReplayFormat, RewindMetadata, SnapshotData, MCPR_FILE_FORMAT,
};
use crate::registry::{self, TICK_MARKER};
use crate::stream::{self, McprRecords, RewindRecords};

/// `metadata.json` - Lunar Rewind.
pub const REWIND_METADATA: &str = "metadata.json";
/// `packets.dat` - Lunar Rewind main stream.
pub const REWIND_STREAM: &str = "packets.dat";
/// `snapshots/` - Lunar Rewind keyframe streams.
pub const REWIND_SNAPSHOT_DIR: &str = "snapshots";
/// `packs/` - Lunar Rewind resource packs.
pub const REWIND_PACKS: &str = "packs/";
/// `metaData.json` - upstream ReplayMod.
pub const MCPR_METADATA: &str = "metaData.json";
/// `recording.tmcpr` - upstream ReplayMod stream.
pub const MCPR_STREAM: &str = "recording.tmcpr";
/// `markers.json` - upstream timeline markers.
pub const MCPR_MARKERS: &str = "markers.json";
/// `mods.json` - upstream mod list.
pub const MCPR_MODS: &str = "mods.json";
/// `thumb.jpg` - optional thumbnail, passed through untouched.
pub const MCPR_THUMB: &str = "thumb.jpg";

/// One packet, whichever container it came from.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ReplayPacket {
    pub index: usize,
    /// Milliseconds from the recording start. `None` when the stream carries no
    /// timeline yet (a Rewind stream before its first `TickMarker`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub time_ms: Option<i64>,
    /// Lunar event ordinal for `.rewind`, ReplayStudio id for `.mcpr`.
    pub packet_id: i32,
    /// Registry name when the id is a Lunar event.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub event: Option<&'static str>,
    pub body_len: usize,
    #[serde(skip)]
    pub body: Vec<u8>,
}

impl ReplayPacket {
    /// Whether this is a Minecraft packet carrier rather than a Lunar event.
    pub fn is_raw_network(&self) -> bool {
        self.event == Some("RawNetwork")
    }
}

/// A packet stream in order.
#[derive(Debug)]
pub enum PacketStream {
    Upstream {
        records: McprRecords,
    },
    Rewind {
        records: RewindRecords,
        time_ms: Option<i64>,
    },
}

impl Iterator for PacketStream {
    type Item = Result<ReplayPacket>;

    fn next(&mut self) -> Option<Self::Item> {
        match self {
            Self::Upstream { records } => {
                let record = records.next()?;
                Some(record.map(|record| ReplayPacket {
                    index: record.index,
                    time_ms: Some(i64::from(record.time_ms)),
                    packet_id: record.packet_id,
                    event: None,
                    body_len: record.body.len(),
                    body: record.body,
                }))
            }
            Self::Rewind { records, time_ms } => {
                let record = records.next()?;
                match record {
                    Ok(record) => {
                        if record.packet_id == TICK_MARKER {
                            match stream::decode_tick_marker(&record.body) {
                                Ok(Some(time)) => *time_ms = Some(time),
                                Ok(None) => {}
                                Err(err) => return Some(Err(err)),
                            }
                        }
                        Some(Ok(ReplayPacket {
                            index: record.index,
                            time_ms: *time_ms,
                            packet_id: record.packet_id,
                            event: registry::lookup(record.packet_id).map(|info| info.name),
                            body_len: record.body.len(),
                            body: record.body,
                        }))
                    }
                    Err(err) => Some(Err(err)),
                }
            }
        }
    }
}

/// One keyframe stream, described without holding its packets.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SnapshotInfo {
    pub id: String,
    pub entry: String,
    pub bytes: usize,
    pub packets: usize,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub metadata: Option<SnapshotData>,
}

/// Everything `info` prints, and the JSON it prints it as.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ReplayInfo {
    pub path: String,
    pub format: String,
    pub container: String,
    pub entries: usize,
    pub packet_count: usize,
    pub duration_ms: i64,
    pub marker_count: usize,
    pub snapshot_count: usize,
    pub thumbnail: bool,
    pub mod_count: usize,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub main_compression: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub upstream: Option<McprMetadata>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub rewind: Option<RewindMetadata>,
}

/// A loaded replay.
#[derive(Debug)]
pub struct Replay {
    source: PathBuf,
    pub format: ReplayFormat,
    pub container: Container,
    pub upstream: Option<McprMetadata>,
    pub rewind: Option<RewindMetadata>,
    pub markers: Vec<Marker>,
    pub mods: BTreeMap<String, String>,
    pub thumbnail: Option<Vec<u8>>,
    pub limits: Limits,
}

impl Replay {
    /// Open with the default caps.
    pub fn open(path: impl AsRef<Path>) -> Result<Self> {
        Self::open_with(path, Limits::default())
    }

    /// Open with explicit caps.
    pub fn open_with(path: impl AsRef<Path>, limits: Limits) -> Result<Self> {
        let path = path.as_ref().to_path_buf();
        let container = Container::open(&path, &limits)?;
        let format = detect(&container, &limits)?;

        let mut replay = Self {
            source: path,
            format,
            container,
            upstream: None,
            rewind: None,
            markers: Vec::new(),
            mods: BTreeMap::new(),
            thumbnail: None,
            limits,
        };

        match format {
            ReplayFormat::LunarRewind => {
                let bytes = replay.container.read_required(REWIND_METADATA, &limits)?;
                limits.check("metadata", bytes.len(), limits.max_metadata_bytes)?;
                let meta: RewindMetadata = serde_json::from_slice(&bytes)?;
                replay.markers = meta
                    .markers
                    .iter()
                    .map(|time| Marker {
                        time: *time,
                        name: String::new(),
                        extra: BTreeMap::new(),
                    })
                    .collect();
                replay.rewind = Some(meta);
            }
            ReplayFormat::UpstreamMcpr => {
                let bytes = replay.container.read_required(MCPR_METADATA, &limits)?;
                limits.check("metadata", bytes.len(), limits.max_metadata_bytes)?;
                let meta: McprMetadata = serde_json::from_slice(&bytes)?;
                if !meta.file_format.eq_ignore_ascii_case(MCPR_FILE_FORMAT) {
                    return Err(ReplayError::Format(format!(
                        "metaData.json declares fileFormat {:?}, expected {MCPR_FILE_FORMAT}",
                        meta.file_format
                    )));
                }
                replay.upstream = Some(meta);
                replay.markers = read_markers(&replay.container, &limits)?;
                replay.mods = read_mods(&replay.container, &limits)?;
                replay.thumbnail = replay.container.read(MCPR_THUMB, &limits)?;
            }
        }

        Ok(replay)
    }

    /// Where this replay was read from.
    pub fn source(&self) -> &Path {
        &self.source
    }

    pub fn container_kind(&self) -> ContainerKind {
        self.container.kind()
    }

    /// The main packet stream, in order.
    pub fn packets(&self) -> Result<PacketStream> {
        match self.format {
            ReplayFormat::UpstreamMcpr => {
                let data = self
                    .container
                    .read_required(MCPR_STREAM, &self.limits)?;
                self.limits
                    .check("packet stream", data.len(), self.limits.max_packet_stream_bytes)?;
                Ok(PacketStream::Upstream {
                    records: McprRecords::new(data, self.limits),
                })
            }
            ReplayFormat::LunarRewind => {
                let compression = self.rewind_compression();
                let data = self
                    .container
                    .read_required(REWIND_STREAM, &self.limits)?;
                self.limits
                    .check("packet stream", data.len(), self.limits.max_packet_stream_bytes)?;
                Ok(PacketStream::Rewind {
                    records: RewindRecords::new(data, compression, self.limits),
                    time_ms: None,
                })
            }
        }
    }

    /// One snapshot stream, in order.
    pub fn snapshot_packets(&self, id: &str) -> Result<PacketStream> {
        self.snapshot_stream(id)?
            .map(|(_, stream)| stream)
            .ok_or_else(|| ReplayError::Zip(format!("no member named {}", snapshot_entry(id))))
    }

    /// One snapshot stream with its raw byte length, or `None` when the
    /// container does not hold it (an upstream recording never does, and a
    /// metadata entry can name a stream that was not written).
    pub fn snapshot_stream(&self, id: &str) -> Result<Option<(usize, PacketStream)>> {
        let compression = self
            .rewind
            .as_ref()
            .map(|meta| meta.snapshots_compression.clone())
            .unwrap_or(crate::codec::Compression::Zlib);
        let entry = snapshot_entry(id);
        let Some(data) = self.container.read(&entry, &self.limits)? else {
            return Ok(None);
        };
        self.limits
            .check("snapshot stream", data.len(), self.limits.max_packet_stream_bytes)?;
        let bytes = data.len();
        Ok(Some((
            bytes,
            PacketStream::Rewind {
                records: RewindRecords::new(data, compression, self.limits),
                time_ms: None,
            },
        )))
    }

    /// Compression of the main stream.
    pub fn rewind_compression(&self) -> crate::codec::Compression {
        self.rewind
            .as_ref()
            .map(|meta| meta.main_compression.clone())
            .unwrap_or(crate::codec::Compression::Zlib)
    }

    /// Records in the main stream. Walks headers only - nothing is inflated.
    pub fn count_packets(&self) -> Result<usize> {
        match self.format {
            ReplayFormat::UpstreamMcpr => {
                let data = self.container.read_required(MCPR_STREAM, &self.limits)?;
                self.limits
                    .check("packet stream", data.len(), self.limits.max_packet_stream_bytes)?;
                stream::count_mcpr_records(&data, &self.limits)
            }
            ReplayFormat::LunarRewind => {
                let data = self.container.read_required(REWIND_STREAM, &self.limits)?;
                self.limits
                    .check("packet stream", data.len(), self.limits.max_packet_stream_bytes)?;
                stream::record_offsets(&data, &self.rewind_compression(), &self.limits)
                    .map(|offsets| offsets.len())
            }
        }
    }

    /// Keyframe streams, counted but not held.
    pub fn snapshots(&self) -> Result<Vec<SnapshotInfo>> {
        let meta = match &self.rewind {
            Some(meta) => meta,
            None => return Ok(Vec::new()),
        };
        let ids = meta.snapshot_ids();
        self.limits
            .check("snapshots", ids.len(), self.limits.max_snapshots)?;
        let mut out = Vec::with_capacity(ids.len());
        for id in ids {
            let entry = snapshot_entry(id);
            let data = match self.container.read(&entry, &self.limits)? {
                Some(data) => data,
                None => {
                    // Metadata names a stream the container does not carry.
                    // Report it with zero packets rather than pretending it is
                    // not there.
                    out.push(SnapshotInfo {
                        id: id.to_owned(),
                        entry,
                        bytes: 0,
                        packets: 0,
                        metadata: meta.snapshots.get(id).cloned(),
                    });
                    continue;
                }
            };
            let packets = stream::record_offsets(
                &data,
                &meta.snapshots_compression,
                &self.limits,
            )?
            .len();
            out.push(SnapshotInfo {
                id: id.to_owned(),
                entry,
                bytes: data.len(),
                packets,
                metadata: meta.snapshots.get(id).cloned(),
            });
        }
        Ok(out)
    }

    /// Recording length in milliseconds, falling back to the last packet time.
    pub fn duration_ms(&self) -> Result<i64> {
        if let Some(upstream) = &self.upstream {
            if upstream.duration > 0 {
                return Ok(upstream.duration);
            }
        }
        if let Some(rewind) = &self.rewind {
            if rewind.duration > 0 {
                return Ok(rewind.duration);
            }
        }
        let mut last = 0i64;
        for packet in self.packets()? {
            let packet = packet?;
            if let Some(time) = packet.time_ms {
                last = last.max(time);
            }
        }
        Ok(last)
    }

    /// Everything `info` reports.
    pub fn info(&self) -> Result<ReplayInfo> {
        let names = self.container.names();
        Ok(ReplayInfo {
            path: self.source.display().to_string(),
            format: self.format.as_str().to_owned(),
            container: self.container_kind().as_str().to_owned(),
            entries: names.len(),
            packet_count: self.count_packets()?,
            duration_ms: self.duration_ms()?,
            marker_count: self.markers.len(),
            snapshot_count: self
                .rewind
                .as_ref()
                .map(|meta| meta.snapshots.len())
                .unwrap_or(0),
            thumbnail: self.thumbnail.is_some(),
            mod_count: self.mods.len(),
            main_compression: self
                .rewind
                .as_ref()
                .map(|meta| meta.main_compression.tag().to_owned()),
            upstream: self.upstream.clone(),
            rewind: self.rewind.clone(),
        })
    }
}

/// `snapshots/<id>/packets.dat`.
pub fn snapshot_entry(id: &str) -> String {
    format!("{REWIND_SNAPSHOT_DIR}/{id}/{REWIND_STREAM}")
}

/// Which container a source holds. Fails closed when it holds neither.
pub fn detect(container: &Container, limits: &Limits) -> Result<ReplayFormat> {
    let names = container.names();
    let has = |name: &str| names.iter().any(|entry| entry == name);
    let rewind = has(REWIND_METADATA) && has(REWIND_STREAM);
    let upstream = has(MCPR_METADATA) || has(MCPR_STREAM);

    match (rewind, upstream) {
        (true, false) => Ok(ReplayFormat::LunarRewind),
        (false, true) => Ok(ReplayFormat::UpstreamMcpr),
        (true, true) => {
            // Both sidecars present (a folder holding both, or a converted file
            // with a leftover). The metadata decides.
            if let Some(bytes) = container.read(REWIND_METADATA, limits)? {
                let value: serde_json::Value = serde_json::from_slice(&bytes)?;
                if value.get("rewindProtocolVersion").is_some()
                    || value.get("mainCompression").is_some()
                {
                    return Ok(ReplayFormat::LunarRewind);
                }
            }
            if let Some(bytes) = container.read(MCPR_METADATA, limits)? {
                let value: serde_json::Value = serde_json::from_slice(&bytes)?;
                if value.get("fileFormat").and_then(|v| v.as_str()) == Some(MCPR_FILE_FORMAT) {
                    return Ok(ReplayFormat::UpstreamMcpr);
                }
            }
            Err(ReplayError::Format(
                "both metadata.json and metaData.json are present and neither identifies itself"
                    .into(),
            ))
        }
        (false, false) => Err(ReplayError::UnsupportedFormat { entries: names }),
    }
}

fn read_markers(container: &Container, limits: &Limits) -> Result<Vec<Marker>> {
    let bytes = match container.read(MCPR_MARKERS, limits)? {
        Some(bytes) => bytes,
        None => return Ok(Vec::new()),
    };
    limits.check("markers", bytes.len(), limits.max_metadata_bytes)?;
    let value: serde_json::Value = serde_json::from_slice(&bytes)?;
    match value {
        serde_json::Value::Array(_) => Ok(serde_json::from_value(value)?),
        serde_json::Value::Object(map) => match map.get("markers") {
            Some(inner) => Ok(serde_json::from_value(inner.clone())?),
            None => Err(ReplayError::Json(
                "markers.json is an object with no `markers` array".into(),
            )),
        },
        _ => Err(ReplayError::Json(
            "markers.json is neither an array nor an object".into(),
        )),
    }
}

fn read_mods(container: &Container, limits: &Limits) -> Result<BTreeMap<String, String>> {
    let bytes = match container.read(MCPR_MODS, limits)? {
        Some(bytes) => bytes,
        None => return Ok(BTreeMap::new()),
    };
    limits.check("mods", bytes.len(), limits.max_metadata_bytes)?;
    let value: BTreeMap<String, String> = serde_json::from_slice(&bytes)?;
    Ok(value)
}
