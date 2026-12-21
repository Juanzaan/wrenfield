---
name: replay-craft
description: Record and replay Minecraft 1.8.9 sessions - the agent replay= option, .mcpr (ReplayMod) and .rewind (Lunar Rewind) containers, the ojbs-replay CLI, OJBSPCAP capture conversion, tick markers and snapshots. Use when recording a session, converting a capture, inspecting a replay, seeking keyframes, or adding a replay field or command.
---

# Replay craft

Two halves: the **agent** records live traffic into a replay container; the
**`ojbs-replay` crate** reads, converts, dumps and plays both containers offline.

| Piece | Where |
|---|---|
| live recorder | `crates/ojbs-agent/src/replay_recording.rs` (JNI hooks feed it) |
| containers, playback, capture bridge | `crates/ojbs-replay/src/` (`lib.rs` maps every module) |
| CLI | `crates/ojbs-replay/src/cli.rs` |
| packet capture format | `crates/ojbs-proto/src/capture.rs` (`OJBSPCAP`) |

## The agent option

```
replay=<file.mcpr|file.rewind>[,limit=<records>][,snapshot=<seconds>]
```

- The extension picks the container. `.mcpr` = upstream ReplayMod, `.rewind` =
  Lunar Rewind. Anything else is rejected (`UnknownFormat`).
- `limit` caps records for the session (default `DEFAULT_RECORD_LIMIT` =
  1,000,000); reaching it stops the recording.
- `snapshot` is the keyframe cadence in seconds (default 30 s,
  `DEFAULT_SNAPSHOT_INTERVAL_MS`). In `.rewind` a keyframe is a snapshot stream
  holding the prefix of the main stream; `.mcpr` has no snapshot streams, so the
  cadence is a `KEYFRAME` marker instead.
- Unknown `key=value` fields are ignored so a newer launcher can pass options an
  older agent does not know; a malformed field is reported, never guessed.
- `replay=` arms the tick hook automatically; hooks only enqueue, one writer
  thread owns the file. World join starts, tick drives snapshots and the ring
  flush, world leave calls `stop_detached` (the game thread never waits on IO),
  VM death/unload calls `stop` and waits for the atomic write.

Bounds: ring 4,096 records / 64 MiB (`DEFAULT_RING_CAPACITY`, `MAX_RING_BYTES`),
one record 2 MiB (`MAX_RECORD_BYTES`), 256 snapshot streams, 256 MiB of snapshot
data, writer queue 64, 5 s flush timeout. When the ring is full the incoming
record is dropped and a `DROPPED` marker (in-band `TickMarker` for `.rewind`) is
written.

## Wire mapping

- `.rewind`: every packet is a group-0 `RawNetwork` event (`varint mc_id,
  byte[] data, direction, state`), built by `ojbs_replay::loader::encode_raw_network`.
  The 50-entry Lunar event registry has `TickMarker = 0`, `RawNetwork = 1`.
- `.mcpr`: the record is the Minecraft packet id and body verbatim
  (`recording.tmcpr`: `int32 time, int32 length, varint id + body`). That
  container carries no direction or state per record, so both are dropped.
- `.rewind` container: `metadata.json` (`Rewind2`), `packets.dat`,
  `snapshots/<id>/packets.dat`, `packs/`; records are VarInt-length-prefixed,
  zlib/zstd/lz4 compressed, with a 2-byte trailing seek record.
- `.mcpr` container: `metaData.json` (`MCPR` v14), `recording.tmcpr`,
  `markers.json`, `mods.json`, `resourcepack/` (ignored), `thumb.jpg`
  (passthrough).

Compression: zlib (and the "raw when not a zlib stream" case) always; LZ4 behind
`--features lz4`; ZSTD needs an external decoder and returns
`CompressionUnavailable` with the next step, never a guess.

## Capture bridge (OJBSPCAP -> replay)

```powershell
cargo run -p ojbs-proto -- capture <capture.ojbspcap> --json     # inspect
cargo run -p ojbs-replay -- from-capture <capture> out.rewind --server astralmc.cc --user killywilly
cargo run -p ojbs-replay -- from-capture <capture> out.mcpr
```

