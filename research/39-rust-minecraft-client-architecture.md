# 39 - Rust Minecraft clients: how the real ones were made, and what 1.8.9 would cost us

Tags: `[WEB]` = fetched from the source, URL + access date **2026-12-18**; `[INFERRED]` = my reading, not stated by a source.
Short repo forms expand to `https://github.com/<owner>/<repo>`. All web sources accessed 2026-12-18.

---

## 0. Verdict at a glance

| Question | Answer |
|---|---|
| Has anyone written a full Minecraft client in Rust? | Yes - Pomme (Java Edition, Vulkan), Horizon (Java Edition, wgpu), Cinnabar (Bedrock, Bevy/wgpu). All are multi-year, many-crate efforts. `[WEB]` |
| Does any of them support 1.8.9? | No. Pomme's range starts at 1.20; Azalea, Valence and Horizon are single-version (latest). `[WEB]` |
| Is 1.8.9 protocol *harder* than modern? | No - it is much smaller (47 vs 777, no Configuration state, no registry sync, no palettes, no data components). It is *less supported*: no Rust crate targets it, so we write the codec. `[INFERRED]` |
| Is a 1.8.9 Rust client feasible for us? | Yes technically. Minimum viable (join, render, walk) is a 3-5 month single-dev build; a playable client is 10-16 months. Beating the JVM path on features is a multi-year fight. `[INFERRED]` |
| Should we drop the agent+JVM architecture? | No. The JVM path already delivers every vanilla behaviour, mods, anti-cheat compatibility and our whole HUD/cosmetics pipeline. A Rust client buys renderer ownership and JVM-free distribution, and forfeits the 1.8.9 mod ecosystem. `[INFERRED]` |

---

## 1. The projects, one block each

### 1.1 Pomme - `PommeMC/Client`, `pomme.rs` `[WEB]`

- **Kind:** full Java Edition client, GPL-3.0-or-later, Vulkan renderer, Windows/macOS/Linux plus Android/iOS shells. Rust toolchain pinned nightly in `rust-toolchain.toml`.
- **Version strategy:** native version is **26.3 (protocol 777)**; it joins **1.20 through 26.3** by translating every other version's wire to 26.3. `version.rs` defines `NATIVE`, an `EMBEDDED` table (per-version `protocol-*.json`, `registries-*.json`, `entity-serializers-*.json`, `known-packs-*.json`), and a `TRANSLATED: &[i32]` list that gates what is joinable. Its own test asserts `from_name("1.8.9").is_none()`.
- **Workspace:** `pomme-client` (game), `pomme-protocol` (packet tables, registries, version), `pomme-auth`, `pomme-text`, `pomme-block`, `pomme-item`, `pomme-registry`, `pomme-install`, `pomme-dirs`, `pomme-relay`, `pomme-singleplayer`, `pomme-gpu-allocator`; `tools/protogen`, `tools/blockgen`, `tools/typegen`, `tools/ingame-test`.
- **Protocol layer:** `pomme-protocol/src/{packets,codec,wire,login,configuration,lifecycle,status,chunk,section,entity_data,registries,version}.rs`; the client side has a matching `pomme-client/src/net/*_wire.rs` per packet family plus `handler.rs` and a `net/translate/` tree.
- **Rendering:** Vulkan through **pyronyx** ("Better Vulkan bindings for Rust", MIT, `0.5.1+1.4.363`), GLSL shaders, chunk meshing, GPU frustum and cave-occlusion culling, smooth lighting, particles, weather.
- **UI:** own UI module drawn in Vulkan - HUD, chat, menus, pause, options, server list, world list.
- **Auth:** `pomme-auth` with `browser.rs`, `device_code.rs`, `store.rs`; MSA sign-in from the menu, tokens in the OS keyring.
- **Singleplayer:** embeds **SteelMC**, a Rust server, linked in-process (that crate is AGPL-3.0-or-later).
- **Threading:** tokio for networking (workspace dep), winit event loop in `app/`, separate audio (OpenAL Soft) and chunk work. `[INFERRED]` for the thread split, `[WEB]` for tokio/winit/OpenAL.
- **Testing:** scripted in-game tests against a real vanilla 26.3 server with screenshots, plus a wire corpus (`net/wire-fixtures`, `net/wire_tests.rs`).
- **Not implemented / out of scope:** Java mods (it is its own client), GPL-compatible ecosystem only.

