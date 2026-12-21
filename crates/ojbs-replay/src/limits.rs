//! Caps applied before any allocation. A replay is untrusted input: every
//! length that reaches `Vec::with_capacity` or a decompressor has already been
//! compared against one of these numbers.

use crate::error::{ReplayError, Result};

/// Size gates for one replay read.
#[derive(Debug, Clone, Copy)]
pub struct Limits {
    /// Whole archive (or extracted directory tree) on disk.
    pub max_archive_bytes: usize,
    /// Central-directory entries walked.
    pub max_entries: usize,
    /// Packet records walked while indexing a stream.
    pub max_records: usize,
    /// `metadata.json` / `metaData.json` / `markers.json` / `mods.json`.
    pub max_metadata_bytes: usize,
    /// `packets.dat` / `recording.tmcpr` / `snapshots/<id>/packets.dat`.
    pub max_packet_stream_bytes: usize,
    /// One record after inflation. Minecraft's own packet ceiling is 2 MiB;
    /// this leaves room for the Lunar event payloads wrapped around it.
    pub max_inflated_record: usize,
    /// `thumb.jpg` / thumbnail passthrough.
    pub max_thumbnail_bytes: usize,
    /// `packs/*` entries carried through a conversion.
    pub max_pack_bytes: usize,
    /// Snapshot streams opened per replay.
    pub max_snapshots: usize,
    /// One encoded world-snapshot block, header and JSON/block body included.
    pub max_snapshot_bytes: usize,
    /// Every world-snapshot block a session keeps decoded at once.
    pub max_snapshot_total_bytes: usize,
    /// Entities inside one world snapshot.
    pub max_snapshot_entities: usize,
    /// Scoreboard objectives (and teams) inside one world snapshot.
    pub max_snapshot_objectives: usize,
    /// Scoreboard scores (and team members) inside one world snapshot.
    pub max_snapshot_scores: usize,
    /// One string field of a world snapshot: names, uuids, display text.
    pub max_snapshot_string: usize,
}

impl Default for Limits {
    fn default() -> Self {
        Self {
            max_archive_bytes: 4 << 30,
            max_entries: 4096,
            max_records: 4_000_000,
            max_metadata_bytes: 16 << 20,
            max_packet_stream_bytes: 512 << 20,
            max_inflated_record: 8 << 20,
            max_thumbnail_bytes: 4 << 20,
            max_pack_bytes: 64 << 20,
            max_snapshots: 256,
            max_snapshot_bytes: 8 << 20,
            max_snapshot_total_bytes: 256 << 20,
            max_snapshot_entities: 65_536,
            max_snapshot_objectives: 1_024,
            max_snapshot_scores: 100_000,
            max_snapshot_string: 32_767,
        }
    }
}

impl Limits {
    pub(crate) fn check(&self, what: &'static str, len: usize, max: usize) -> Result<()> {
        if len > max {
            return Err(ReplayError::Bounds { what, len, max });
        }
        Ok(())
    }
}