`OJBSPCAP` = magic `OJBSPCAP`, `u16` version 1, then records
`direction u8 | state u8 | timestamp u64 LE ms | length u32 LE | raw packet`.
Capture timestamps are milliseconds since an arbitrary epoch, so the first
record becomes timeline zero. An empty capture is refused. Each record becomes a
`.mcpr` record or a `.rewind` `RawNetwork` event, with `TickMarker`s interleaved
from the timestamps by the Rewind stream encoder.

Capture caps (`crates/ojbs-proto/src/capture.rs`): 64 MiB file, 1,048,576
records, one packet at `MAX_PACKET_SIZE` (2 MiB). Check the length against the
cap before allocating.

## CLI

```powershell
cargo run -p ojbs-replay -- info <file> [--json]
cargo run -p ojbs-replay -- convert <in.mcpr|dir> <out> [--json]
cargo run -p ojbs-replay -- dump <file> [--packets] [--snapshots] [--limit N] [--all] [--json]
cargo run -p ojbs-replay -- snapshots <file> [--json]
cargo run -p ojbs-replay -- play <file> --dry-run [--speed N] [--from MS] [--to MS] [--limit N] [--all] [--json]
cargo run -p ojbs-replay -- from-capture <capture> <out.rewind|out.mcpr> [--server S] [--user U]
cargo run -p ojbs-replay -- analyze <file> [--at MS]... [--json]
```

- `info`: container format, metadata, record/marker/snapshot counts, thumbnail,
  mods, compression.
- `convert`: `.mcpr` <-> `.rewind` through MC packets; the output extension picks
  the target. Reports markers, snapshots, packs and skipped Lunar events.
- `dump`: packet records (default) or snapshot streams. `DEFAULT_DUMP_LIMIT = 200`.
- `play --dry-run`: walks the timeline with no game attached. There is no game
  sink, so `play` without `--dry-run` is a format error. `--speed` is
  0.25..=4.0 (default 1.0), `--from`/`--to` are inclusive milliseconds.
- `analyze`: feeds the clientbound play packets into the world tracker and
  prints one snapshot per requested time. `--at MS` is repeatable; without it
  the points are every keyframe, or the recording end when there are none.
  Negative times are dropped and duplicates collapsed before stepping. JSON is
  `{path, format, durationMs, packets, truncated, points}` with the camelCase
  `WorldSnapshot` documents.

## Timeline model (playback.rs)

- Media time = milliseconds on the recording; wall time = what the consumer
  waited; `speed` converts one to the other.
- Missing timestamps inherit the last known time; negative ones clamp to 0;
  records are stably sorted by time. `stats` reports each repair.
- `TickState` interpolates between the record before and after the playhead
  (`TICK_MS = 50`).
- `seek(target)` drops the playhead after the target and selects the newest
  snapshot at or before it, reporting the gap in ms to replay forward.
- `EventFilter`: `ALL`, `RAW_ONLY`, `LUNAR_ONLY`.

## World snapshots (`snapshot.rs`, commit `3e1c4f1`)

A Rewind keyframe stream (`snapshots/<id>/packets.dat`) can carry one `WorldSnapshot`
under registry id **60** (`WORLD_SNAPSHOT_ID`, event name `WorldSnapshot`). The id is
outside the documented 0-49 group-0 table, so the existing event codec carries it
verbatim.

```text
OJBSSNAP            magic, 8 bytes
version u8          1
encoding u8         1 = binary blocks, 2 = json
tag u8              1 player, 2 entities, 3 chunks, 4 scoreboard, 0 end
len varint
payload             len bytes
crc32 u32           big endian, over payload
```

JSON is the same header followed by the `WorldSnapshot` document. A malformed block is
an error, never a half-restored world. `.mcpr` has no snapshot streams; its `KEYFRAME`
markers map onto the same `SnapshotPoint`, so a seek behaves the same. `ReplaySession::seek`
restores the selected snapshot and then the gap must be replayed forward.