### 1.2 Horizon - `horizon-rust/horizon`, fork `kkerneldev/Elyhorizon` `[WEB]`

- **Kind:** Minecraft Java Edition **26.3 rewritten from scratch**, LGPL-3.0-or-later, wgpu renderer, launcher in a separate workspace.
- **Version strategy:** one version per build. `research-lock.json` pins the version; `docs/version-ports.md` states "Supporting two Minecraft versions in one build is out of scope."
- **Workspace:** ~100 crates. Client: `horizon-client` (gameplay + exe + dedicated server), `horizon-client-lib`, `horizon-client-render`, `horizon-client-core`, `horizon-client-input`, `horizon-client-gameplay`; world: `horizon-world`, `horizon-chunk-store`, `horizon-chunk-codec`, `horizon-chunk-native`; protocol: `horizon-protocol`; assets: `horizon-assets`, `horizon-prepare`; platform/modding: `horizon-mod-*` (~20 crates), `horizon-optifine`, `horizon-polytone`, `horizon-shaders`, `horizon-shader-api`; server: `horizon-server`, `horizon-anticheat`, `horizon-chat-filter`; plus `horizon-ctl`, `horizon-mcp`, `horizon-bots`, `horizon-perf*`, `horizon-theme`, `horizon-platform`, `horizon-hooks`, `horizon-game`, `horizon-official`. `launcher/` is its own workspace.
- **Protocol layer:** `horizon-protocol` owns protocol **777**: codecs, framing, encryption, `packets/{handshake,status,login,configuration,play}.rs`, `entity_data.rs`, generated `ids.rs`.
- **World/chunks:** `horizon-world` (NBT, regions, worldgen, level behaviour, datafixers), `horizon-chunk-store` (opaque records over a VFS), `horizon-chunk-codec` (native delta frames), `horizon-chunk-native` (opt-in SaveDir backend). `streaming.rs` is a worker pool for generate, light and mesh.
- **Rendering:** wgpu with patched `wgpu-hal`/`naga`, WGSL shaders, GPU occlusion culling, LOD, HDR, translucency, shader packs.
- **UI:** vanilla's screens ported, plus Horizon's own settings pages drawn in a design system.
- **Auth:** the launcher owns Microsoft sign-in (`docs/microsoft-account.md`, device-code flow); the game joins online-mode servers. Elyhorizon swaps in Ely.by browser sign-in. `[WEB]`
- **Mods:** WebAssembly (wasmtime) and native mods, NeoForge-shaped hook vocabulary, a stable mod API with generated surface reports.
- **Not implemented / out of scope:** Java mod loading, multiple MC versions per build. Java Edition 26.3 assets are never committed; `horizon-prepare` builds `.local/horizon-client/26.3` from the player's own install by running Java exporters.

### 1.3 Cinnabar - `cinnabar-mc/cinnabar` `[WEB]`

- **Kind:** Minecraft **Bedrock Edition** client, Bevy + wgpu in Rust, PolyForm Noncommercial 1.0.0.
- **Architecture:** Rust client owns everything visible; a **Go core** (`bedrock-core`, gophertunnel) owns Xbox auth, encryption, RakNet and NetherNet, talking to Rust over a local socket. "Rust never implements Xbox authentication, encryption, RakNet or NetherNet."
- **Workspace:** `app` (`cinnabar`), client adapters (`client-state`, `client-runtime`, `client-session`, `client-shell`, `client-interaction`, `client-ui`, `client-presentation`, `client-audio`, `client-extensions`), game state (`world`, `client-world`, `chunk-pipeline`, `far-terrain`, `inventory`, `player-state`, `gameplay`, `sim`, `semantic-input`), protocol (`bridge`, `protocol`, `protocol-ids`), packs (`resource-pack`, `pack-json`, `zip-footer`, `pack-compiler`, `pack-runtime`, `shaderpack` including OptiFine/Iris shader translation to naga), rendering (`meshing`, `render-api`, `render-model`, `render-scene`, `render`), UI (`ui`, `json-ui`, `ui-engine`, `ui-screens`, `oreui`, `mod-ui`), launcher and services, mod host with WASM guests.
- **Assets:** `make assets` fetches Mojang's EULA-gated `bedrock-samples` and compiles carriers into ignored `.local/`; nothing Mojang is committed.
- **Not implemented / out of scope:** no anti-cheat guarantee - its README warns servers may flag or ban a non-vanilla client; extensions are off by default.

