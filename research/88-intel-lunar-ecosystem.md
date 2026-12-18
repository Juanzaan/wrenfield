# 88 — Lunar ecosystem intel sweep (agent 1 of 5)

**Date:** 2026-12-18. **Scope:** public web + GitHub only. **Writes:** this file only.
**Scratch:** `%TEMP%\swarm\intel1\` (API JSON, blobless clones `git-*`, `openapi-2026-12-18.json`).
No binaries, jars, installers or releases were executed. No files outside this one were touched.

Tags: **[WEB]** = read/verified from the URL or API response in this sweep; **[INFERRED]** = deduction;
**no-data** = searched, nothing found.

**Delta framing:** `research/54` is dated the same day, so "new since 54" here means *not named in 54*
plus items whose current state was re-verified today with exact hashes/dates. Prior overlap is called out
explicitly (`09-intel-sweep`, `43-lunar-launcher-internals-re`, `63-apollo-protos-public`).

---

## 0. TL;DR — what actually moved

1. **`ohlunaaa/lunar-protocol`** — a complete, public Lunar protocol dump: **176 `.proto` files extracted
   from `lunar.jar`** (38 services, 150+ RPCs), **41 per-service docs**, plus Launcher (`app.asar`),
   GameIPC (port 28190), REST API, authenticator crypto and decompiled client-internals notes. Not named
   anywhere in `research/*.md` before this file. **Top grab.** **[WEB]**
2. **`LunarClient/ReplayModMixins`** — the whole repo was first pushed **2026-12-16** (commit `faf386db`):
   856 files across 18 MC versions including **`v1_8/`** (46 files), MIT, copyrighted Moonsworth. Not named
   in `research/54`. **[WEB]**
3. **`LunarClient/Apollo` v1.3.0** (released 2026-10-14, repo still 1.3.0; `1.3.1-SNAPSHOT` in Maven,
   last Maven write 2026-12-02). Adds **Totem Counter module**, **private Mod Status API**
   (`@RestrictedAccess`), **Staff Mods additions**, **Locator Bar** and **View Angles** mod docs, and
   registers new options on ~20 existing mods. **Change was already summarised in `09`**, but exact new
   file paths/LOC and option names are below. **[WEB]**
4. **`lunarclient.dev/http-api`** overview page added **2026-11-30** (commit `80213997`), with the full
   public HTTP API: `GET /v1/user/{uuid}/appearance` (no auth, 60 s cache) + partner grant/revoke.
   OpenAPI `3.1.0` captured to scratch. **[WEB]**
5. **Game/launcher version line:** game **v2.23.41-2651** (2026-12-16), launcher **v3.8.8** (2026-12-14)
   and **v3.8.9** current in Homebrew (`version 3.8.9`, generated 2026-12-18). 1.8.9-relevant changes:
   OptiFine Smart Animations freezes fixed, Apollo custom item durability, Chat search/tabs, Tooltip
   Previews, `--world`, multi-instancing, profile sharing, Potion QuickDisplay. **[WEB]**
6. **Community repos not in 54:** `ooTruffle/solar-tweaks-reborn` (Java agent on *current* Lunar 1.8.9,
   ASM bytecode tweaks + C#/Rust launcher, 2026-12-15), `prometheusreengineering/assetviewer` (Dec 17, full
   Lunar CDN catalog browser, 6,500+ cosmetics), `prometheusreengineering/minecraft-lunar` **v2.1.0**
   (Dec 16, Lunar+ and cloth cloaks). **[WEB]**
7. **Lunar-Mapping-Project/mappings:** stale since **2026-08-11**; no new mapping releases. **[WEB]**
8. **Lunar-Client-Reversal:** single commit `06ad89a5` since 2026-09-16, no new commits, branches or
   releases today. **[WEB]**

---

## 1. LunarClient GitHub org — repo sweep

Source: `https://api.github.com/orgs/LunarClient/repos?per_page=100` → `org-lunarclient-repos.json`
(**20 public repos**, snapshot 2026-12-18). **[WEB]**

| Repo | Last push | What / delta since 54 |
|---|---|---|
| `LunarClient/Apollo` | 2026-12-16 | 1.3.0 (see §3). Recent commits after 1.3.0 are CI-only: `1c1b08a` "Fix the CI build and create releases with gh" (12-01), `6aea5f9` pin actions (12-02). |
| `LunarClient/ReplayModMixins` | 2026-12-16 | **New full push** `faf386db` (see §4). |
| `LunarClient/WebCore` | 2026-12-16 | Fork of Ultralight WebCore port (LGPL-2.1); latest commit in tree is 2023-07-17, no new code. Relevance: Lunar's in-game UI is Ultralight/WebCore — not needed for our Rust/Java replica beyond confirming HTML/CSS UI stack. |
| `LunarClient/WebCore-deps` | 2026-12-16 | Ultralight WebCore build deps (zlib-ng, ICU patch for Windows deadlock). Reference only. |
| `LunarClient/ServerMappings` | 2026-12-18 | Very active; commits today `1080b3a` EverGlow update, `b4cc913` add WildZone, 12-17 ApolloPvP/HookMC/Celunyx. Server icon/name metadata only. |
| `LunarClient/lunarclient.dev` | 2026-12-03 | HTTP API overview page added 2026-11-30 (`80213997`); sidebar 11-29. |
| `LunarClient/Lorenz` | 2026-12-03 | CI pin only (`b02bc73`); code unchanged since `0.5.14`/lazy extension map (Sep). |
| `LunarClient/Mercury` | 2026-12-03 | CI pin only. |
| `LunarClient/Configurate` | 2026-12-03 | CI pin only. |
| `LunarClient/Bombe` | 2026-12-03 | CI pin only. |
| `LunarClient/Atlas` | 2026-12-03 | CI pin only. |
| `LunarClient/molangkit` | 2026-12-03 | CI pin only. |
| `LunarClient/apollo-bucket-desync-fix` | 2026-02-17 | Demo plugin: NMS bucket replacement using **Apollo client-side ray-trace data** (`ApolloPlayerUseItemBucketEvent`, packet-level interception). Reference for Apollo ray-trace packet use. |
| `LunarClient/LegacyLauncher` | 2026-03-09 | Unchanged Maven URL chore. |
| others | ≤2023 | `jGui`, `list-pull-requests`, `pyretrace`, `ReplayMod`, `ReplayMod-new`, `wintersky`. |

**MoonsworthArchives** (checked, `org-moonswortharchives-repos.json`): 8 repos, all archived; newest pushes
are 2026-12-02 housekeeping on `geckolib-core`, `sodium-fabric`, `lunar-adventure`. No new repos. **[WEB]**

---

## 2. lunarclient.dev + HTTP API

New page: `https://lunarclient.dev/http-api` (MDX source `LunarClient/lunarclient.dev`,
`http-api/index.mdx` + `http-api/_meta.json`, added commit `80213997` 2026-11-30). **[WEB]**

- Base URL: `https://api.lunarclientprod.com`. Rate-limited per IP; `429 {"error":"RATE_LIMITED"}`.
- `GET /v1/user/{uuid}/appearance` — **public, no auth**, 60 s cache. Returns:
  - `user.uuid`, `user.username`
  - `user.rank { id, name, colorHex }` (`id:"NONE"` when unranked; example `DEVELOPER`, `#55FFFF`)
  - `user.logoColorHex` (nametag logo colour; defaults to rank colour)
  - `user.lunarPlusColorHex` (string|null; Lunar+ icon colour)
  - `user.equippedBadge { id:number, name, imageUrl }|null`
  - `user.cosmetics[] { id:number, name, category, imageUrl }` (`category` e.g. `"cloak"`)
  - 404 → `{"user":null}`.
- `POST /v1/user/{uuid}/cosmetics` — partner Bearer key. Body `{cosmeticIds:[1..50], reason(1..256),
  duration? ISO-8601}`. 200 `{granted:[...]}`; 400 `COSMETICS_NOT_GRANTABLE` + `cosmeticIds`; 401
  `UNAUTHORIZED`; 404 `PLAYER_NOT_FOUND`; 429 `RATE_LIMITED`.
- `DELETE /v1/user/{uuid}/cosmetics` — partner Bearer key. Body `{cosmeticIds:[1..50], reason}`.
  200 `{revoked:[...]}`.
- OpenAPI doc: `https://api.lunarclientprod.com/openapi.json` — saved to
  `%TEMP%\swarm\intel1\openapi-2026-12-18.json`. `openapi: 3.1.0`, title "Lunar Client API", version `v1`.
  Cosmetic/badge preview images are `https://textures.lunarclientcdn.com/file/<sha1>` (same CDN used for
  cosmetic assets; see §7).
- Docs tree additions: `docs/developers/private-modules/modstatus.mdx`, `docs/developers/modules/totemcounter.mdx`,
  `docs/developers/mods/locatorbar.mdx`, `docs/developers/mods/viewangles.mdx`, HTTP API pages.

**Use for Lunar One:** the appearance endpoint is a free, keyless oracle for
rank/logo/Lunar+/badge/equipped-cosmetic resolution. We can mirror its schema and use it to validate our
own nametag/locker resolver against live public profiles. [INFERRED]

---

## 3. Apollo 1.3.0 — exact delta (from local blobless clone of `LunarClient/Apollo`)

Release `v1.3.0` published **2026-10-14** (`https://github.com/LunarClient/Apollo/releases/tag/v1.3.0`). **[WEB]**
Release notes: Totem Counter Module (#311), Private Mod Status API (#312), Additional Staff Mods (#313),
Sync LunarClient Mods & Options (#314), bump (#315). Maven `apollo-api` latest release `1.3.0`, latest
snapshot `1.3.1-SNAPSHOT` (repo metadata lastUpdated 2026-12-02 22:33). `apollo-protos` remains **0.2.10**
(lastUpdated 2026-12-16 01:57 — no version bump). **[WEB]**

Diff `v1.2.9 (e304a70a)..HEAD`: **125 files, +4893/−643**; API/common side 50 files. Docs now have
**99 mod-option pages** and **35 module pages**. **[WEB]**

### 3.1 New API classes (paths under repo root)

| Path | LOC | What to take |
|---|---|---|
| `api/src/main/java/com/lunarclient/apollo/mods/impl/ModViewAngles.java` | 339 | New mod: yaw/pitch HUD, scale 0.25–5.0, decimal places 0–10, show yaw/pitch, optimal-pitch indicator, ascend/descend targets +−40°, speed, altitude, first/third-person toggles. |
| `api/src/main/java/com/lunarclient/apollo/mods/impl/ModLocatorBar.java` | 298 | New mod: locator bar in hotbar or detached HUD; scale 0.5–1.5; player heads + scale 0.5–2.0; head highlight; range limit (16–332 blocks); show player name + name scale. |
| `api/src/main/java/com/lunarclient/apollo/mods/impl/ModHeightLimit.java` | 195 | New mod (docs existed at 1.2.9, API class lands here): block overlay + HUD for build height; render range 1–8, border thickness 0.5–3.0, auto-align, auto-colour distance, title/text colours. |
| `api/src/main/java/com/lunarclient/apollo/module/RestrictedAccess.java` | 46 | Marker annotation for private modules/features. |
| `api/src/main/java/com/lunarclient/apollo/module/totemcounter/{TotemCounter,TotemCounterModule}.java` | 57 / 111 | Server-controlled totem pop overrides (nametag, tab, HUD), reset one/all, `DISABLE_LOCAL_TRACKING`. **Only supported on 1.12+** per docs. |
| `common/.../module/totemcounter/TotemCounterModuleImpl.java` | 81 | Implementation. |
| `api/.../module/modsetting/{ModOptionStatus,ModStatusRequest,ModStatusResponse}.java` | 57 / 39 / 54 | Private Mod Status API: request all changed options, paged; `getStatus(player, optionKey)` reads latest value; listens to `ApolloUpdateModOptionEvent`. |
| `common/.../module/modsettings/ModSettingModuleImpl.java` | modified | Adds requestModStatus/getStatus plumbing. |
| `example/bukkit/{api,json,proto}/.../TotemCounter*` | ~140 each | Complete working examples for all three transports (API, manual JSON, protobuf). Proto messages: `com.lunarclient.apollo.totemcounter.v1.{TotemCounter,OverrideTotemCountersMessage,ResetTotemCounterMessage,ResetTotemCountersMessage}`. |

### 3.2 New/changed mod options in 1.3.0 (docs + `Mods.java`)

- `Mods.java` now registers `ModViewAngles`, `ModHeightLimit`, `ModLocatorBar`, `ModHypixelStats`; removes
  `ModNeu` and `ModSba` (SkyBlock split). **[WEB]**
- Modified option sets (sync PR #314): `ModActionBar`, `ModArmorstatus` (**custom item durability** from
  server), `ModAttackIndicator`, `ModAudioSubtitles`, `ModBossbar`, `ModChat`, `ModCoordinates`,
  `ModDamageTint`, `ModGuiScale`, `ModInventoryMod`, `ModKnockbackTrainer`, `ModMinimap`, `ModNickHider`,
  `ModOverlayMod`, `ModPackDisplay`, `ModPotionEffects`, `ModSaturation`, `ModScoreboard`, `ModSkyblock`,
  `ModTierTagger`, `ModTitles`, `ModToggleSneak`, `ModStaffMod` (additional staff mods, 24 lines), `CosmeticModule`.
- `docs/developers/modules/totemcounter.mdx` (447 lines) is the best concise description of how nametag/tab/HUD
  totem pop counts compose, even if we only implement the client-side counter.

### 3.3 Private Mod Status API — how it works [WEB]

- Docs: `https://lunarclient.dev/apollo/developers/private-modules/modstatus`. It is a **private feature of
  the public Mod Setting module**; server must be approved by Lunar (`apollo@lunarclient.com`).
- Flow: call `requestModStatus(player)`, get every mod option that differs from default (paged), then
  `getStatus(player, ModX.OPTION)`. Option keys/values correspond to docs pages under
  `/apollo/developers/mods/<mod>#available-options`.
- Selection: `RestrictedAccess` annotation is new in API; private module list = Cosmetic; private feature list
  = Mod Status.
- **Why it matters:** it is effectively Lunar's own schema for "read a player's full mod config" — a clean
  reference for our Apollo plugin/helper config sync. No server-side enforcement details are public.

---

## 4. `LunarClient/ReplayModMixins` — 1.8 source (new push 2026-12-16)

- URL: `https://github.com/LunarClient/ReplayModMixins`, commit `faf386db82209e85aeaf4ef5d93e0dbe5f350dbd`
  ("Update ReplayMod Mixin Sources"), MIT (`LICENSE.txt`, Copyright 2023 Moonsworth, LLC). **[WEB]**
- README: mixins into ReplayMod used for **cosmetic & compatibility changes**; not buildable as-is (uses
  internal Lunar Client APIs). **[WEB]**
- **856 files**, 18 version dirs: `v1_8, v1_12, v1_16_5, v1_17_1, v1_18_2, v1_19_4, v1_20_1, v1_20_2,
  v1_20_4, v1_20_6, v1_21_0, v1_21_5, v1_21_6, v1_21_9, v1_21_11, v26_1, v26_2, v26_3`. **[WEB]**
- **`v1_8/` = 46 files**, Java root `v1_8/java/com/moonsworth/lunar/replaymod/forge/v1_8/`:
  - `link/`: `ReplayModGuiLink_v1_8.java` (310 lines), `ReplayModScuffedPacketWrapped.java`,
    `ConnectionEventHandlerBridge.java`, `GuiRecordingControlsBridge.java`, `PacketListenerBridge.java`
  - `metamixin/ReplayModMixinConfigPluginMixin_v1_8.java`
  - `mixin/`: `ReplayModMixin_v1_8`, `ReplayModRecordingMixin_v1_8`, `ReplayModBackendMixin_v1_8`,
    `ReplayHandlerMixin_v1_8`, `PacketListenerMixin_v1_8`, `MessageDeserializerMixin_v1_8`,
    `PboOpenGlFrameCapturerMixin_v1_8`,
    `CameraEntityMixin_v1_8`, `ClassicCameraControllerMixin_v1_8`, `EntityRendererHandlerMixin_v1_8`,
    `FullBrightnessMixin_v1_8`, `DisableFastRenderMixin_v1_8`, `SettingKeysMixin_v1_8`,
    `SettingsRegistryMixin_v1_8`, `ReplayModGuiLink_v1_8`, full `AbstractGui*`/`Gui*` UI mixin set
    (timeline, pathing, dropdowns, popup, sliders, `GuiRecordingControls`, `GuiReplayViewer`, `GuiSavingReplay`,
    `VanillaGuiScreenMixin`, `VanillaGuiScreen_EventHandlerMixin`, `MCVerMixin`).
  - `v1_8/resources/mixins.ichor.replaymod.v1_8.json`, `mixins.meta.ichor.replaymod.v1_8.json`.
- **Use for Lunar One:** concrete injection points and ordering for recording controls, replay camera, fullbright
  and GUI hooks on 1.8.9; MIT for Moonsworth's mixin code. **[WEB]**

---

## 5. `ohlunaaa/lunar-protocol` — full public protocol dump (top find)

- URL: `https://github.com/ohlunaaa/lunar-protocol`; created 2026-04-29, last push **2026-11-16**
  (`e067499`). **No LICENSE file** in tree (README has "not affiliated / use responsibly"). Treat as
  reference for wire facts, not copy-paste source. **[WEB]**
- Repo tree: `README.md`, `docs/` (11 top docs + `services/` 41 files), `proto/` (4 manual +
  `proto/extracted/` **176 `.proto`**, `schemas/` 2 OpenAPI JSONs, `tools/` 3 extractors). **239 files total.** **[WEB]**
- Commit history: `eae31bd` initial (11-15), `370d0c2` launcher/game IPC/per-service docs + extraction tools
  (11-15), `e067499` REST API + client internals + OpenAPI schemas (11-16).

### 5.1 Endpoints and flow [WEB]

- Authenticator: `wss://authenticator.lunarclientprod.com/game` (binary WS, protobuf), header
  `User-Agent: Lunar Client 1.8.9-2.16.0` in notes (old version string, may be stale).
  `HelloMessage{identity{uuid,username}, initiator:"assetServer"}` → `EncryptionRequest{publicKey DER
  SPKI RSA-2048, randomBytes}` → Mojang `sessionserver .../join` → `EncryptionResponse` → `AuthSuccess{jwt}`.
- Game WS: `wss://websocket.lunarclientprod.com/game`, first frame raw `lunarclient.websocket.v1.Handshake`
  with `identity.player`, `type`, `authenticatorJwt`, `versionInfo{branch,gitCommit,version}`, `os`, `arch`,
  `language`, `gameBlock.minecraftVersion` (`V1_8`), `lunarClientVersion`. Close codes noted: `4011` JWT
  validation failed, `4012` handshake timeout.
- RPC: `SubscriptionService.SubscribeV2{target_uuids[]}` → `cosmetic_pushes[]`, `radio_pushes[]`;
  `HeartbeatService.GameHeartbeat{mods map<string,bool>}` ~every 50 s; `CosmeticService.Login` etc.
- Launcher uses a separate WS endpoint (`/launcher-v3`) and local **GameIPC on `ws://127.0.0.1:28190`**
  (ports 28190–28219, no auth, handshake passed in `lc-handshake` subprotocol header, Base64 protobuf
  `{launch_id, process_id, installation_id}`). Cross-check with our `43-lunar-launcher-internals-re` — adds
  proto field numbers and 3 s connect timeout/port-hardcode notes. **[WEB]**
- `docs/REST_API.md`: launcher REST surface at `api.lunarclientprod.com/launcher` — `/launch`,
  `/launch/vanilla`, `/launch/licenses`; metadata `/metadata/layout`, `/metadata/misc`, `/metadata/radio`,
  `/metadata/crash-classifications`, `/metadata/versions/{lunar,vanilla,badlion}`, `/metadata/mod-incompatibilities`;
  servers `/servers`, `/server/{id}`; styngr proxy; translations/launcher release hosts.
- `docs/CLIENT_INTERNALS.md`: service override hooks in obfuscated client (`devServices`,
  `serviceOverride<Name>` env/system properties) + production URLs table (Styngr `https://api.styngr.com/api`,
  skins `https://skins.mcstats.com`, `https://textures.lunarclientcdn.com/file/`, store).
- `docs/LAUNCHER.md`: Electron launcher `app.asar` analysis, v3.7.36-ow, Electron 44.9.0, Node ≥24, deps
  (`better-sqlite3`, `socket.io-client 2.5.0`, `jose`, `bsdiff-node`, `7zip-bin`, `minecraft-server-util`,
  `prismarine-nbt`, `ws`), `/launcher-v3` endpoint. (Our launcher is now 3.8.9 — version-specific paths will
  drift, but the shape is solid.)

### 5.2 Extracted protos — what's new to us

`proto/extracted/lunarclient_*.proto` covers **all 38 services** with real field numbers: Apollo modules
(`apollo_beam_v1`, `border`, `button`, `chat`, `coloredfire`, `cooldown`, `cosmetic`, `entity`, `evnt`,
`glow`, `heightlimit`, `hologram`, `hud`, `inventory`, `limb`, `marker`, `modsetting`, `nametag`, `nickhider`,
`notification`, `packetenrichment/{chat,inventory,melee,packet,player,raytrace,world}`, `paynow`,
`pingmarker`, `player`, `richpresence`, `serverlink`, `staffmod`, `stopwatch`, `team`, `tebex`, `title`,
`tntcountdown`, `totemcounter`, `transfer`, `vignette`, `waypoint`), plus **previously non-public services**:
`websocket_radio_v1`, `performance_v1` (`RecordPerfSnapshot`, `StartJfrUpload`, `CompleteJfrUpload`),
`hostedworld_v1` (8 RPCs), `skyblock_v1` (`BroadcastDungeonUpdate`), `conversation_v1` (48 messages),
`liveexperience_v1`, `wrapped_v1`, `serverdiscovery_v1`, `analytics_v1`, `jam_v1`, `chat_v1`, `language_v1`,
`legacyapi_v1`, `logupload_v1`, `setting_v1`, `store_v1`, `socials_v1`, `friend_v1`, `badge`, `emote`,
`spray`, `screenshot`, `promotion`, `paynow`, `tebex`, `tebex`, `marker`, `apollo`, `heartbeat`,
`handshake`, `protocol`, `subscription`, plus `gameipc/*` (auth, browser, chat, launch, location, paynow,
promotion, styngr, tebex, handshake). **[WEB]**
- Note: `apollo_totemcounter_v1_schema.proto` confirms the 1.3.0 module; `apollo_heightlimit` also present.
- `schemas/mcstats-openapi.json` and `schemas/styngr-openapi.json` — third-party skin service + radio API specs.
- `tools/{extract_asar.py,extract_protos.py,gen_service_docs.py}` — reproducible extraction scripts.

**Use for Lunar One:** replace guesswork in the Java helper's Apollo codecs and the Rust core's lunar
websocket/launcher bridge with field-number-verified protos. Diff against our `research/apollo/protos`
(local proto archive from `09`/`63`) to fill gaps (radio, performance, hostedworld, skyblock dungeon update,
conversation/messenger). [INFERRED]

---

## 6. Game and launcher version notes (2.23.x, launcher 3.8.x)

Sources: `https://www.lunarclient.com/changelog` and `https://www.lunarclient.com/changelog?type=launcher`
(and `www-new.lunarclient.com/changelog`), Homebrew cask API `lunar-client.json` (generated 2026-12-18). **[WEB]**

### Game line

| Version | Date | Items relevant to a 1.8.9 replica |
|---|---|---|
| **v2.23.41-2651** | 2026-12-16 | Radio: skip button in main menu music player; inventory/hotbar icon disappearance fixed (F3+T); Rewind encoder/rename errors; SkyBlock temp chat waypoints, Diana Mob HUD (Extremely Real Shuriken cosmetic hits), companion pathing (behind walls, deep water, slabs, trapdoors/doors/ladders); Flashback button; 26.4 Iris/Turbo Block Entities. |
| v2.23.40-2651 | 2026-12-15 | FPS/menu perf; hitbox fix (1.21.5+); Waypoints Add error; Hosted Worlds; Rewind freezes; **1.8.9 OptiFine Smart Animations freezes** (inventory slot textures, block/item fragments, portal/inside-block overlays); resource pack crash. |
| v2.23.39 / .38 / .37 | 12-13/14 | 26.4.1; Vulkan menu stutter; Rewind save; Advent Calendar. |
| v2.23.36-2650 | 2026-12-12 | MC 26.4 Vulkan; VSync micro-stutter; Rewind; Launcher option polish. |
| v2.23.34-2650 | 2026-12-11 | **Tooltip Previews new mod** (shulker/ender chest/map/container in tooltips; replace or append; compact); **Apollo custom item durability** in Armor Status, durability bar and tooltips; Media Player fix (Smart App Control); Rewind Quick View; SkyBlock profile sharing; Apollo perf; analytics opt-out; **`--world` launcher option** starts directly in a singleplayer world; high mouse polling warning narrowed. |
| v2.23.33-2650 | 2026-12-09 | SkyBlock **Profit Tracker** (coins/drops, custom trackers, HUD, history/lifetime); Lunar+ Color `None` option; FPS/render perf. |
| v2.23.27-2649 | 2026-12-02 | Gift Gauntlet podium; SkyBlock dungeon map on sim servers; Nick Hider lobby freeze (26.1+); Apollo rainbow sheep fix (1.21.11+), upside-down players (1.21.9+), hidden arm held items, **1.7.10** capes/head/stuck arrows when right arm hidden; cosmetics compatibility, hats over helmets, companions log spam on Forge 1.8.9/1.12.2; 3D hat/bodywear lighting fixes. |
| v2.23.26-2649 | 2026-12-01 | Apolo beams FPS on **1.8.9** and 1.12.2; holograms on 1.7 SkyBlock; Performance settings: rendering+memory merged into one **Turbo Boost** toggle; Render Regions stuck off on 1.8.9; Turbo Block Entities crash. |
| v2.23.23-2648 | 2026-11-25 | **Chat search**, **chat tabs**, one-click popups for friend/party/guild/duel/teleport requests; Unlimited Chat keeps ~8,000 messages instead of 1,000. |

Notes: `v2.23.35` appears skipped/rolled into 2.23.34-35; some minor numbers (31/32/30/25…) not fetched —
no-data for those exact bodies. Launch line now includes **MC 26.x** and **Rewind** (built-in replay editor),
so changelog is mostly modern-version work; the 1.8.9-relevant picks are the OptiFine Smart Animations
freezes, Apollo beams/durability, Turbo Boost rename, Render Regions fix and Chat/Tooltip Previews features.
Launch changelog also mentions **Forge mod loading on 1.8.9 & 1.12.2** in the recap — worth tracking if
we expose Forge compatibility. **[WEB]**

### Launcher line

- **v3.8.8** (2026-12-14): favourite profiles; mod content **Pin Version / update filters / reviewable
  Update All / Automatic Updates**; multiple top alerts; **Profile Sharing** fixes; Connect Four in chat;
  **`--world`**; Update from File for modpacks; >2 GB import fix; quit-warning if launching; etc.
- **v3.8.7** (2026-12-11): **Profile Sharing** (Share tab, invite links, owner/collaborator roles, version
  history + restore, shared-profile updates choosing keep own mods); play time/last played + sorting.
- **v3.8.3** (12-01): Worlds tab rename/delete (trash); hosted world list fixes; duplicate class definition
  crash fix.
- **v3.8.2** (11-25): **`--dir`** separate data folder, **`--show-window`** keep launcher open with
  `--launch`; Repair Profile; Skin Changer saved-look reorder; game-log summary header.
- **v3.8.0/3.8.1** (11-23/24): Mission Control **Content tab**, **multi-instancing** (launch profile second
  time from temp copy), Hide IP Addresses option, tray menu, Slimmer sidebar, etc.
- **v3.8.9** — current per Homebrew (`lunar-client` cask `version 3.8.9`, generated 2026-12-18).
  Exact 3.8.9 changelog body: no-data in fetched pages (changelog pagination only shows to 3.8.8 in the
  serverside snapshot). **[WEB]** for version number, **no-data** for its notes.

**Use for Lunar One:** launcher parity items worth adding to `research/85-launcher-parity-matrix.md`:
multi-instancing, per-profile temp copy, profile sharing by code/link with version history, Mission
Control content/notes tabs, `--world`/`--dir`/`--show-window`, Repair Profile, Pin Version/Automatic Updates,
chat search/tabs/popups, Tooltip Previews. [INFERRED]

---

## 7. Community / third-party repos worth taking from

| Repo + exact URL | Updated | License | What it gives us |
|---|---|---|---|
| **`prometheusreengineering/assetviewer`** — https://github.com/prometheusreengineering/assetviewer | 2026-12-17 (`17558e6`) | **AGPL-3.0** | Vue/TS browser for **all Lunar CDN cosmetics**: `src/config.ts` has `CDN_BASE = 'https://textures.lunarclientcdn.com'` and `LUNAR_INDEXES = ['8a23771c424b9d0ada1e6ba339d70dec72e75fd7','fd50b83af05c7cb6fc8cc886fed06f5e1ee16b1f']`; `src/cdn.ts` shows index format (`path sha1 size mtime` per line at `/index/<hash>`, files at `/file/<hash>`), cache/retry; `src/providers/lunar/{catalog,dress,emotes,index}.ts` parse cosmetic index -> `.gek.json`/OBJ/wing2D/cloak/emote kinds, cloak/shader subdivision, dress state, emote defs; README claims **6,500+ Lunar cosmetics, emotes and resources** (vs Reversal's 2.22.35 snapshot of 5,582). **[WEB]** |
| **`ooTruffle/solar-tweaks-reborn`** — https://github.com/ooTruffle/solar-tweaks-reborn | 2026-12-15 (`d5d2bf6`, releases v1.1.0–v1.1.2 12-15) | Engine **GPL-3.0** (from Solar-Engine); bugfixes from Sarcio (LGPL-3.0); own launcher/installer | Working Java agent (`engine/agent/src/main/kotlin/com/solartweaks/engine/{Engine,Configuration,Tweaks,AssetTweaks,PrivacyTweaks,SarcioFixes,OfflineHarness}.kt`, `java/.../{SolarHooks,ClientTags,SessionJoins,LunarLogoSwap,...}.java`) for the **current Lunar 1.8.9**, plus C# launcher (`launcher/src/{Core,GameLauncher,IpcServer,Lunar,Auth,Machine,...}.cs`) and Rust UI. README documents exact live-class hooks: **`launcher.json` `settings.jvmArgs`** injection; **8-profile cap removed**; **`lunarOverlays`** resource-pack retexture of Lunar assets; **main menu hooks** for buttons/cards; **Genesis loader + menu UI handler**; blocks Sentry crash reporter and redirects analytics; **`bugfixes.*`** for spider-eyes/charged-mob depth writes, skin download 10 s timeout, “min” stat unit, “Unable to locate sign” spam, villager robe height, connecting text at 1440p. `verify.ps1` offline hook matcher and `Test` config. **[WEB]** |
| **`prometheusreengineering/minecraft-lunar`** — https://github.com/prometheusreengineering/minecraft-lunar | **v2.1.0 released 2026-12-16**; commits 12-17 | **AGPL-3.0-or-later** | Patch for Lunar client login: unlocks cosmetics/emotes/sprays/badges/**Lunar+ (incl. cloth cloaks)** and staff mods. Mixins under `mixin/com/lunarclient/websocket/{cosmetic/v2,emote/v1,spray/v1,badge/v1}`; `util/{Replies,LunarPlus,StaffMods,FileUtils,ServiceLog,SelfTest}.java`; CI starts a real game daily on Forge/Fabric versions. README/notes on canary build and self-test protocol. Reference for service stub replies and persistence. **[WEB]** |
| `0n4u/lunar-unlocker` — https://github.com/0n4u/lunar-unlocker | 2026-12-12 (README: **no longer maintaining**) | LICENSE present (not read in detail) | Native x64 injector + JVM bridge + ASM bytecode transforms; `native/lunar_unlock_engine.cpp`, `loader_gui/*`, `src/main/java/gg/lunarunlocker/{LunarUnlocker.java,asm/...}`, `LunarOnlyMappingTaskSet.java`; covers badges/emotes/sprays/jams/Lunar+ and multi-version mapping infrastructure. Read ideas only; maintenance ended. **[WEB]** |
| `Lopesnextgen/LunarClient` — https://github.com/Lopesnextgen/LunarClient | 2026-10-06 | mirror/unknown | README identical to **Lunar-Client-Reversal** ("Lunar Client 1.8.9 deobfuscated source"). Likely a copy of `06ad89a5`; do not prefer over the original. **[INFERRED]** |
| `SleepyFish-YT/SimpleInjectionClientBase` | 2026-07-03 | not checked | C++ CMake injectable client base for **Lunar 1.8.9 mappings** (unique: "lunar mappings" injection base). Not new since 54, noted for mapping names. **[WEB]** |
| `prometheusreengineering/minecraft-lunar` releases v2.0.0/v2.0.1 (12-06/12-07) | — | — | Just prior versions of v2.1.0. |

Also live on Reddit/forums/Discord? **no-data** — no public Discord API is readable, Reddit search returned
nothing new beyond the changelog reposts; `hackvshack.net` Dec 5 thread is about **Moon Client 4.1.1**
(1.8.9 cheat, unrelated to Lunar source), not Lunar. **[WEB]**

---

## 8. Mappings and deobfuscation status

| Project | Status today | Delta |
|---|---|---|
| `ReverseEngineeringEnthusiasts/Lunar-Client-Reversal` | 1 commit `06ad89a5` (2026-09-16), 0 releases, 8 stars | **No change since 54.** Snapshot remains Lunar 2.22.35-2637, GPL-3.0. **[WEB]** |
| `Lunar-Mapping-Project/mappings` | last commit `4b1258c` "fix: update discord server" 2026-08-11; last code commit `dc158f9` "add genesis mappings" 2026-08-04 | **No new mappings/releases since 54.** Releases: `genesis/2.22.25-2632` (`mappings.tiny`, 2025-02-10), `a397868` (1.8.9, 2023), `93d4dd4/master` (`sacred-mappings.tiny`, 2023). MIT. **[WEB]** |
| `uranometrical/solstice` | last push 2022-02-02 | Stale; same as 54. **[WEB]** |
| Public deobf of **2.23.41** (current) | — | **no-data**. GitHub repo searches (`lunar client 1.8.9 deobfuscated`, `lunar client mappings`, `lunarclient apollo`, `lunar client cosmetics`, sorted updated) found only the projects above + mirrors + unrelated clients. No new leak/dump on GitHub in this sweep. **[WEB]** |
| `LunarClient/Lorenz/Mercury/Atlas/molangkit` | CI-only commits Dec 2–3 | No functional changes. |

---

## 9. Ranked top-10 “go grab this”

1. **`ohlunaaa/lunar-protocol` — extracted protos + docs.** URL:
   `https://github.com/ohlunaaa/lunar-protocol` (clone `--depth 1` or raw files; no license file — treat as
   reference). Priority paths: `proto/extracted/lunarclient_*.proto` (176 files), `docs/GAMEIPC.md`,
   `docs/REST_API.md`, `docs/LAUNCHER.md`, `docs/CLIENT_INTERNALS.md`, `docs/AUTH_FLOW.md`, `docs/PROTOCOL.md`,
   `docs/services/*.md`, `schemas/{mcstats,styngr}-openapi.json`, `tools/extract_protos.py`.
   **Why #1:** verifies every websocket/Apollo/GameIPC field number and adds services we have no proto for
   (radio, performance, hostedworld, skyblock dungeon update, conversation). Put facts into the helper codec
   and Rust launcher bridge; do not copy unlicensed text verbatim.
2. **`LunarClient/ReplayModMixins` — `v1_8/` (46 files, MIT).** URL:
   `https://github.com/LunarClient/ReplayModMixins/tree/main/v1_8/java/com/moonsworth/lunar/replaymod/forge/v1_8`.
   Start with `link/ReplayModGuiLink_v1_8.java`, `mixin/ReplayModRecordingMixin_v1_8.java`,
   `mixin/ReplayModMixin_v1_8.java`, `mixin/GuiRecordingControlsMixin_v1_8.java`,
   `mixin/VanillaGuiScreenMixin_v1_8.java`, `resources/mixins.ichor.replaymod.v1_8.json`.
   **Why:** new official Lunar 1.8 injection map; MIT.
3. **Apollo 1.3.0 Totem Counter + Mod Status + new mod options.** URL:
   `https://github.com/LunarClient/Apollo/tree/v1.3.0`. Grab:
   `api/src/main/java/com/lunarclient/apollo/module/totemcounter/{TotemCounter,TotemCounterModule}.java`,
   `common/.../totemcounter/TotemCounterModuleImpl.java`,
   `api/.../module/modsetting/{ModOptionStatus,ModStatusRequest,ModStatusResponse}.java`,
   `api/.../module/RestrictedAccess.java`,
   `api/.../mods/impl/{ModViewAngles,ModLocatorBar,ModHeightLimit,ModHypixelStats}.java`,
   `example/bukkit/proto/.../TotemCounterProtoExample.java`, `docs/developers/modules/totemcounter.mdx`,
   `docs/developers/private-modules/modstatus.mdx`, `docs/developers/mods/{locatorbar,viewangles,heightlimit}.mdx`.
   **Why:** pins our Apollo module/option registry to the current public contract.
4. **`prometheusreengineering/assetviewer` — Lunar CDN catalog parsers.** URL:
   `https://github.com/prometheusreengineering/assetviewer`. Files: `src/config.ts`, `src/cdn.ts`,
   `src/providers/lunar/{catalog,dress,emotes,index}.ts`, `src/providers/index.ts`. **AGPL-3.0** — port
   format facts/algorithm into Rust, do not copy code into a closed build without accepting AGPL.
   **Why:** freshest cosmetics/emotes catalog source (6,500+), CDN index hash -> sha1 -> file resolution.
5. **`ooTruffle/solar-tweaks-reborn` — current Lunar 1.8.9 hooks + Sarcio fixes.** URL:
   `https://github.com/ooTruffle/solar-tweaks-reborn` (engine GPL-3.0). Files:
   `engine/agent/src/main/kotlin/com/solartweaks/engine/{Engine,SarcioFixes,AssetTweaks,PrivacyTweaks,Configuration,Tweaks,OfflineHarness}.kt`,
   `engine/agent/src/main/java/com/solartweaks/engine/{SolarHooks,ClientTags,ClientmeticsCapes,LunarLogoSwap,SessionJoins,SolarTagIcons}.java`,
   `config.json` (all keys + matched notes), `verify.ps1`, `README.md` tweak table, `launcher/src/*.cs`.
   **Why:** proves which hook targets survive the Dec 2026 Lunar build and documents the 6 Sarcio fixes
   worth porting to our vanilla 1.8.9 core.
6. **HTTP API appearance schema.** URL: `https://api.lunarclientprod.com/openapi.json` and
   `https://lunarclient.dev/http-api`. **Why:** free keyless oracle for rank/nametag/logo/Lunar+/badge/
   equipped cosmetics; mirror the schema and use live GETs to validate our resolver.
7. **`prometheusreengineering/minecraft-lunar` v2.1.0 — Lunar+ / cloth cloak / service stub replies.** URL:
   `https://github.com/prometheusreengineering/minecraft-lunar` (AGPL-3.0-or-later). Files:
   `src/main/java/ing/prometheusreengineer/minecraft/lunar/util/{LunarPlus,Replies,StaffMods,FileUtils}.java`,
   `mixin/com/lunarclient/websocket/{cosmetic/v2,emote/v1,spray/v1,badge/v1}/*`, `v2.1.0` release notes.
   **Why:** current shape of the client-side cosmetic/emote/spray/badge service stubs and Lunar+ gating.
8. **Launcher + game parity delta.** URLs: `https://www.lunarclient.com/changelog?type=launcher`,
   `https://www.lunarclient.com/changelog`, `https://formulae.brew.sh/api/cask/lunar-client.json`.
   **Why:** v2.23.41 game / v3.8.8-3.8.9 launcher feature list (multi-instancing, profile sharing, `--world`,
   `--dir`, `--show-window`, Chat search/tabs, Tooltip Previews, Pin Version/Automatic Updates) feeds
   `85-launcher-parity-matrix.md` and gap register.
9. **Apollo bucket desync fix (ray-trace usage).** URL:
   `https://github.com/LunarClient/apollo-bucket-desync-fix`. Read `README.md` + source; **Why:** concrete
   Apollo packet-enrichment client ray-trace consumer pattern (packet-level intercept) useful for our
   server-side Apollo test harness.
10. **Cross-check remaining proto gaps against `09`/`63` local proto archive.** Use
    `lunar-protocol/proto/extracted` as the second source for `radio`, `performance`, `hostedworld`,
    `skyblock`, `conversation`, `wrapped`, `liveexperience`; note the **proto files are extracted
    descriptors, so field numbers are authoritative**. [INFERRED]

---

## 10. Scratch inventory (for the next agent)

`%TEMP%\swarm\intel1\`:
- `org-{lunarclient,moonswortharchives,lmp,ree}-repos.json`, `user-lunarclient-repos.json`, `ratelimit.json`
- `openapi-2026-12-18.json`
- `readme-{WebCore,WebCore-deps,apollo-bucket-desync-fix,Configurate,Bombe,ReplayModMixins,lunarclient.dev,Apollo,ServerMappings}.md`
- GitHub commit/release JSON: `ReverseEngineeringEnthusiasts__Lunar-Client-Reversal__{commits,releases}_...json`,
  `Lunar-Mapping-Project__mappings__{commits,releases}_...json`
- Blobless clones: `git-ReplayModMixins`, `git-Apollo`, `git-lunarclient.dev`,
  `git-ohlunaaa__lunar-protocol`, `git-ooTruffle__solar-tweaks-reborn`,
  `git-prometheusreengineering__assetviewer`, `git-prometheusreengineering__minecraft-lunar`,
  `git-0n4u__lunar-unlocker`.

**Verification gaps / no-data:** Discord/Reddit API not accessible (no verified community leak chatter found);
no public deobfuscation or mappings for 2.23.41; `LunarClient/Launcher` is private; launcher v3.8.9 exact
changelog body not exposed in fetched changelog snapshot; `lunar-protocol` has no license file; all binary
release assets deliberately not downloaded or run.
