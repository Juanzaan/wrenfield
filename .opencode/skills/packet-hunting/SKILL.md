---
name: packet-hunting
description: Capture, inspect, replay and fake Minecraft 1.8.9 traffic with the ojbs-proto CLI, ojbs-replay and the Apollo/mock servers. Use when debugging a packet, plugin channel, handshake, compression or replay, converting OJBSPCAP captures, or reproducing a server interaction deterministically.
---

# Packet hunting (1.8.9 traffic)

Three tools already in the tree: `ojbs-proto` (wire layer + mock server), `ojbs-replay`
(ReplayMod `.mcpr` / Lunar Rewind `.rewind` IO and capture conversion), and
`ojbs-apollo-mock` (Apollo scenario server). The agent's replay recorder
(`crates/ojbs-agent/src/replay_recording.rs`) writes live traffic.

## ojbs-proto

```powershell
cargo run -p ojbs-proto -- status <host>[:port] [--json] [--timeout 5]
cargo run -p ojbs-proto -- capture <capture> [--json]
cargo run -p ojbs-proto -- replay <capture> [--to <file>]
cargo run -p ojbs-proto -- import <raw-log> [--out <capture>]
cargo run -p ojbs-proto -- mock-server --port 25599 --motd "test" --chat "hello" --apollo-fixture waypoint/display
```

- **Capture format `OJBSPCAP`:** magic, `u16` version, then records of
  `direction u8 | state u8 | timestamp u64 LE millis | length u32 LE | raw packet`
  (varint packet id + payload). A raw log is uncompressed length-prefixed frames; `import`
  detects handshake/status/login/play from the traffic itself.
- `MAX_CAPTURE_BYTES` is enforced on file metadata *before* allocating - keep that shape in
  any new reader.
- `capture --json` prints one document per record with a typed/unknown/malformed summary.
- `mock-server` speaks real 1.8.9 framing: offline mode by default, `--online` performs the
  real encryption handshake (server RSA test keypair, AES/CFB8 shared secret, Mojang session
  `joinServer` check), compression at `--compression-threshold` (default 256, negative keeps
  the packet and disables compression, `--no-compression` omits it), keep-alives, scripted
  chat and Apollo pushes. `--apollo-fixture` names: `waypoint/display`, `team/update`,
  `title/display`, `hologram/display`.
- `--port 0` picks a free port - use it when several agents run at once.

## ojbs-replay

```powershell
cargo run -p ojbs-replay -- info <file> [--json]
cargo run -p ojbs-replay -- convert <in.mcpr|dir> <out>
cargo run -p ojbs-replay -- dump <file> [--packets] [--snapshots] [--limit N] [--all] [--json]
cargo run -p ojbs-replay -- play <file> --dry-run [--speed N] [--from MS] [--to MS]
cargo run -p ojbs-replay -- from-capture <capture> <out.rewind|out.mcpr> [--server S] [--user U]
```

- `.mcpr` is ReplayMod, `.rewind` is Lunar Rewind; the output extension picks the container.
- Capture timestamps are millis since an arbitrary epoch; the first record becomes timeline
  zero. An empty capture is refused.
- Each capture record becomes one `recording.tmcpr` record (`.mcpr`) or a group-0
  `RawNetwork` event plus interleaved `TickMarker`s (`.rewind`).

## The debug loop

1. **Reproduce against the mock first** - deterministic, no account, no network:
   `mock-server` with the exact chat line or Apollo fixture.
2. **Capture** the live traffic: `ojbs-proto capture` for an OJBSPCAP file, or the agent's
   `replay=<file.mcpr|.rewind>[,limit=N][,snapshot=S]` option for a game session.
3. **Inspect:** `capture --json` for the summary, `ojbs-replay dump --packets` for the
   ordered timeline, `info` for container metadata.
4. **Replay:** `ojbs-proto replay` re-emits the stream and asserts the round trip;
   `ojbs-replay play --dry-run` walks the timeline with no game.
5. **Hand it to a human:** `from-capture` to `.mcpr` and open it in ReplayMod.

## 1.8.9 wire facts (`research/118`)

- Client pipeline, head -> tail: `timeout -> decrypt -> splitter -> decompress ->
  decoder -> encrypt -> prepender -> compress -> encoder -> packet_handler`.
  Encryption sits outside compression and framing; you cannot parse lengths from a
  raw dump of an encrypted session without the shared secret.
- Frame = varint length prefix, then (with compression) the uncompressed length
  (0 = plain) and a deflated payload. VarInt is at most 5 bytes; reject overlong input.
  The outer length is a 3-byte varint at most (2,097,151); the decompressed frame is
  capped at 2,097,152.
- Compression threshold is negotiated at runtime (login `S03`, play `S46`) - never
  assume 256. Vanilla's decoder rejects a *declared* length below the threshold, but
  accepts a plain body above it; our `FrameCodec` is stricter and rejects both, so a
  capture from a lenient implementation may fail ours.