### 1.4 Azalea - `azalea-rs/azalea` `[WEB]`

- **Kind:** protocol/client **library** for bots and tools, MIT, `0.17.0+mc26.4.1`, currently Minecraft **26.4.1**.
- **Version strategy:** latest only. The README lists "Supporting multiple versions of Minecraft at the same time" as an explicit non-goal, pointing at `azalea-viaversion`. `azalea-protocol`'s docs say the same: "Only the latest Minecraft version is supported."
- **Crates:** `azalea` (facade), `azalea-client` (ECS client), `azalea-protocol` (`connect.rs`, `read.rs`, `write.rs`, `key_exchange.rs`, `packets/`, `account/`), `azalea-auth`, `azalea-world`, `azalea-entity`, `azalea-physics`, `azalea-inventory`, `azalea-chat`, `azalea-buf` (serialization macros), `azalea-codec`, `azalea-registry`, `azalea-language`, `azalea-brigadier`, `codegen`.
- **ECS:** Bevy ECS `0.20.1` with the `multi_threaded` feature; tokio for networking. `[WEB]` for versions, `[INFERRED]` for tokio runtime split.
- **Crypto/compression deps:** `aes`, `cfb8`, `flate2` (zlib-rs), `rsa`, `sha1`, `sha2`, `x25519-dalek`, `hmac-sha256`, `simdnbt` (git).
- **Not implemented / out of scope:** graphics (README points at the separate `azalea-graphics`), Bedrock, multi-version. The README itself warns many parts are unfinished.

### 1.5 Server-side reference `[WEB]`

- **Valence** (`valence-rs/valence`): a Rust framework for Java servers on **Bevy ECS**, MIT, latest version only - "Support for multiple versions at once is not planned", use ViaBackwards with a proxy for old clients. Ships auth, encryption, compression, chunks, entities, inventories, NBT (`valence_nbt`), proxy support (Velocity/BungeeCord).
- **Pumpkin** (`Pumpkin-MC/Pumpkin`): full server in Rust, GPLv3, Java + Bedrock (WIP), multithreaded, encryption/compression, world save/load, plugins.
- **FerrumC** (`ferrumc-rs/ferrumc`): full server for **1.21.8 (772)**, multithreaded, custom ECS. `[WEB]`

---

## 2. Version strategy: three camps

| Camp | Projects | Mechanism | What it costs |
|---|---|---|---|
| **Single version, regenerate** | Azalea, Valence, Horizon, Cinnabar, Pumpkin | One target version. Packet ids/tables are code-generated from vanilla data or decompiled source. | Every MC release is a migration. One code path, deep parity. |
| **Translate to native** | Pomme | Native 26.3; per-version tables generated from each version's decompiled source; other versions' wire translated up to native. | One game path, N tables to maintain. `TRANSLATED` gates joinability. |
| **Proxy** | Azalea (`azalea-viaversion`), Valence (ViaBackwards) | External Java proxy rewrites the protocol. | Zero client work, extra hop, proxy is the compatibility ceiling. |

For a 1.8.9 client, the first camp is right: pin **47** and never build a version framework. Translating 47 to a modern native version is ViaVersion's job and ViaVersion is a very large Java codebase. `[INFERRED]`

---

## 3. The hard problems and how they were solved

