//! Writing both containers.
//!
//! A [`ReplayDocument`] is the format-neutral shape a conversion produces: the
//! packets as `(time, packet_id, body)` plus the metadata, markers, sidecars
//! and any snapshot streams. [`write`] turns one into bytes for either format.
//!
//! What each writer emits:
//!
//! | Lunar Rewind `.rewind` | upstream `.mcpr` |
//! |---|---|
//! | `metadata.json` (`Rewind2`) | `metaData.json` (v14) |
//! | `packets.dat` (stored; internally zlib) | `recording.tmcpr` (deflated by the zip) |
//! | `snapshots/<id>/packets.dat` | `markers.json` (when non-empty) |
//! | `packs/...` passthrough | `mods.json` (when non-empty) |
//! | `thumb.jpg` when present | `recording.tmcpr.crc32` |
//! | | `thumb.jpg` when present |

use std::collections::BTreeMap;
use std::path::Path;

use crate::error::Result;
use crate::metadata::{Marker, McprMetadata, ReplayFormat, RewindMetadata, MC_VERSION_1_8_9};
use crate::stream::{self, StreamRecord};
use crate::zip::ZipWriter;

/// Deflate level for the outer zip. ReplayMod uses the zip default (6).
pub const ZIP_DEFLATE_LEVEL: u32 = 6;
/// `Deflater(1)` - the level a Rewind writer uses inside `packets.dat`.
pub const REWIND_DEFLATE_LEVEL: u32 = 1;

/// One replay in memory, ready to write.
#[derive(Debug, Clone)]
pub struct ReplayDocument {
    pub format: ReplayFormat,
    pub upstream: McprMetadata,
    pub rewind: RewindMetadata,
    pub markers: Vec<Marker>,
    pub mods: BTreeMap<String, String>,
    pub thumbnail: Option<Vec<u8>>,
    /// `packs/<name>` entries carried through unchanged.
    pub packs: Vec<(String, Vec<u8>)>,
    pub packets: Vec<StreamRecord>,
    /// Snapshot id -> records.
    pub snapshots: Vec<(String, Vec<StreamRecord>)>,
}

impl ReplayDocument {
    /// An empty document for `format`, with metadata defaults for 1.8.9.
    pub fn new(format: ReplayFormat) -> Self {
        Self {
            format,
            upstream: McprMetadata::default(),
            rewind: RewindMetadata::default(),
            markers: Vec::new(),
            mods: BTreeMap::new(),
            thumbnail: None,
            packs: Vec::new(),
            packets: Vec::new(),
            snapshots: Vec::new(),
        }
    }

    /// Recording length implied by the packets.
    pub fn last_time_ms(&self) -> i64 {
        self.packets
            .iter()
            .map(|record| record.time_ms)
            .max()
            .unwrap_or(0)
    }
}

/// Write `document` to `path`, picking the container from its extension.
/// Returns the number of bytes written.
pub fn write(document: &ReplayDocument, path: impl AsRef<Path>) -> Result<usize> {
    let bytes = to_bytes(document)?;
    std::fs::write(path, &bytes)?;
    Ok(bytes.len())
}

/// Encode `document` as a zip archive.
pub fn to_bytes(document: &ReplayDocument) -> Result<Vec<u8>> {
    let mut zip = ZipWriter::new();
    match document.format {
        ReplayFormat::LunarRewind => write_rewind(document, &mut zip)?,
        ReplayFormat::UpstreamMcpr => write_mcpr(document, &mut zip)?,
    }
    Ok(zip.finish())
}

fn write_mcpr(document: &ReplayDocument, zip: &mut ZipWriter) -> Result<()> {
    let mut meta = document.upstream.clone();
    meta.file_format = crate::metadata::MCPR_FILE_FORMAT.to_owned();
    meta.file_format_version = crate::metadata::MCPR_FILE_FORMAT_VERSION;
    if meta.duration <= 0 {
        meta.duration = document.last_time_ms();
    }
    if meta.mcversion.is_empty() {
        meta.mcversion = MC_VERSION_1_8_9.to_owned();
    }
    if meta.protocol == 0 {
        meta.protocol = crate::metadata::PROTOCOL_1_8_9;
    }
    zip.add_best(
        crate::reader::MCPR_METADATA,
        &serde_json::to_vec_pretty(&meta)?,
    )?;

    let stream = stream::encode_mcpr(&document.packets)?;
    let crc = crc32fast::hash(&stream);
    zip.add_deflated(crate::reader::MCPR_STREAM, &stream, ZIP_DEFLATE_LEVEL)?;
    // ReplayMod stores the stream's CRC-32 next to it so a truncated download
    // can be spotted without decompressing the whole recording.
    zip.add_stored(
        "recording.tmcpr.crc32",
        format!("{crc:08x}").as_bytes(),
    )?;

    if !document.markers.is_empty() {
        zip.add_best(
            crate::reader::MCPR_MARKERS,
            &serde_json::to_vec(&document.markers)?,
        )?;
    }
    if !document.mods.is_empty() {
        zip.add_best(crate::reader::MCPR_MODS, &serde_json::to_vec(&document.mods)?)?;
    }
    if let Some(thumb) = &document.thumbnail {
        zip.add_stored(crate::reader::MCPR_THUMB, thumb)?;
    }
    Ok(())
}

