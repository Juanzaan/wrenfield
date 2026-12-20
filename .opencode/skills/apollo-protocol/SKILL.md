---
name: apollo-protocol
description: Work on Lunar's Apollo plugin protocol - channels, Any envelopes, module codecs, handshake, mock server and agent module state. Use when adding or fixing an Apollo message family, fixture, scenario or REGISTER/PlayerHandshake behaviour.
---

# Apollo protocol

Apollo is Lunar's server -> client plugin-message protocol. One binary channel carries a
`google.protobuf.Any` per message; a JSON mirror channel carries the same messages with an
`@type` envelope.

## Channels and envelope

| Channel | Payload |
|---|---|
| `lunar:apollo` | binary `google.protobuf.Any` |
| `apollo:json` | JSON object with `@type` and optional `request_id` |
| `lunarclient:pm` | legacy pre-Apollo Lunar channel; registered but not decoded |
| `badlion:timers`, `transfer:channel` | registered in `REGISTER`, carry no Apollo payload |
| `REGISTER` | vanilla channel-list exchange, NUL-separated names |

`Any` is field 1 `type_url` (string) + field 2 `value` (bytes). The type URL is
`type.googleapis.com/<full.proto.name>`; the prefix is `TYPE_URL_PREFIX` in
`crates/ojbs-core/src/apollo.rs`. Bounds: 1 MiB per message (`MAX_MESSAGE_BYTES`), nesting
depth 32 (`MAX_DEPTH`), 16,384 items per repeated field/map (`MAX_REPEATED_ITEMS`). Unknown
fields are skipped; unknown types decode to `Unsupported`, never an error.

There are **38 module families** (`lunarclient.apollo.<family>.v1.<Message>`), one codec
file per family under `crates/ojbs-core/src/apollo/`. The agent keeps bounded typed state
for most of them and a one-line last-event summary for every family, so a message is never
dropped just because it has no typed view.

## Schema freshness (`research/auto-intel-20261219-1922-apollo-protocol-schemas.md`)

- The public BSR module `buf.build/lunarclient/apollo` `main` archive is 29,634 bytes / 60
  `.proto` files, and all 60 SHA-256 match `research/apollo/protos`. `apollo-protos` Maven is
  still 0.2.10.
- Schema shape: 38 families, 215 messages, 22 enums, 12 oneofs, 0 services/RPCs - Apollo is
  plugin-channel messages only.
- Seven families have no docs page (`button`, `common`, `configurable`, `evnt`, `hud`,
  `pingmarker`, `player`); the proto is their only public contract.
- `ApolloAnyMessage` has a top-level arm for all 38 families plus `Unsupported`. The remaining
  work is behaviour (JSON decoders/encode, sticky format, REGISTER intersection, handshake
  reset, the 32,767 cap, roundtrip replies, enrichment emission), not schema discovery.

## Waypoint module (`research/auto-intel-20261219-2213-cosmetics-emotes-waypoints-chat`)

- JSON envelope: `@type: type.googleapis.com/lunarclient.apollo.waypoint.v1.DisplayWaypointMessage`
  with `name`, `location{world,x,y,z}`, `color{color}`, `prevent_removal`, `hidden` and an optional
  `style`.
- `style` (`WaypointTextStyle`): `showText`, `onlyShowTextWhenLookingNear`, `showIcons`,
  `textIconScale` (0.1-3.0), `labelScale` (0.1-2.0). Per-waypoint overrides also include
  `showBeam`, `highlightBlock`, `highlightBlockLineWidth` (1.5-7.5; 0 falls back to the player's
  own setting), `preventRemoval` and `hidden`.
- Module options: `SERVER_HANDLES_WAYPOINTS` (default false), `DEFAULT_WAYPOINTS` (list).
- Legacy channel shapes before Apollo: packet 23
  `waypoint_add(name, world UUID, color, x, y, z, forced, visible)`, 24
  `waypoint_remove(name, world UUID)`, 26 `emote_broadcast(UUID, emoteId)`.

## Official ecosystem (from `research/105`)

- `LunarClient/Apollo` is MIT, release **v1.3.0** (2026-10-14), 1,328 tree entries, 5 platform
  modules (bukkit, bungee, folia, minestom, velocity), 99 mod docs and 35 module docs.