| Problem | What the projects did |
|---|---|
| **Version differences** | Pomme: generated per-version JSON tables + wire translation (`version.rs`). Horizon: `tools/version_port.py` pipeline - detect Mojang release, download, diff jars/classes, regenerate data-driven tables, run every parity harness, file ranked issues (`docs/version-ports.md`). Azalea/Valence: one version, proxy for the rest. |
| **Login / auth** | MSA device-code or browser flow, token store in the OS keyring (Pomme `pomme-auth`), launcher-owned sign-in (Horizon), Go core-owned Xbox auth (Cinnabar), `azalea-auth` + account dir (Azalea). Every project keeps auth out of the game loop. |
| **Resource-pack assets** | Never commit Mojang files. Pomme installs assets; Horizon's `horizon-prepare` runs Java exporters against the player's own jar; Cinnabar downloads the public Bedrock samples after EULA acceptance; Azalea ships registry tables, not artwork. |
| **Chunk meshing performance** | Worker pools (Horizon `streaming.rs`: generate/light/mesh), GPU culling (Pomme: frustum + cave occlusion), LOD (Horizon), dedicated chunk pipeline crates with bounded residency (Cinnabar). |
| **Entity interpolation** | ECS with per-tick position updates and client-side smoothing; Azalea's `azalea-entity` plus world crate is the cleanest small example of the model. |
| **Sound** | OpenAL Soft (Pomme), `cpal` (Horizon), a client-audio crate with sound admission (Cinnabar); sound-event tables generated from vanilla data. |
| **Fonts** | Vanilla bitmap font sheets ported (Horizon `font.rs`), pack font compiler with native rasterization (Cinnabar), a dedicated text crate (Pomme `pomme-text`). |
| **GUI** | Reimplementing vanilla's screens. Horizon ports them 1:1; Cinnabar renders Bedrock's JSON-UI from packs with an OreUI theme; Pomme draws its own in Vulkan. |
| **Shaders** | Horizon has its own WGSL shader-pack API *and* OptiFine/Polytone pack readers; Cinnabar translates Java OptiFine/Iris shader packs to naga modules in an isolated worker. |
| **Controllers** | Pomme supports desktop controllers and touch controls; Horizon has gilrs bindings, glyphs, DualSense output; Cinnabar has a device-independent `semantic-input` layer. |
| **Anti-cheat / server compatibility** | Azalea makes "Don't flag anti-cheats" an explicit goal and its CONTRIBUTING says to test physics/packet changes against GrimAC and vanilla decomp. Cinnabar warns it may be flagged. |

---

## 4. What a 1.8.9 client would need

### 4.1 The 1.8.9 protocol, exactly `[WEB]` `mc-packet-reference.netlify.app/1.8.9`

Minecraft **1.8.9 = protocol 47**. Four states plus play:

| State | Direction | Count | Notes |
|---|---|---|---|
| Handshaking | serverbound | 1 | `0x00` handshake: protocol version, server address (may carry BungeeCord forwarding fields), port, next state. |
| Status | 2 each way | - | request `0x00` / ping `0x01`; response `0x00` / pong `0x01`. |
| Login | serverbound 2 | `0x00` Login Start, `0x01` Encryption Response | |
| Login | clientbound 4 | `0x00` Disconnect, `0x01` Encryption Request, `0x02` Login Success, `0x03` Enable Compression | No Configuration state - play starts right after Login Success. |
| Play | serverbound **23** | `0x00` Keep Alive … `0x19` Resource Pack Status | |
| Play | clientbound **71** | `0x00` Keep Alive … `0x49` Update Entity NBT | |

Facts that matter:

- **No Configuration state** (added 1.20.2), **no registry data** (1.20.5), **no data components** (1.20.5), **no login plugin request** (1.13), **no secure chat** (1.19), **no paletted chunk sections** (1.13), **no chunk section block-entity arrays**, **no Transfer packet**.
- **Login:** server sends RSA public key (X.509 DER) + verify token + server id string; client replies with the encrypted shared secret and token; traffic becomes **AES-128-CFB8**. Mojang session join is `sha1(serverId + sharedSecret + publicKey)` sent to the session server with the access token. Set Compression then enables **zlib** framing (1.8 default threshold is usually 256). `[WEB]` for the flow, `[INFERRED]` for the hash/threshold details.
- **Play ids are flat and numeric per state** - no registry-keyed dispatch. Every packet's fields are hand-written: Join Game, Chunk Data `0x21`, Map Chunk Bulk `0x26`, Player Position & Look `0x08`, Spawn Player `0x0C`, Entity `0x14`-`0x19`, Entity Metadata `0x1C`, Block Change `0x23`, Multi Block Change `0x22`, Window Items `0x30`, Sound Effect `0x29`, Plugin Message `0x3F`, Resource Pack Send `0x48`.
- **Chunk Data** is a bitmask of 16³ sections, ground-up-continuous flag, zlib payload. Each section is block count + 4096 block shorts + metadata nibbles + block-light nibbles + sky-light nibbles, then 256 biome bytes when ground-up. `[WEB]` for the packet's documented shape; the byte layout is the well-known 1.8 format `[INFERRED]`.
- **Item stacks** are `short id, byte count, short damage, NBT`; **entity metadata** is the 1.8 DataWatcher (`(index<<5)|type` header + value); **keep-alive** carries an int id.
- **"No ToNetty in modern form":** 1.8.9's Netty pipeline lives in obfuscated, hand-rolled codec classes; modern versions have named `PacketEncoder`/`PacketDecoder` and registry-aware codecs. The *wire* (varint length prefix, zlib, AES-CFB8) is the same idea in both. `[INFERRED]`
- **In the wild:** 1.8.9 servers are usually behind BungeeCord or Velocity (forwarding fields in the handshake address), Forge servers expect `FML|HS` plugin handshake, and PvP servers run their own anticheats. A client that speaks clean 47 still gets kicked by these. `[INFERRED]`