- State machine: handshake -> status or login -> play. Play has 74 clientbound and
  26 serverbound packet ids in 1.8.9, matching `crates/ojbs-proto`.
- Plugin channels: `REGISTER` (NUL-separated channel names, no trailing NUL), `MC|Brand`,
  `lunar:apollo`, `apollo:json`, `lunarclient:pm`. Plugin ids are `S3F 0x3F` inbound and
  `C17 0x17` outbound; payload caps are 1,048,576 and 32,767 bytes, channel read cap 20
  chars. Vanilla 1.8.9 has no REGISTER path of its own - a client that needs one must
  send `C17PacketCustomPayload("REGISTER", ...)` itself.
- Login success UUID: online from the session server, offline from the MD5 of
  `OfflinePlayer:<name>` (version 3 UUID). 1.8.9 expects the dashed lowercase form.

### Chunk sections (`crates/ojbs-proto/src/world.rs`, commit `296cd28`)

- A 1.8.9 `ChunkData` column is 16 sections (`SECTIONS_PER_CHUNK`, world height 256).
- Two layouts decode. **Legacy**, the fixed 1.8.9 wire shape: per section 4096 block
  shorts, then metadata nibbles, then light nibbles. **Paletted**: per section
  bits-per-block, palette, packed longs, then the light flag and nibbles.
- `SectionFormat::Auto` (default) selects legacy only when the payload length matches
  the exact legacy size, and paletted otherwise; force `Legacy` / `Palette` when trailing
  bytes make the two ambiguous.
- `WorldConfig` caps: 256 palette entries per section, 65,536 light bytes per column
  (16 sections x both nibble arrays), 4,194,304 stored full-section blocks across all
  chunks (64 full columns), 65,536 sparse non-air entries per chunk, 1,024 chunks, 4,096
  entities, 32 effects. `store_full_sections` defaults false: only the sparse non-air map
  and per-section counts are kept.
- Fail closed: a malformed chunk, invalid block state, non-finite coordinate or cap
  breach refuses the packet and leaves the world state unchanged.
- Tests: `cargo test -p ojbs-proto --test world_sections --offline`.

### Legacy Lunar plugin-channel ids (pre-Apollo)

Corroborated by the 2021 `lunar.js` protodef gist (`research/138`) and
`Solar-Tweaks/minecraft-protocol-lunarclient` (`research/139`): voice 0-2 and 16-19,
cooldown 3, hologram 4-6, nametag override/update 7-8, notification 9, server rule 10,
server update 11, staff mods 12, teammates 13, title 14, update world 15, world border
20-22 and 29-30, waypoint add/remove 23-24, ghost 25, emote broadcast 26, boss bar 28,
mod settings 31. Apollo replaces this channel; the ids remain useful for old captures.

## Where to hook

| Point | What you see | Use for |
|---|---|---|
| `en#decode(ctx, ByteBuf, List)` head | exact inbound frame: varint id at `readerIndex`, body to `writerIndex`, state from `ek.c` | raw/forensic capture |
| `eo#a(ctx, ff, ByteBuf)` head/return | exact outbound bytes pre-compression | raw outbound capture |
| `bcy#a(Lgg;)V` head | typed inbound `S3FPacketCustomPayload` | Apollo/plugin work |
| `bcy#a(Lff;)V` head | every outbound packet (filter runtime class `im`) | REGISTER/Apollo injection |
| `ek#a(ctx, ff)` head | deserialized whole packet | agent `replay=` recording and the `state=` world tracker |
| `ek#a(I)V` | compression threshold changes | diagnostics |

Avoid `splitter`/`prepender`: no packet id, and they run before/after compression.
At `en.decode` use `getByte`/`getBytes`, never `read*` - the decoder still needs the frame.

## World tracker from the packet stream (`crates/ojbs-agent/src/state_writer.rs`, b715bbc)

`state=<file>` arms the same inbound whole-packet breakpoint as `replay=`, feeds
each play packet through a bounded channel to a tracker thread, and merges the
bounded summary into the `state=` JSON.

- Decode with the typed decoder: `ojbs_proto::play::ClientboundPacket::decode(id, body)`,
  fold with `WorldState::apply(&packet)`. Ceilings are `WorldConfig`'s - `default_world_config()`
  keeps the library defaults but tightens `max_chunks` 512 / `max_blocks_per_chunk` 8192
  and leaves `store_full_sections: false` (the tracker shares the game heap).
- Three counters, never one: applied / refused (cap or invalid value) / malformed
  (decode error). A malformed body or a refused packet leaves the world unchanged.
- Summary is a fixed projection: 8 nearest entities (distance to player, rounded 2dp,
  ties by id), 15 sidebar rows (display slot 1; score desc, then entry), 64 team rows,
  32-char names. Publish is gated at 50 ms; the tick hook snapshots at 10 Hz.