- Maven: `repo.lunarclient.dev`, `repo.lunarclient.com` and the Google Artifact Registry
  origin `us-central1-maven.pkg.dev/mw-lunarclient-maven-repo/public` serve byte-identical
  metadata (`research/140`). Live: `apollo-api`, `apollo-common`, `apollo-minestom`,
  `apollo-extra-adventure4` at 1.3.0, `apollo-protos` 0.2.10 (2026-12-16),
  `bukkitapi-nethandler` 1.0, `org.cadixdev:mercury` 0.1.2+lunar. Documented but 404:
  `BukkitImpl`, `bukkitapi`, `org.spongepowered:mixin`, `particleman`, `geckolib3:core`;
  platform plugins are GitHub-release jars, not Maven artifacts.
- Maven Central has nothing from Moonsworth or Lunar; every JitPack Apollo build is
  `Error`. Modrinth Maven `maven.modrinth:ol8HLQDL` mirrors Apollo when GitHub is
  rate-limited.
- Only `HeightLimitModule`, `InventoryModule` and `PacketEnrichmentModule` register disabled by
  default; every other module is `ENABLE_OPTION_ON`.
- Plugin authors listen for `ApolloRegisterPlayerEvent` / `ApolloPlayerHandshakeEvent`; never
  send Apollo data on `PlayerJoinEvent` - wait for registration.
- `cosmetic` and `modstatus` are private modules (docs exist, access needs Lunar approval).
- Real servers use a small set: staffmod, nametag, notification, team, waypoint, transfer dominate.
- `CrystallicDev/Artemis` is the only public full client-side 1.8.9 Apollo implementation; its
  handled `type.googleapis.com/...` strings are a render checklist for us.

## Independent implementations (`research/141`, `142`)

- `afterlike/Moonlight` (Codeberg, GPL-3.0): a Forge 1.8.9 client-side Apollo implementation -
  handshake, five-channel `REGISTER`, `mod_status` from real Lunar option keys, and the Lunar
  websocket login/heartbeat. Take facts and shapes, never code.
- `earthsworth/lunar-api` (Codeberg, AGPL-3.0): a third-party Lunar backend useful as a local
  test oracle. It documents the four upstream `serviceOverride*` hooks
  (`Authenticator`, `AssetServer`, `Api`, `Styngr`); our six are a superset.
- Websocket timing is **unresolved**: Moonlight reads 60 s heartbeat and 2 s -> 30 s backoff;
  our `reconnect.rs` uses 30 s and 15 s -> 120 s (from `research/66`). A live measurement
  decides it - do not silently change either side.

## Handshake (REGISTER intersection)

1. On join, on the outbound `MC|Brand` packet (once per join), the agent injects
   `REGISTER` with `lunar:apollo\0apollo:json\0lunarclient:pm\0badlion:timers\0transfer:channel`
   (NUL-separated, no trailing NUL; 71-byte payload). Only the first three trigger the
   handshake (`HANDSHAKE_TRIGGER_CHANNELS`); the last two are registered but do not. A
   server `REGISTER` naming a trigger channel runs the same path once per join.
   `register=off` disables it; the latch resets each join.
2. `REGISTER` is an intersection exchange: each side names the channels it supports and
   only the overlap is used. The agent's reply intersection considers `KNOWN_CHANNELS`
   (the same five).
3. The agent then sends `Any.pack(PlayerHandshakeMessage)` on `lunar:apollo`, byte-identical
   to Lunar's protobuf output:
   - type `lunarclient.apollo.player.v1.PlayerHandshakeMessage`
   - field 1 `MinecraftVersion { string enum = 1; }` = **`v1_8`**, not `v1_8_9`
     (Moonlight `ApolloHandler.java:79`, a Genesis log `v1_8 (parsed from 1.8)`, and zero
     `v1_8_9` literals in the installed `lunar.jar`; `research/142`). `ojbs-core`'s
     `apollo/player.rs` now carries the honest value -
     `MINECRAFT_VERSION_1_8_9 = "v1_8"` plus a `MINECRAFT_VERSION_1_8` alias - though the
     constructor is still named `MinecraftVersion::v1_8_9()`.
   - field 2 `LunarClientVersion { git_branch = 1; git_commit = 2; semver = 3; }`
   - field 4 `EmbeddedCheckoutSupport` varint = **`2`** (`WINDOW`), not `0`
     (`handshake.proto:40-48`, `ApolloHandler.java:85-86`).
   - field 5 `mod_status map<string, Value>`: encoded by
     `player_handshake_value_with_mod_status` / `player_handshake_any_with_mod_status`
     (`write_mod_status`). Keys are Lunar's dotted option keys (`cooldowns.enabled`,
     `hitbox.player-line-color`, `chat.chat-height`, ...); the full grouped list is
     `research/142` §2(c). Values are booleans, numbers, or hex colour strings.