- `snapshots <file> [--json]` lists every keyframe point with a contents summary
  (player, entities, chunks, scoreboard); `dump --snapshots` prints the streams and
  `play --dry-run` prints the snapshot a seek would restore.
- Snapshot limits on top of the container caps: 8 MiB per block, 256 MiB decoded per
  session, 65,536 entities, 1,024 objectives, 100,000 scores, 32,767-char strings.
- Tests: `cargo test -p ojbs-replay --test snapshots --offline`.

## World tracker (`world.rs`, commit `554767f`)

`ReplayWorld` feeds the main packet stream into `ojbs_proto::world::WorldState`
and answers `step_to(ms)` with a `WorldSnapshot`; `analyze` is its CLI.

- Container normalisation: a Rewind `RawNetwork` body splits into
  `varint id, byte[] data, direction, state`; upstream `.mcpr` is already
  `varint id + payload` and defaults to clientbound play. After that one
  `Entry` enum (`Packet`, `Lunar`, `Undecodable`) - stepping never branches on
  the container.
- Stepping: records keep their media time (missing inherits the last, negative
  clamps to 0) and apply in stream order while `time <= target`. A target
  before the playhead calls `rewind()` and rebuilds from the start, so `--at`
  times can be asked in any order - a backward seek costs a full replay.
- Counters on every snapshot: `applied`; `skipped` (undecodable body, bad
  payload, tracker caps); `serverbound` and `non_play` (counted, never applied -
  the tracker models the client view); `lunar` (events with no MC packet).
- A malformed record ends collection but keeps what was read (`last_skip` has
  the reason); `from_replay` records an open failure in `stream_error` instead
  of failing. Collection stops at `MAX_WORLD_PACKETS` = 1,000,000
  (`truncated`).
- Snapshot: player view (position/yaw/pitch, health, food, saturation, xp,
  gamemode, dimension, difficulty, effect count), nearest 5 entities
  (`NEAREST_LIMIT`, sorted by distance then entity id), chunk count, every
  objective with rows highest-first (ties by entry), the sidebar objective from
  display slot 1, teams with members, and a one-line `summary`.
- Tests: `cargo test -p ojbs-replay --test world --offline` - a synthetic
  replay written through the writer, both formats, malformed and
  wrong-direction records, tracker caps, and the `analyze` CLI text and JSON.

## Limits (crates/ojbs-replay/src/limits.rs)

Archive 4 GiB, 4,096 entries, 4,000,000 records, 16 MiB metadata, 512 MiB packet
stream, 8 MiB inflated record, 4 MiB thumbnail, 64 MiB packs, 256 snapshots.
Every length from the file is checked against these before use; a malformed
record ends its iterator instead of resyncing on garbage.

## Testing

```powershell
cargo test -p ojbs-replay --offline        # crate suite (commit 554767f reports 84 tests)
cargo test -p ojbs-replay --test world --offline   # world tracker + analyze CLI
cargo test -p ojbs-agent --offline replay  # recorder tests (mock clock + sink)
```

## Pitfalls

- The outer frame length is not the uncompressed size - see `packet-hunting`.
- Capture/replay files contain chat, names, UUIDs and possibly session
  material: keep them in `%TEMP%`, never commit them, never replay one carrying
  a real token.
- `.mcpr` has no per-record direction or state; if you need them, stay in
  `.rewind` or keep the original capture. `from-capture` writes every record to
  `.mcpr` without direction, so `analyze` treats serverbound records as
  clientbound play there - use `.rewind` when the capture is mixed.
- `analyze` points should be ascending when you ask for many: a step backwards
  discards the tracker and replays from record zero.
- Never carry an inflater across a frame boundary or a thread; one zlib stream
  per record.
- A snapshot seek restores the prefix, then the gap must be replayed forward -
  do not jump straight to the target.
- Regenerate containers through the writer; hand-editing a zip entry breaks the
  seek records and metadata round trip.