- Position cross-check: tracker position from packets vs. the direct JNI reads,
  per-axis max delta, agree within 8.0 blocks (a teleport or desync is larger). `known`
  (Join Game seen) and `position_seen` (absolute position applied) say why a delta is
  not compared - never report a delta against the origin.
- The merged JSON is `GameState` plus tracker keys at top level: `GameState` is
  `#[serde(default)]` and ignores unknown fields, so the HUD reads the same file.
- Atomic save: temp sibling + rename; on Windows the HUD may hold the destination
  open, so a failed rename removes the destination and retries once.
- Team marker row format, shared with `OjbsWorld.setTeamMarkers` and
  `render::team_marker_row`: `uuid|name|x|y|z|health|maxHealth|colorArgb|dimension`.
  Filled from scoreboard teams x player list (name -> uuid) x spawned player entity
  (position), skipped when any part is missing, coords must be finite and |v| <= 3e7,
  colour is the 1.8.9 chat colour id 0..15 as opaque ARGB (white for none/unknown),
  health clamped to [0, 20].
- Teardown: `Stop` job flushes the final summary, acks, and the worker joins with a
  2 s timeout - a stalled tracker never blocks VM death.

Tests: `cargo test -p ojbs-agent` (packet sequence -> snapshot, caps, malformed
bodies never panic, marker formatting).

## Minimap and waypoints over `WorldState` (`crates/ojbs-proto/src/minimap.rs`, ceab8ac)

A pure data layer on top of the tracker's world - no rendering, no packets. Use it for any
map/dot/waypoint HUD or tool instead of walking chunks by hand.

- `MinimapData::from_world(&WorldState, radius_chunks, scale)` (or `from_world_rotated`,
  `from_world_with(MinimapConfig)`, `from_world_with_colors`) samples the loaded chunk
  columns around the player into one RGBA pixel per block: the highest non-air block's
  colour shaded by its height (`height_shade(y)`). `rotated()` turns the view so the
  player's yaw points up.
- Caps are constants, not config: `MAX_RADIUS_CHUNKS` 16, `MAX_SCALE` 4 (pixels per block),
  `MAX_RASTER_DIM` 512, `MAX_ENTITY_DOTS` 512, `MAX_COLOR_TABLE_ENTRIES` 256,
  `MAX_WAYPOINTS` 256. `MinimapConfig::new` clamps to them.
- Fail closed: a missing chunk, an out-of-range column or a block the tracker did not
  retain draws `TRANSPARENT` (`rgba(0,0,0,0)`). An unknown block id gets
  `UNKNOWN_BLOCK_COLOR`, a fully air column `AIR_COLOR`. Never guess terrain.
- Entity dots come from `WorldState` entities with `MinimapDotKind::from_entity_kind`:
  player white, mob red, item/XP yellow, other grey. Lookup by id with `dot_for`.
- `MinimapPixel` carries the colour plus what produced it; `pixel_at(x, y)` is
  bounds-checked and `known_pixels()` counts non-transparent ones.

Waypoint projection (`Waypoint` = name, x/y/z, colour, dimension):

- `bearing_from`: compass degrees, **0 north (-Z), 90 east (+X)**, 180 south, 270 west.
  `relative_bearing_from(origin, yaw)` subtracts the facing: 0 ahead, 90 right, 180
  behind. Minecraft yaw 0 faces +Z, so heading is `(yaw + 180) mod 360`.
- Distances are 3D (`distance_from`) or XZ (`horizontal_distance_from`); non-finite input
  returns `f64::INFINITY`, never NaN.
- `is_visible(origin, player_dimension, render_distance)`: same dimension **and** XZ
  distance <= render distance; a non-finite or negative render distance is false.
- `screen_direction_from` is a unit vector (x right, y down), `None` at the origin;
  `edge_position_from(origin, yaw, w, h)` walks that ray to the raster edge, clamped
  inside bounds, `None` on zero dimensions.
- `sorted_waypoints(...)` projects all of them, orders visible-first then nearest-first
  (ties by name), and truncates to `MAX_WAYPOINTS`.

Tests: `cargo test -p ojbs-proto --test minimap --offline`.

## Capture caps

`OJBSPCAP` (`crates/ojbs-proto/src/capture.rs`): 64 MiB file, 1,048,576 records, one
packet at 2 MiB. Check a length against the cap before allocating. For converting a
capture into a replay, see `replay-craft`.

## Rules

- Captures contain chat, names and UUIDs, and may contain session material: keep them in
  `%TEMP%`, never commit them, never replay one that carries a real token.
- Bounded reads: check a length prefix against the cap before allocating.
- One mock server per port; unique `-OutDir` per agent.
- A capture is evidence; a guess about a packet is not. Cite direction, state and packet id.
- If a capture cannot be produced, record `no-data` and the command that would produce it -
  never invent the packet contents.
