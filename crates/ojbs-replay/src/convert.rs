//! Converting between the two containers.
//!
//! The bridge is Minecraft-level packets: an `.mcpr` record *is* an MC packet
//! id plus body, and a Rewind `RawNetwork` event wraps exactly that. So
//!
//! - `.mcpr` -> `.rewind`: each record becomes `RawNetwork { id, body, clientbound, play }`,
//!   timestamped by a `TickMarker` before each record whose time changed.
//! - `.rewind` -> `.mcpr`: each `RawNetwork` event is unwrapped back to its id
//!   and body; every other Lunar event is counted in `skipped` because a
//!   ReplayMod recorder cannot represent it.
//! - same format -> same format: records are kept verbatim, `TickMarker`s are
//!   regenerated from the times and snapshot streams are carried across.

use std::collections::BTreeMap;
use std::path::Path;

use serde::Serialize;

use crate::error::{ReplayError, Result};
use crate::limits::Limits;
use crate::loader::{self, RawNetworkPacket};
use crate::metadata::{
    Marker, McprMetadata, ReplayFormat, RewindMetadata, MC_VERSION_1_8_9,
};
use crate::reader::{PacketStream, Replay, REWIND_PACKS};
use crate::registry::{RAW_NETWORK, TICK_MARKER};
use crate::stream::StreamRecord;
use crate::writer::{self, ReplayDocument};

/// What a conversion did, for the CLI and for tests.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ConversionReport {
    pub source: String,
    pub target: String,
    pub source_format: String,
    pub target_format: String,
    pub packets_in: usize,
    pub packets_out: usize,
    pub markers: usize,
    pub snapshots: usize,
    pub packs: usize,
    pub thumbnail: bool,
    /// Lunar events a `.mcpr` cannot carry, counted by registry name.
    pub skipped: BTreeMap<String, usize>,
    pub bytes_out: usize,
}

/// Pick the output container from the destination extension.
pub fn target_format(target: &Path) -> Result<ReplayFormat> {
    let ext = target.extension().and_then(|ext| ext.to_str());
    ext.and_then(ReplayFormat::from_extension)
        .ok_or_else(|| {
            ReplayError::Format(format!(
                "output {} needs a .mcpr or .rewind extension to name its container",
                target.display()
            ))
        })
}

/// Read `source` and write the same recording as the container `target` names.
pub fn convert(source: impl AsRef<Path>, target: impl AsRef<Path>) -> Result<ConversionReport> {
    convert_with(source, target, Limits::default())
}

pub fn convert_with(
    source: impl AsRef<Path>,
    target: impl AsRef<Path>,
    limits: Limits,
) -> Result<ConversionReport> {
    let source = source.as_ref();
    let target = target.as_ref();
    let out_format = target_format(target)?;
    let replay = Replay::open_with(source, limits)?;
    let (document, packets_in, skipped) = document_from(&replay, out_format)?;

    if let Some(parent) = target.parent() {
        if !parent.as_os_str().is_empty() {
            std::fs::create_dir_all(parent)?;
        }
    }
    let bytes_out = writer::write(&document, target)?;
    let packets_out = match out_format {
        ReplayFormat::LunarRewind => {
            crate::stream::rewind_record_count(&document.packets, true)
        }
        ReplayFormat::UpstreamMcpr => document.packets.len(),
    };

    Ok(ConversionReport {
        source: source.display().to_string(),
        target: target.display().to_string(),
        source_format: replay.format.as_str().to_owned(),
        target_format: out_format.as_str().to_owned(),
        packets_in,
        packets_out,
        markers: document.markers.len(),
        snapshots: document.snapshots.len(),
        packs: document.packs.len(),
        thumbnail: document.thumbnail.is_some(),
        skipped,
        bytes_out,
    })
}