### 4.2 Crates that help

| Job | Crate | Honest note |
|---|---|---|
| Wire primitives, framing, AES-CFB8, zlib | `mc_protocol` 2.5.0 | Version-agnostic primitives, MSRV 1.89. Good base. `[WEB]` docs.rs |
| Full 1.8.9 packet set | **none** | `azalea-protocol` and `valence_protocol` are latest-version-only by policy. Use them as *reference*, not dependencies. `[WEB]` |
| Old-version codec shape reference | `mcproto-rs` | Ships a 1.7.10 implementation; same era, useful as a map. `[WEB]` |
| Compression | `flate2` (zlib) | |
| Encryption | `aes` + `cfb8` | AES-128-CFB8 |
| RSA key exchange | `rsa` (pkcs1v15) | Same choice as Pomme and Azalea |
| Hashing | `sha1`, `sha2` | Session join, MSA |
| MSA | `minecraft-msa-auth` 0.5.0 | Exists and works, but we already own `ojbs-accounts` - reuse it. `[WEB]` crates.io |
| NBT | `simdnbt` / `fastnbt` / `quartz_nbt` / `valence_nbt` | 1.8 NBT is plain and small |
| JSON, text | `serde`, `serde_json` | Chat components + 1.8 `§` legacy codes |
| Render | `wgpu`, `winit`, `glam`, `bytemuck` | Horizon is the wgpu proof |
| Assets | `zip`, `png`, `ab_glyph`/`fontdue`, `lewton` | 1.8 pack format 1 |
| Audio | `cpal` / `rodio` | |
| Threads | `rayon`, `crossbeam-channel`, `tokio`, `bytes` | |

### 4.3 What must be written

The **47 packet crate** (ids, fields, codec, compression, encryption), the **session join**, the **1.8 chunk decoder** (0x21/0x26), the **1.8 resource-pack pipeline** (blockstate → variant → model → element/face/UV/rotation, item models, texture atlas, `.mcmeta` animation), the **mesher + smooth lighting**, the **wgpu renderer** (chunks, entities, hand, 2D GUI batch), **font rendering** (bitmap font + legacy colour codes), **local physics/collision** against 1.8 block AABBs, **entity tracking + interpolation**, **inventory/menu sync**, **scoreboard/tab/chat**, **sound events**, and every menu screen.

---

## 5. Feasibility, honestly

### 5.1 Effort

| Milestone | Scope | One strong dev | Team of 3 | Evidence basis |
|---|---|---|---|---|
| M0 headless join | protocol crate, MSA join, chunk decode, chat, keepalive, no renderer | 4-8 weeks | 3-4 weeks | Protocol is small; auth already exists in `ojbs-accounts`. `[INFERRED]` |
| M1 "Rust client that joins 1.8.9 and renders" | M0 + wgpu chunk renderer, atlas, mesher, local player, movement, camera, F3 | 3-5 months | 6-10 weeks | Comparable to Azalea's first client years minus graphics; Pomme/Horizon are far beyond. `[INFERRED]` |
| M2 playable | entities/players, inventory, chat UI, scoreboard, sounds, menus, server list, settings | 10-16 months | 5-8 months | `[INFERRED]` |
| M3 vanilla parity | all screens, resource packs, shaders/pack formats, edge cases, anticheat-safe movement | 2-3 years | 12-18 months | Pomme and Horizon are multi-year many-contributor efforts. `[INFERRED]` |
| M4 Lunar parity | mods, cosmetics, HUD ecosystem, accounts, launcher | Not a client problem alone | - | Lunar's value is the ecosystem, not the renderer. `[INFERRED]` |