fn write_rewind(document: &ReplayDocument, zip: &mut ZipWriter) -> Result<()> {
    use crate::codec::Compression;

    let mut meta = document.rewind.clone();
    if meta.minecraft_version.is_empty() || meta.minecraft_version == "Unknown" {
        meta.minecraft_version = MC_VERSION_1_8_9.to_owned();
    }
    if meta.minecraft_protocol_version <= 0 {
        meta.minecraft_protocol_version = crate::metadata::PROTOCOL_1_8_9;
    }
    if meta.duration <= 0 {
        meta.duration = document.last_time_ms();
    }
    // The timeline lives in metadata.json as plain milliseconds; names are an
    // upstream-only concept.
    meta.markers = document.markers.iter().map(|marker| marker.time).collect();
    for (id, _records) in &document.snapshots {
        meta.snapshots.entry(id.clone()).or_default();
    }

    let compression = meta.main_compression.clone();
    if let Compression::Unknown(tag) = &meta.main_compression {
        // A recording that declares a compression nobody can decode is not a
        // recording, even when it happens to hold no packets.
        return Err(crate::error::ReplayError::CompressionUnavailable {
            algorithm: "compression",
            hint: format!("cannot write unknown tag {tag:?}"),
        });
    }
    zip.add_best(
        crate::reader::REWIND_METADATA,
        &serde_json::to_vec_pretty(&meta)?,
    )?;

    // The main stream is already compressed record by record; storing it
    // keeps the inner framing visible and matches the recorder.
    let stream = stream::encode_rewind(
        &document.packets,
        &compression,
        REWIND_DEFLATE_LEVEL,
        true,
    )?;
    zip.add_stored(crate::reader::REWIND_STREAM, &stream)?;

    for (id, records) in &document.snapshots {
        let snapshot_stream = stream::encode_rewind(
            records,
            &meta.snapshots_compression,
            REWIND_DEFLATE_LEVEL,
            true,
        )?;
        zip.add_stored(&crate::reader::snapshot_entry(id), &snapshot_stream)?;
    }

    for (name, bytes) in &document.packs {
        let name = name.strip_prefix(crate::reader::REWIND_PACKS).unwrap_or(name);
        if name.is_empty() {
            continue;
        }
        zip.add_deflated(&format!("{}{name}", crate::reader::REWIND_PACKS), bytes, 1)?;
    }

    if let Some(thumb) = &document.thumbnail {
        zip.add_stored(crate::reader::MCPR_THUMB, thumb)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::codec::Compression;
    use crate::error::ReplayError;

    #[test]
    fn a_document_encodes_both_formats() {
        let mut doc = ReplayDocument::new(ReplayFormat::LunarRewind);
        doc.packets
            .push(StreamRecord::new(0, 1, vec![0x26, 0x00]));
        doc.packets
            .push(StreamRecord::new(100, 1, vec![0x26, 0x01]));
        doc.markers.push(Marker {
            time: 0,
            name: "START_CUT".into(),
            extra: BTreeMap::new(),
        });
        doc.mods.insert("lunarclient".into(), "2.0".into());

        let rewind = to_bytes(&doc).unwrap();
        let archive = crate::zip::ZipArchive::from_bytes(rewind, &crate::limits::Limits::default())
            .unwrap();
        assert!(archive.has(crate::reader::REWIND_METADATA));
        assert!(archive.has(crate::reader::REWIND_STREAM));
        let meta: RewindMetadata =
            serde_json::from_slice(&archive.read(crate::reader::REWIND_METADATA, &crate::limits::Limits::default()).unwrap())
                .unwrap();
        assert_eq!(meta.markers, vec![0]);
        assert_eq!(meta.duration, 100);
        assert_eq!(meta.minecraft_protocol_version, 47);

        let mut upstream = doc;
        upstream.format = ReplayFormat::UpstreamMcpr;
        let mcpr = to_bytes(&upstream).unwrap();
        let archive = crate::zip::ZipArchive::from_bytes(mcpr, &crate::limits::Limits::default())
            .unwrap();
        assert!(archive.has(crate::reader::MCPR_METADATA));
        assert!(archive.has(crate::reader::MCPR_STREAM));
        assert!(archive.has("recording.tmcpr.crc32"));
        assert!(archive.has(crate::reader::MCPR_MARKERS));
        assert!(archive.has(crate::reader::MCPR_MODS));
    }

    #[test]
    fn unknown_compression_is_refused_at_write_not_silently_downgraded() {
        let mut doc = ReplayDocument::new(ReplayFormat::LunarRewind);
        doc.rewind.main_compression = Compression::Unknown("brotli".into());
        assert!(matches!(
            to_bytes(&doc),
            Err(ReplayError::CompressionUnavailable { .. })
        ));
    }
}