/// Turn an open replay into the document the writer wants.
pub fn document_from(
    replay: &Replay,
    target: ReplayFormat,
) -> Result<(ReplayDocument, usize, BTreeMap<String, usize>)> {
    let mut doc = ReplayDocument::new(target);
    doc.markers = replay.markers.clone();
    doc.thumbnail = replay.thumbnail.clone();
    // `packs/` and snapshot streams belong to the Rewind container only; an
    // upstream recording has nowhere to put them.
    if target == ReplayFormat::LunarRewind {
        doc.packs = replay.container.read_prefixed(REWIND_PACKS, &replay.limits)?;
    }
    doc.mods = if !replay.mods.is_empty() {
        replay.mods.clone()
    } else {
        replay
            .rewind
            .as_ref()
            .map(|meta| meta.external_mods.clone())
            .unwrap_or_default()
    };

    let mut skipped = BTreeMap::new();
    let (packets, packets_in) =
        collect(replay.packets()?, replay.format, target, &mut skipped)?;
    doc.packets = packets;

    match replay.format {
        ReplayFormat::UpstreamMcpr => {
            let up = replay.upstream.clone().unwrap_or_default();
            doc.upstream = up.clone();
            let duration = if up.duration > 0 {
                up.duration
            } else {
                doc.last_time_ms()
            };
            let mut rewind = RewindMetadata::new_1_8_9(duration, up.date.unwrap_or(-1));
            rewind.external_mods = doc.mods.clone();
            rewind.markers = doc.markers.iter().map(|marker| marker.time).collect();
            doc.rewind = rewind;
        }
        ReplayFormat::LunarRewind => {
            let rw = replay.rewind.clone().unwrap_or_default();
            doc.rewind = rw.clone();
            let up = McprMetadata {
                duration: if rw.duration > 0 {
                    rw.duration
                } else {
                    doc.last_time_ms()
                },
                date: (rw.timestamp >= 0).then_some(rw.timestamp),
                mcversion: if rw.minecraft_version == "Unknown" || rw.minecraft_version.is_empty() {
                    MC_VERSION_1_8_9.to_owned()
                } else {
                    rw.minecraft_version.clone()
                },
                protocol: if rw.minecraft_protocol_version > 0 {
                    rw.minecraft_protocol_version
                } else {
                    crate::metadata::PROTOCOL_1_8_9
                },
                generator: Some("ojbs-replay".to_owned()),
                ..McprMetadata::default()
            };
            doc.upstream = up;
        }
    }

    // Snapshot streams only exist in the Rewind container and are kept only
    // when the destination is one too.
    if replay.format == ReplayFormat::LunarRewind && target == ReplayFormat::LunarRewind {
        for info in replay.snapshots()? {
            let (records, _) = collect(
                replay.snapshot_packets(&info.id)?,
                ReplayFormat::LunarRewind,
                target,
                &mut skipped,
            )?;
            doc.snapshots.push((info.id, records));
        }
    }

    Ok((doc, packets_in, skipped))
}

/// Map one source packet stream onto stream records for `target`.
fn collect(
    stream: PacketStream,
    source: ReplayFormat,
    target: ReplayFormat,
    skipped: &mut BTreeMap<String, usize>,
) -> Result<(Vec<StreamRecord>, usize)> {
    let mut out = Vec::new();
    let mut count = 0usize;
    for packet in stream {
        let packet = packet?;
        count += 1;
        let time_ms = packet.time_ms.unwrap_or(0);
        match (source, target) {
            // Already a Lunar event or a marker: carried, or regenerated.
            (ReplayFormat::LunarRewind, ReplayFormat::LunarRewind) => {
                if packet.packet_id == TICK_MARKER {
                    continue;
                }
                out.push(StreamRecord::new(time_ms, packet.packet_id, packet.body));
            }
            // An MC packet on both sides.
            (ReplayFormat::UpstreamMcpr, ReplayFormat::UpstreamMcpr) => {
                out.push(StreamRecord::new(time_ms, packet.packet_id, packet.body));
            }
            // Wrap the MC packet in a RawNetwork event.
            (ReplayFormat::UpstreamMcpr, ReplayFormat::LunarRewind) => {
                let raw = RawNetworkPacket::new(packet.packet_id, packet.body);
                out.push(StreamRecord::new(
                    time_ms,
                    RAW_NETWORK,
                    loader::encode_raw_network(&raw),
                ));
            }
            // Unwrap RawNetwork; a ReplayMod file has no slot for the rest.
            (ReplayFormat::LunarRewind, ReplayFormat::UpstreamMcpr) => {
                if packet.packet_id == RAW_NETWORK {
                    let raw = loader::decode_raw_network(&packet.body)?;
                    out.push(StreamRecord::new(time_ms, raw.packet_id, raw.data));
                } else if packet.packet_id != TICK_MARKER {
                    let name = packet.event.unwrap_or("Unknown").to_owned();
                    *skipped.entry(name).or_default() += 1;
                }
            }
        }
    }
    Ok((out, count))
}

/// A marker list from raw times, for callers building a timeline by hand.
pub fn markers_from_times(times: &[i64]) -> Vec<Marker> {
    times
        .iter()
        .map(|time| Marker {
            time: *time,
            name: String::new(),
            extra: BTreeMap::new(),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn target_format_comes_from_the_extension() {
        assert_eq!(
            target_format(Path::new("out.mcpr")).unwrap(),
            ReplayFormat::UpstreamMcpr
        );
        assert_eq!(
            target_format(Path::new("out.REWIND")).unwrap(),
            ReplayFormat::LunarRewind
        );
        assert!(matches!(
            target_format(Path::new("out.zip")),
            Err(ReplayError::Format(_))
        ));
        assert!(matches!(
            target_format(Path::new("out")),
            Err(ReplayError::Format(_))
        ));
    }

    #[test]
    fn markers_keep_their_times() {
        let markers = markers_from_times(&[0, 1500]);
        assert_eq!(markers.len(), 2);
        assert_eq!(markers[1].time, 1500);
        assert!(markers[0].name.is_empty());
    }
}
