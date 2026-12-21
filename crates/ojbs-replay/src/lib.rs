//! Replay IO for the two containers the client has to read and write:
//!
//! - **Lunar Rewind** (`.rewind`): `metadata.json` (`Rewind2`), `packets.dat`,
//!   `snapshots/<id>/packets.dat`, `packs/`. Records are VarInt-length-prefixed,
//!   zlib/zstd/lz4 compressed, and carry a 2-byte trailing seek record for
//!   reverse playback. Packet ids are ordinals into a 50-entry Lunar event
//!   registry whose entry 1, `RawNetwork`, wraps a real Minecraft packet.
//! - **Upstream ReplayMod** (`.mcpr`): `metaData.json` (v14), `recording.tmcpr`
//!   (`int32 time, int32 length, varint packet id + body`), `markers.json`,
//!   `mods.json`, `resourcepack/` (ignored), `thumb.jpg` (passthrough).
//!
//! Layout:
//!
//! | module | job |
//! |---|---|
//! | [`zip`] | in-memory zip reader/writer (stored + deflate) |
//! | [`container`] | archive or extracted folder behind one interface |
//! | [`metadata`] | `McprMetadata` (v14), `RewindMetadata` (`Rewind2`), markers |
//! | [`registry`] | the group-0 event table and an extensible registry model |
//! | [`event`] | group-0 event bodies: one typed codec per id, unknown passthrough |
//! | [`loader`] | `ByteBufLoader` caps and the `RawNetwork` payload |
//! | [`codec`] | `RewindType` and bounded per-record compression |
//! | [`stream`] | both record framings, iterators, seek records |
//! | [`playback`] | the timeline: play/pause/seek/speed, interpolation, sinks |
//! | [`reader`] | format detection, metadata, packet and snapshot streams |
//! | [`snapshot`] | world snapshots in keyframe streams: block codec, session restore, keyframe markers |
//! | [`writer`] | emit either container from a `ReplayDocument` |
//! | [`convert`] | `.mcpr` <-> `.rewind` through MC packets |
//! | [`capture`] | `OJBSPCAP` capture -> `.rewind` / `.mcpr` |
//! | [`feed`] | the player sink: paced replay into a live target |
//! | [`world`] | replay packets into the 1.8.9 world tracker, one snapshot per time |
//! | [`cli`] | `info`, `convert`, `dump`, `play`, `feed`, `from-capture`, `analyze` |
//!
//! Every length from the file is checked against [`limits::Limits`] before it
//! is used, and a malformed record ends its iterator instead of resyncing on
//! garbage. Unknown metadata fields survive a read/write round trip.
//!
//! Compression: zlib (and the "raw when not a zlib stream" case) is always on
//! through `flate2`. LZ4 block decode is in-tree behind `--features lz4`. ZSTD
//! needs an external decoder; with or without `--features zstd` a zstd record
//! returns `CompressionUnavailable` with the exact next step, never a guess.

pub mod capture;
pub mod cli;
pub mod codec;
pub mod container;
pub mod convert;
pub mod error;
pub mod event;
pub mod feed;
pub mod limits;
pub mod loader;
pub mod metadata;
pub mod playback;
pub mod reader;
pub mod registry;
pub mod snapshot;
pub mod stream;
pub mod world;
pub mod writer;
pub mod zip;

pub use capture::{CaptureConfig, CaptureReport};
pub use codec::Compression;
pub use container::{Container, ContainerKind};
pub use convert::{convert, ConversionReport};
pub use error::{ReplayError, Result};
pub use event::{EventBody, EventCodec};
pub use feed::{
    feed_playback, feed_replay, CallbackTarget, Delivery, DirectionFilter, FeedConfig, FeedReport,
    HeldPacket, Pacer, RealPacer, RecordedPacket, RecordingPacer, RecordingTarget, ReplayTarget,
    TcpClientTarget, DEFAULT_FEED_SPEED,
};
pub use limits::Limits;
pub use loader::RawNetworkPacket;
pub use metadata::{
    Marker, McprMetadata, ReplayFormat, RewindMetadata, SnapshotData, MCPR_FILE_FORMAT_VERSION,
};
pub use playback::{
    snapshots_from_replay, EventFilter, PacketClass, PlaybackEvent, PlaybackState, PlaybackStats,
    ReplaySink, SnapshotPoint, SnapshotSelection, StepReport, TickState, DEFAULT_SPEED, MAX_SPEED,
    MIN_SPEED, TICK_MS,
};
pub use reader::{PacketStream, Replay, ReplayInfo, ReplayPacket, SnapshotInfo};
pub use snapshot::{
    keyframe_marker, keyframe_times, ChunkBounds, ChunksSummary, EntitySnapshot, PlayerSnapshot,
    PlayerSummary, ReplaySession, ScoreSnapshot, ScoreboardObjective, ScoreboardSnapshot,
    SeekReport, SnapshotBlock, SnapshotCatalog, SnapshotEncoding, SnapshotPointInfo, SnapshotReader,
    SnapshotScan, SnapshotSummary, SnapshotWriter, TeamSnapshot, WorldSnapshot, KEYFRAME_MARKER,
    WORLD_SNAPSHOT_EVENT, WORLD_SNAPSHOT_ID,
};
pub use registry::{
    EventInfo, EventKind, EventRegistry, LUNAR_EVENTS, LUNAR_EVENT_COUNT, RAW_NETWORK, TICK_MARKER,
};
pub use stream::{McprRecord, McprRecords, RewindRecord, RewindRecords, StreamRecord};
pub use world::{
    NearbyEntity, PlayerView, ReplayWorld, ScoreRow, ScoreboardView, SidebarView, TeamView,
    MAX_WORLD_PACKETS, NEAREST_LIMIT,
};
pub use writer::ReplayDocument;