Lunar's own flow (`research/118` §5.3-5.5, from prior Lunar jar reads in `research/37`):

- Lunar sends no `REGISTER` of its own until the server sends one. On a server
  `REGISTER` it replies with the intersection of its desired channels
  (`lunar:apollo`, `apollo:json`) and the server's list, adding `lunarclient:pm`
  only when the server listed it (or the client's legacy channel name if listed).
  A server that advertises nothing gets no reply.
- The inbound Apollo channel selects the outbound format for the session: a
  message arriving on `apollo:json` makes the client answer in JSON (sticky flag),
  otherwise `lunar:apollo` binary `Any`.
- The handshake is gated once per join generation (`PlayerHandshakeMessage` only
  after the server named one of the Apollo/legacy channels, never twice in one
  join).
- Our `MC|Brand` path sends a fixed 71-byte `REGISTER` list instead of waiting for
  the server; `research/37` recommends making it server-list-driven like Lunar's.
  The server-`REGISTER` reply path already intersects.

The mock's `handshake.json` scenario asserts the full flow:
`expect_client_register` -> `expect_reply REGISTER` -> `player handshakes=1` -> first push
over the intersection.

### 1.8.9 plugin-message limits (`research/118`)

- `S3F` clientbound = id `0x3F` (63), payload cap **1,048,576** bytes.
- `C17` serverbound = id `0x17` (23), payload cap **32,767** bytes.
- Channel name is read with a **20-character** cap; a channel string write allows
  32,767 bytes.
- An Apollo `Any` we send must fit `C17` (32,767) in vanilla 1.8.9; inbound `S3F`
  allows 1 MiB, which is what `MAX_MESSAGE_BYTES` matches.
- Vanilla 1.8.9 has no `REGISTER` handler at all - the client sends it.

Mock login details (`crates/ojbs-proto/src/mock.rs`): offline mode accepts any valid encryption
response; `--online` performs the real 1.8.9 handshake - server RSA test keypair, AES/CFB8
decryption of the shared secret, Mojang session-server `joinServer` hash check (Java
`BigInteger` digest signing, byte-exact). Compression is wired (`Set Compression` at the
configured threshold, default 256; negative keeps the packet and disables compression). Use
`--port 0` for parallel runs.

## Where things live

| Path | What |
|---|---|
| `crates/ojbs-core/src/apollo.rs` | `Reader`/`put_*` primitives, `ApolloAnyMessage`, `ApolloModuleMessage`, `decode_any_ext` / `encode_any_ext`, `type_name`, `summary` |
| `crates/ojbs-core/src/apollo/<family>.rs` | per-family TYPE constants, message enums, structs, `decode_*` / `encode_*` |
| `crates/ojbs-core/src/apollo/wire.rs` | fixed64/double, packed repeated scalars, bounded collection helpers |
| `crates/ojbs-core/src/apollo/fixture_tests.rs` | official `research/apollo/fixtures.json` fixtures + round trips + malformed input |
| `crates/ojbs-agent/src/apollo_client.rs` | REGISTER, `PlayerHandshakeMessage`, `apollo:json` decoder, channel caps |
| `crates/ojbs-agent/src/apollo_modules.rs` | bounded module state, expiry deadlines, caps, JSON snapshot, render push |
| `crates/ojbs-apollo-mock/` | mock server (`src/`), `fixtures/<family>/*.bin|*.json` + `fixtures/cases.json` (input) and `fixtures/index.json` (generated manifest), `scenarios/*.json` (see `apollo-fixtures`) |
| `research/data/lunar-protocol-protos/` | 180 harvested `.proto` files + `SOURCE.txt` |
| `research/apollo/protos/`, `research/apollo/fixtures.json` | vendored BSR schemas and official fixtures |
| `research/93-lunar-protocol-proto-inventory.md` | parsed proto inventory and delta vs our codecs |

## Add a codec

1. **Proto.** Find the message in `research/data/lunar-protocol-protos/` (or
   `research/apollo/protos/`). Note every field number, wire type, and whether it repeats,
   is a map, a oneof, or a nested message.
2. **Module file.** Add `crates/ojbs-core/src/apollo/<family>.rs`:
   - `pub const <NAME>_TYPE: &str = "lunarclient.apollo.<family>.v1.<Message>";`
   - a message enum (`<Family>Message`) and structs with
     `#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]` and
     `#[serde(default, rename_all = "camelCase")]`;
   - `decode_*` using `Reader`, `expect_wire`, `wire::read_message`/`guard_len` and the
     `put_*` helpers; skip unknown fields with `r.skip(wire)?`; reject wrong wire types;
   - `encode_*` omitting proto3 defaults.
3. **Dispatch.** Re-export from `apollo.rs`; add the variant to `ApolloAnyMessage` (and
   `ApolloModuleMessage` if it has a module aggregate), then wire `type_name`, `summary`,
   `decode_any_ext` and `encode_any_ext` match arms.
4. **Agent state.** In `apollo_modules.rs` apply the message to a capped collection with an
   expiry deadline where the proto carries a duration; add its `MAX_*` cap; mirror any
   `OjbsWorld`/`OjbsHelper` cap in the Java helper. Every family still lands in
   `last_events`.
5. **Fixtures.** Add the case to `crates/ojbs-apollo-mock/fixtures/cases.json` and
   regenerate (`cargo run -p ojbs-apollo-mock --example gen_fixtures`); `index.json`
   is generated, never edited. Encode from the proto catalog, not from your decoder,
   so the fixture is independent evidence. See `apollo-fixtures`.
6. **Tests.** `fixture_tests.rs` round trip (`decode -> encode -> exact bytes`), malformed
   and truncated inputs, cap behaviour. Add a scenario step in
   `crates/ojbs-apollo-mock/scenarios/` when the flow is stateful.
7. **Run:** `cargo test -p ojbs-core -p ojbs-apollo-mock -p ojbs-agent`.

## Mock server

```powershell
cargo test -p ojbs-apollo-mock
cargo run -p ojbs-apollo-mock -- --list-families
cargo run -p ojbs-apollo-mock -- --bind 127.0.0.1:25565 --scenario crates\ojbs-apollo-mock\scenarios\team_update.json
cargo run -p ojbs-apollo-mock -- run crates\ojbs-apollo-mock\scenarios --agent in-process --verbose
```

- Serve mode speaks framed 1.8.9 play packets carrying `0x17` plugin messages, sends its
  server `REGISTER`, intersects the client's, then pushes the scenario over the overlap.
- `run` replays scenario files and asserts each step. Steps: `expect_client_register`,
  `send_fixture`, `send_raw`, `expect_agent_state`, `sleep_ms`, `expect_reply`,
  `disconnect`, `reconnect`. Probes: count/present/last_type/last_summary per module plus
  family-specific fields (see `run --help`).
- `--agent <dll>` is accepted but not driven; in-process decoding is what asserts.
- The test suite includes a deterministic fuzz pass (16,196 bounded binary/JSON/frame cases
  across all 38 families) - run `cargo test -p ojbs-apollo-mock --offline` before touching a
  decoder, and add a case there when you add one to `fixture_tests.rs`.

## Render wiring status (agent helper)

Latest verified round (`research/14`, `emit` calls in `crates/ojbs-agent`): nametag and limb-mask
callbacks arm, armour layer masks are per-slot, marker icon alpha is honoured, and TNT,
height-limit, vignette, fire and sheep overrides match Lunar. Glow and model flip are blocked
on model-render hooks that Lunar has and our helper does not - record them as blocked, never
fake them.

## Rules

- Bounded always: check length before allocating, cap repeated items, cap nesting.
- Fail closed: a bad frame is refused, never half-applied; original state stays.
- Wire constants mirrored on both sides (agent and mock); no magic values in handlers.
- Fixtures are byte-exact evidence. Never regenerate a fixture from the code under test.
- Proto names are the identity: `type.googleapis.com/` + the exact full message name.
- Do not paste Lunar code; record field numbers, constants and behaviour.