### 5.2 Minimum viable build

1. `ojbs-proto189` crate: framing, zlib, AES-CFB8, all 47-state packets as typed enums with ser/de.
2. Auth: reuse `ojbs-accounts` MSA tokens; session join; server list ping.
3. World: 0x21/0x26 decode into 16³ sections of `u16` block ids; biome array.
4. Assets: read the user's 1.8.9 jar + assets index; parse pack format 1; build atlas.
5. Mesh: per-section face culling against neighbours, AO/lightmap, greedy merge optional.
6. Render: wgpu, one pipeline per pass (chunk opaque/cutout/translucent, entities, hand, HUD), frustum cull.
7. Player: send position/look at 20 Hz, accept server corrections, AABB collision from block shapes.
8. UI: chat, F3, crosshair, hotbar, pause, server list.
9. Entities: tracked entities as boxes/billboards with interpolation; skins by texture download.
10. Config + logging.

### 5.3 Ten risks

1. **Asset/model pipeline** - 1.8 blockstate/model JSON, variants, weighted lists, UV and tint indexes is weeks of work and every visual bug hides there.
2. **Meshing performance and lighting parity** - smooth lighting and AO matching 1.8 is fiddly; naive meshers tank frame time on big servers.
3. **Anti-cheat compatibility** - movement packets, transaction ordering and timing must look vanilla or PvP servers kick/flag us.
4. **Server ecosystem quirks** - BungeeCord forwarding, Forge `FML|HS`, plugin channels, broken packets, custom keep-alives.
5. **Entity/player rendering** - skins, 1.8 models, animation states, nametags, held items, interpolation.
6. **UI surface** - inventory, crafting, furnaces, signs, scoreboards, tab, chat: a huge amount of tedious screen code.
7. **Sound and pack formats** - legacy `sounds.json`, `.ogg`, pack overlays, animated textures.
8. **Auth edge cases** - token refresh, multiple accounts, session contention with the launcher, legacy UUID quirks.
9. **Product gap** - no Lunar/Forge mods, no OptiFine shaders, no Lunar cosmetics unless we rebuild all of it; most 1.8.9 players use those.
10. **Maintenance** - every server plugin and every 1.8.9 quirk becomes ours to fix; the JVM path gets Mojang's bug fixes for free.

### 5.4 How our agent+JVM architecture compares

| | Today: Rust launcher + JVMTI agent + JVM 1.8.9 | Full Rust 1.8.9 client |
|---|---|---|
| **Gets for free** | The entire game: world, chunks, entities, GUI, sound, resource packs, OptiFine/shaders, Forge/Lunar mods, anti-cheat compatibility, every server quirk. Plus our launcher, `ojbs-accounts`, cosmetics, HUD overlay, decompiler. | Nothing. Every subsystem above is ours. |
| **Can do that the other can't** | HUD/cosmetics/agent hooks in days; ship without reimplementing Minecraft. | Own renderer, own frame pacing, Vulkan/HDR, no JVM, cross-platform, full control of the main loop. |
| **Can never do** | Replace the renderer (only hook GL); remove the JVM; work without a Minecraft install. | Load Lunar/Forge mods; match 1.8.9's quirks without years of work; reuse the Lunar ecosystem. |
| **Time to the next feature** | Days. | Months. |

The rational shape is what we already have: JVM client as the compatibility floor, Rust for everything around it (launcher, accounts, HUD, cosmetics, tooling). A Rust client is a long-term platform bet, not the next milestone.

---

## 6. What to steal - ten concrete decisions

