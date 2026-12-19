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

## 1.8.9 wire facts

- Frame = varint length prefix, then (with compression) uncompressed length (0 = uncompressed)
  and a deflated payload. VarInt is at most 5 bytes; reject overlong input.
- State machine: handshake -> status or login -> play.
- Plugin channels: `REGISTER` (NUL-separated channel names, no trailing NUL), `MC|Brand`,
  `lunar:apollo`, `apollo:json`, `lunarclient:pm`. Vanilla 1.8.9 has no REGISTER path of its
  own - a client that needs one must send `C17PacketCustomPayload("REGISTER", ...)` itself.
- Login success UUID: online from the session server, offline from the MD5 of
  `OfflinePlayer:<name>` (version 3 UUID). 1.8.9 expects the dashed lowercase form.

## Rules

- Captures contain chat, names and UUIDs, and may contain session material: keep them in
  `%TEMP%`, never commit them, never replay one that carries a real token.
- Bounded reads: check a length prefix against the cap before allocating.
- One mock server per port; unique `-OutDir` per agent.
- A capture is evidence; a guess about a packet is not. Cite direction, state and packet id.
- If a capture cannot be produced, record `no-data` and the command that would produce it -
  never invent the packet contents.
