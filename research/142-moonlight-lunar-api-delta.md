# 142 — Moonlight / lunar-api delta against our Apollo client and endpoint set

**Date:** 2026-12-20. **Scope:** read-only comparison of two Codeberg reimplementations against
`crates/ojbs-agent/src/apollo_client.rs` and `crates/ojbs-accounts/src/lunar_net/endpoints.rs`.
**Writes:** this file plus those two source files. **Scratch:** `%TEMP%\swarm\moonlight\` and
`%TEMP%\swarm\lunar-api\` (source archives from `codeberg.org/<owner>/<repo>/archive/main.zip`;
nothing was built or executed).

Tags: `[LOCAL]` = read from the downloaded source in this session; `[REPO]` = our own source;
`[INFERRED]` = my deduction.

Licences: Moonlight is GPL-3.0, lunar-api is AGPL-3.0. Only facts, constants and field numbers
are taken; no code bodies are copied.

---

## 0. Headline

| # | Delta | Evidence | Action |
|---:|---|---|---|
| 1 | `MinecraftVersion.enum` is `v1_8`, not `v1_8_9` | `Moonlight ApolloHandler.java:79`; research/41 log line `v1_8 (parsed from 1.8.9)`; zero `v1_8_9` literals in installed `lunar.jar` | **patched** `MINECRAFT_VERSION` |
| 2 | `embedded_checkout_support` is `WINDOW` (2), not `UNSPECIFIED` (0) | `ApolloHandler.java:85-86`, `handshake.proto:40-48` | **patched** `EMBEDDED_CHECKOUT_SUPPORT` |
| 3 | `REGISTER` announces five channels, incl. `badlion:timers` and `transfer:channel` | `ApolloHandler.java:24-28,62-63` | **patched** `REGISTER_CHANNELS`, `KNOWN_CHANNELS`, `REGISTER_PAYLOAD` |
| 4 | The handshake trigger is only the three Apollo/legacy channels, not every registered one | `ApolloHandler.java:47-59` (handshake on connect, not per channel); our own semantics | **patched** new `HANDSHAKE_TRIGGER_CHANNELS` |
| 5 | `mod_status` (field 5) carries Lunar's real dotted option keys | `ModStatusGenerator.java:45-109` | **patched** an encoder path; key list recorded below |
| 6 | Lunar websocket: 60 s heartbeat, 2 s→30 s backoff | `WSClient.java:55-56,78,100,152-160` | documented; constants live in `reconnect.rs` (30 s, 15 s→120 s), which this ticket does not own |
| 7 | Launcher `/launch` body and ZIP range-read of `lunarBuildData.txt` | `VersionFetcher.java:27-28,71-82,129-164` | no launcher code in our crates; recorded as a gap |
| 8 | `serviceOverride*` JVM hooks | `lunar-api README.md:40-43` | ours is a superset (6 vs 4); comment cites the cross-check |
| 9 | Apollo message type URLs | Moonlight `ApolloMessageHandler.java:57-66`; lunar-api `PacketServiceImpl.kt:243` | same families already covered by `ojbs-core`; no change |

---

## 1. Sources read

Moonlight (`afterlike/Moonlight`, GPL-3.0) `[LOCAL]`:

| File | What it settles |
|---|---|
| `src/main/java/org/afterlike/moonlight/apollo/ApolloHandler.java` | channels, handshake fields, `v1_8`, checkout `WINDOW` |
| `src/main/java/org/afterlike/moonlight/apollo/ModStatusGenerator.java` | `mod_status` option keys and value types |
| `src/main/java/org/afterlike/moonlight/apollo/ApolloMessageHandler.java` | inbound Apollo message families |
| `src/main/java/org/afterlike/moonlight/peers/WSClient.java` | websocket URL, JWT handshake shape, heartbeat, backoff |
| `src/main/java/org/afterlike/moonlight/peers/auth/AuthClient.java` | authenticator URL, initiator, JWT exchange |
| `src/main/java/org/afterlike/moonlight/version/VersionFetcher.java` | `/launch` request body, jar range-read |

lunar-api (`earthsworth/lunar-api`, AGPL-3.0) `[LOCAL]`:

| File | What it settles |
|---|---|
| `src/main/resources/application.yaml` | upstream authenticator/RPC URLs |
| `README.md` | documented `serviceOverride*` hooks |
| `src/main/kotlin/.../handler/websocket/AuthorizeHandler.kt` | authenticator frame parse/wrap |
| `src/main/kotlin/.../service/impl/PacketServiceImpl.kt` | routed `@type` URLs |
| `src/main/kotlin/.../service/impl/*ServiceImpl.kt` | service names (`lunarclient.websocket.*`) |
| `docs/lc-openapi.json` | API hosts (prod/dev), heartbeat metadata |

---

## 2. Delta table

### (a) `PlayerHandshakeMessage` fields

| Field | Ours before | Moonlight | Verdict |
|---|---|---|---|
| 1 `minecraft_version{MinecraftVersion.enum}` | `v1_8_9` (`apollo_client.rs:60`) `[REPO]` | `v1_8` (`ApolloHandler.java:79`) `[LOCAL]` | theirs better evidenced → **changed to `v1_8`** |
| 2 `lunar_client_version{git_branch, git_commit, semver}` | `ojbs` / `dev` / `v0.1.0` `[REPO]` | `master` / full hash / `v<version>` (`ApolloHandler.java:80-82`) | identity values are environment-specific; ours stays (documented as our identity) |
| 3 `installed_mods` (deprecated) | not emitted `[REPO]` | not emitted `[LOCAL]` | same |
| 4 `embedded_checkout_support` | `0`, field omitted `[REPO]` | `EMBEDDED_CHECKOUT_SUPPORT_WINDOW` = 2 (`ApolloHandler.java:85-86`; enum in `handshake.proto:40-48`) | theirs better evidenced → **changed to 2** |
| 5 `mod_status map<string, Value>` (deprecated) | core codec supports it (`ojbs-core/src/apollo/player.rs:196,241,262`), agent never populated it `[REPO]` | populated per UUID with ~40 keys (`ApolloHandler.java:87-88`, `ModStatusGenerator.java:22-27`) | added `player_handshake_value_with_mod_status` / `player_handshake_any_with_mod_status` |

`PlayerHandshakeMessage` field numbers are unchanged: 1, 2, 3, 4, 5 as in
`research/apollo/protos/lunarclient/apollo/player/v1/handshake.proto:50-56`. Our core decoder
already reads field 5 as a `Value` map, so the new encoder round-trips through it.

### (b) `REGISTER` channel list and intersection

| | Ours before `[REPO]` | Moonlight `[LOCAL]` | After |
|---|---|---|---|
| announced | `lunar:apollo`, `apollo:json`, `lunarclient:pm` (`apollo_client.rs:39`) | `lunar:apollo`, `apollo:json`, `lunarclient:pm`, `badlion:timers`, `transfer:channel` (`ApolloHandler.java:24-28,62-63`) | five, same order as Moonlight |
| known set | same three + `badlion:timers` (`:42-47`) | n/a (no intersection logic) | five |
| payload | 39 bytes | 71 bytes | 71 bytes |
| trigger | any channel in `REGISTER_CHANNELS` (`:1104-1110`) | handshake sent on join, unconditionally (`ApolloHandler.java:47-59`) | only `lunar:apollo`, `apollo:json`, `lunarclient:pm` (`HANDSHAKE_TRIGGER_CHANNELS`) |

Intersection logic stays ours: we answer a server `REGISTER` with the overlap of
`KNOWN_CHANNELS` and the server list (`register_intersection`, `apollo_client.rs:1124-1146`).
Moonlight does not implement an intersection reply; it registers once and sends the handshake.

### (c) `mod_status` / mod setting option keys

All keys read from `ModStatusGenerator.java:45-109` `[LOCAL]`. Value type in parentheses;
booleans unless noted. These are Lunar's dotted option keys, an independent cross-check of the
option registry in research/54/88.

| Group | Keys |
|---|---|
| HUD toggles | `cooldowns.enabled`, `direction-hud.enabled`, `horse-stats.enabled`, `markers.enabled`, `waypoints.enabled`, `radio.enabled`, `rewind.enabled`, `menu-blur.enabled`, `team-view.enabled`, `mumble-link.enabled`, `audio-subtitles.enabled` |
| hitbox / crosshair | `hitbox.enabled`, `crosshair.enabled`, `hit-color.enabled` |
| particles / overlay | `particle-changer.enabled`, `overlay-mod.enabled`, `hurt-cam.enabled`, `block-outline.enabled` |
| nick hider | `nick-hider.hide-lobby-i-d`, `nick-hider.hide-real-name` |
| scoreboard | `scoreboard.text-shadow`, `scoreboard.numbers` |
| nametag / chat | `nametag.nametag-shadow`, `chat.chat-name-bold`, `chat.modern-chat-length-hypixel`, `chat.chat-height` |
| tab / zoom | `tab.hide-n-p-c`, `zoom.variable-zoom`, `zoom.smooth-zoom`, `zoom.smooth-camera` |
| camera | `freelook.smooth-camera`, `hurt-cam.disable-hurt-cam` |
| boss bar | `bossbar.render-bar`, `bossbar.use-minecraft-g-u-i-scale` |
| HUD style | `coordinates.background`, `potion-effects.background`, `overlay-mod.custom-fishing-line`, `block-outline.block-overlay`, `particle-changer.always-enchant-strikes` |
| numbers | `nametag.nametag-background-opacity` (0.0/0.15/0.25), `chat.chat-background-opacity` (0.0/0.1), `block-outline.block-outline-width` (3.0/4.0/5.0), `overlay-mod.fishing-line-thickness` (2.0/3.0) |
| colours (hex strings) | `hit-color.hit-armor-color`, `block-outline.block-outline-color`, `block-outline.block-overlay-color` |
| hitbox colours (hex, 13 keys) | `hitbox.player-line-color`, `hitbox.monster-line-color`, `hitbox.passive-line-color`, `hitbox.projectile-line-color`, `hitbox.arrow-line-color`, `hitbox.item-line-color`, `hitbox.snowball-line-color`, `hitbox.fireball-line-color`, `hitbox.wither-skull-line-color`, `hitbox.firework-line-color`, `hitbox.exp-orb-line-color`, `hitbox.item-frame-line-color`, `hitbox.other-line-color` |

Note: `hitbox.<type>-line-color` is the exact shape; research/141 wrote `hitbox.<type>-line-color`
too. The list is a fingerprint surface, so we do not ship it as defaults (our extras stay OFF).

### (d) Websocket URL / JWT / heartbeat / reconnect

| Item | Ours `[REPO]` | Moonlight `[LOCAL]` | Verdict |
|---|---|---|---|
| URL | `wss://websocket.<domain>/game` (`endpoints.rs:152,174-176`) | `wss://websocket.lunarclientprod.com/game` (`WSClient.java:50-52,108`) | same |
| Accept | `application/x-protobuf` on authenticator (`endpoints.rs:371`) | same on asset socket (`WSClient.java:110`) | same |
| Handshake frame | core/rpc codec (`lunar_net/rpc.rs`) | outer fields 1 identity, 2 version, 5 os, 6 arch, 7 lang, 8 game; game has MC `V1_8` and Lunar `dev`/short hash/version (`WSClient.java:190-245`) | shape recorded; no change in owned files |
| JWT | authenticator exchange (`lunar_net/auth.rs`) | authenticator `wss://authenticator.lunarclientprod.com/game`, `X-Initiator: assetServer`, RSA/AES exchange, JWT from `AuthSuccessMessage.jwt` (`AuthClient.java:51-56,82,198-251`) | same flow family |
| Heartbeat | 30 s fixed-rate, skipped on `genesis` (`reconnect.rs:20`) | 60 s fixed-rate `HeartbeatService.GameHeartbeat` (`WSClient.java:56,150-161`) | **conflict**; ours cites research/66. Not patched: `reconnect.rs` is outside this ticket's file ownership |
| Reconnect | 15 s (1 s on `immediate`) doubling to 120 s, no jitter (`reconnect.rs:17-19,36`) | 2 s doubling to 30 s (`WSClient.java:78,100`) | **conflict**; same ownership note |

### (e) Launcher `/launch` body and `lunarBuildData.txt`

Moonlight `VersionFetcher.java` `[LOCAL]`:

- `POST https://api.lunarclientprod.com/launcher/launch`, `User-Agent: LunarClient/3.3.3`
  (`:27-28`), JSON body `:71-82`:
  `hwid:"0"`, `hwid_private:"0"`, `os`, `arch`, `launcher_version:"3.3.3"`, `version:"1.8.9"`,
  `branch:"master"`, `launch_type:"OFFLINE"`, `installation_id:<uuid>`, `os_release`,
  `module:"lunar"`.
- Response `launchTypeData.artifacts[]`, pick the artifact named `lunar.jar` (`:100-113`).
- `HEAD` for `Content-Length` (`:119-127`), then HTTP `Range` reads (`:203-213`): last 64 KiB
  for the ZIP EOCD (`:130-132`), central directory (`:141`), then the local header plus entry
  data for `lunarBuildData.txt` (`:157-168`), inflating method 8 with raw `Inflater(true)`.
- `lunarBuildData.txt` properties used: `lunarVersion`, `fullGitHash` (`:54-55`).

Ours: no `/launcher/launch` caller anywhere under `crates/` (grep) `[REPO]`. Recorded as a gap;
the endpoint base `https://api.lunarclientprod.com` already exists in `endpoints.rs`.

### (f) `serviceOverride*` hooks

lunar-api documents exactly four `[LOCAL]` (`README.md:40-43`):
`serviceOverrideAuthenticator`, `serviceOverrideAssetServer`, `serviceOverrideApi`,
`serviceOverrideStyngr`.

Ours `[REPO]` (`endpoints.rs:95-105`) has those four plus `serviceOverrideThirdPartyCache` and
`serviceOverrideSkins` (six). Resolution order env then property, with scheme validation, stays
ours. No value changes; the `for_environment` comment now cites the lunar-api upstream config.

### (g) Apollo message type URLs handled

| Family | Ours `[REPO]` | Moonlight `[LOCAL]` |
|---|---|---|
| Configurable settings | JSON `OVERRIDE_CONFIGURABLE_SETTINGS_TYPE` → `ConfigurableMessage::Override` (`apollo_client.rs:694-701`) | binary `OverrideConfigurableSettingsMessage` (`ApolloMessageHandler.java:58-60,75-79`); JSON only logs the type (`:68-73`) |
| Transfer | core `transfer::{TransferRequest,TransferResponse}` (`ojbs-core/src/apollo.rs:279-285`) | `TransferRequest` → replies `STATUS_REJECTED` (`ApolloMessageHandler.java:61-62,81-86`) |
| Ping | core transfer `PingRequest`/`PingResponse` | `PingRequest` → `PingResponse` (`ApolloMessageHandler.java:63-64,88-91,114-131`) |
| Waypoint, beam, cooldown, notification, title, team, border, hologram, glow, height limit, TNT, vignette, coloured fire, staff mods, entity, limb, nametag, marker, player world, totem, nick hider, rich presence, server link | JSON mappings in `apollo_client.rs:371-704`; binary in `ojbs-core` | not handled |

lunar-api routes websocket `@type` URLs by string, e.g.
`type.googleapis.com/lunarclient.websocket.cosmetic.v1.PlayerCosmeticsPush`
(`PacketServiceImpl.kt:243`) `[LOCAL]`; that is the Lunar service websocket, not the Apollo plugin
channel, so it does not change our Apollo type set.

---

## 3. Changes made

`crates/ojbs-agent/src/apollo_client.rs`
- `MINECRAFT_VERSION` `v1_8_9` → `v1_8`, with the three independent citations in the doc comment.
- `EMBEDDED_CHECKOUT_SUPPORT` `0` → `2` (`WINDOW`), citing `handshake.proto:40-48` and
  `ApolloHandler.java:85-86`.
- Added `TRANSFER_CHANNEL`; `REGISTER_CHANNELS` and `KNOWN_CHANNELS` are now the same five-channel
  set and `REGISTER_PAYLOAD` is 71 bytes.
- Added `HANDSHAKE_TRIGGER_CHANNELS` so `badlion:timers` / `transfer:channel` are registered but do
  not trigger the handshake.
- Added `mod_status_entry` / `write_mod_status` plus `player_handshake_value_with_mod_status` and
  `player_handshake_any_with_mod_status`, encoding field 5 as `map<string, Value>` using the
  public `apollo::encode_value`.
- Tests updated for the new golden bytes and five-channel payload; new
  `mod_status_is_field5_map_and_round_trips` decodes the handshake with
  `apollo::decode_player_handshake` and compares the map.

`crates/ojbs-accounts/src/lunar_net/endpoints.rs`
- No constant changes. `for_environment` now carries a comment citing lunar-api
  `application.yaml:42-45` for the upstream authenticator/RPC hosts; the OpenAPI server list
  (`https://api.lunarclientprod.com`, dev `https://api.lunarclientdev.com`) matches ours.

## 4. Verification

`cargo test -p ojbs-agent -p ojbs-accounts --offline` (JDK 21 environment, second run after a
first run whose pipeline reported exit 1 despite every printed suite being green; the rerun
reported `EXIT=0`):

```
ojbs-accounts lib           test result: ok. 296 passed; 0 failed
ojbs-accounts integration   test result: ok. 4 passed; 0 failed
ojbs-accounts integration   test result: ok. 2 passed; 0 failed
ojbs-cosmetics lib          test result: ok. 24 passed; 0 failed
ojbs-cosmetics integration  test result: ok. 1 passed; 0 failed
ojbs-agent lib              test result: ok. 302 passed; 0 failed
doc-tests ojbs_accounts     test result: ok. 0 passed; 0 failed
```

No pre-existing failures. `cargo fmt` is not installed for this toolchain, so formatting was
checked by hand against the surrounding style.

## 5. Open probes

- **P0c, still open:** the exact `MinecraftVersion.enum` string. We now send `v1_8` on the strength
  of two independent sources plus the jar scan; a live capture is the remaining proof.
  (`ojbs-core/src/apollo/player.rs:26` still has its own `v1_8_9` constant, in a crate this ticket
  does not own.)
- **Heartbeat / backoff:** 30 s / 15 s→120 s (ours, research/66) vs 60 s / 2 s→30 s (Moonlight).
  Needs a live measurement or a Lunar-side read in `reconnect.rs`'s owning ticket.
- **`mod_status` values:** Moonlight's values are randomised per UUID; only the key names and
  value types are evidence, not the probabilities or chosen values.
- **Launcher `/launch`:** body and range-read are documented here but not implemented in `crates/`.