1. **Native-version-first, translate the rest** (Pomme `version.rs`): pin 1.8.9/protocol 47 as native and refuse to grow a multi-version framework. A `TRANSLATED` list that gates joinability is a cheap, honest boundary.
2. **Generate packet tables from the vanilla decomp, embed them as data** (Pomme `tools/protogen`, `EMBEDDED` JSON): ids and field tables become data files the codec reads, so a 1.8.9.x patch is a regeneration, not a refactor.
3. **Wire types separate from state application** (Pomme `net/*_wire.rs` + `handler.rs`): `ojbs-core` should keep a pure codec layer that never touches game state, and a handler that does.
4. **A wire corpus of real captures with golden tests** (Pomme `net/wire-fixtures`, `wire_tests.rs`): capture 1.8.9 traffic once, replay it forever. This is the single best defence against silent protocol drift.
5. **Headless mode plus scripted in-game tests against a real server with screenshots** (Pomme `headless.rs`, `tests/ingame`): our JVM launcher makes this nearly free - we can spin a real 1.8.9 server and diff renders.
6. **Parity harness: Java oracle vs Rust probe** (Horizon `tools/test_*_parity.py` + `Vanilla*Oracle.java`): we already run a JVM, so vanilla's own classes can be the oracle for our Rust maths, physics and codecs.
7. **Bevy ECS for client state - or a single `Game` struct with per-feature `impl` blocks** (Azalea/Cinnabar use Bevy ECS; Horizon uses `Game` + `game/<feature>.rs`): pick one deliberately and document it, because changing later is the expensive mistake.
8. **Never commit Mojang assets; prepare from the user's install** (Horizon `horizon-prepare`, Cinnabar `make assets`, our `ASSETS-LOCAL-ONLY.md`): keeps the repo shippable and honest about the EULA.
9. **Layers enforced by a script, not by review** (Horizon `tools/check_layers.py` + `layers.json`, Cinnabar `tools/architecture/policy.toml`): our `ojbs-*` workspace is the same shape; encode which crate may depend on which and fail CI.
10. **Explicit non-goals in the README, and one version policy stated publicly** (Azalea's Non-goals section; Valence's "multiple versions not planned"; Horizon's "out of scope"): it kills scope debates before they start.

Two smaller ones worth keeping: a **separate `*_auth` crate** with browser and device-code flows and an OS-keyring store (Pomme), and **assets/ephemera always in an ignored `.local/`** with a `prepare` step (Horizon).

---

## Sources

- `[WEB]` https://github.com/PommeMC/Client - README, Cargo.toml, pomme-protocol/src/version.rs, pomme-client/src listing, CONTRIBUTING.md, pomme-auth/src listing. 2026-12-18
- `[WEB]` https://pomme.rs and https://pomme.rs/downloads - Vulkan renderer, downloads. 2026-12-18
- `[WEB]` https://github.com/horizon-rust/horizon - README, Cargo.toml, docs/README.md, docs/architecture.md, docs/layers.md, docs/version-ports.md, AGENTS.md. 2026-12-18
- `[WEB]` https://github.com/kkerneldev/Elyhorizon - README, docs/native-client.md. 2026-12-18
- `[WEB]` https://github.com/cinnabar-mc/cinnabar - README, docs/architecture/workspace.md. 2026-12-18
- `[WEB]` https://github.com/azalea-rs/azalea - README, Cargo.toml, azalea-protocol/src listing, CONTRIBUTING.md. 2026-12-18
- `[WEB]` https://github.com/valence-rs/valence - README. 2026-12-18
- `[WEB]` https://github.com/Pumpkin-MC/Pumpkin - README. 2026-12-18
- `[WEB]` https://github.com/ferrumc-rs/ferrumc - README / CLAUDE.md excerpt via search. 2026-12-18
- `[WEB]` https://mc-packet-reference.netlify.app/1.8.9 - 1.8.9 protocol 47 packet index, login-client and play-client pages. 2026-12-18
- `[WEB]` https://crates.io/api/v1/crates/pyronyx - Vulkan bindings, 0.5.1+1.4.363, MIT. 2026-12-18
- `[WEB]` https://crates.io/api/v1/crates/minecraft-msa-auth - 0.5.0. 2026-12-18
- `[WEB]` https://docs.rs/crate/mc_protocol - protocol primitives, AES-128-CFB8, zlib, MSRV 1.89. 2026-12-18
- Local: `research/01-protocol-dossier.md` (Lunar/Apollo channel details), `ASSETS-LOCAL-ONLY.md` (asset policy).
