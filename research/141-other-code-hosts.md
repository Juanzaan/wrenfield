# 141 — Non-GitHub code hosts: Lunar / 1.8.9 client code sweep

**Date:** 2026-12-19. **Scope:** public material only on GitLab, Gitee, Codeberg, Bitbucket, SourceForge,
GitBook-style docs, SpigotMC resources, MCP forums/archives and the MinecraftForum archive. **Writes:** this
file only. **Scratch:** `%TEMP%\swarm\sweep141\` (text/JSON/source only; nothing executed).

**Read first to avoid duplicates:** `54-web-harvest-lunar-one`, `88-intel-lunar-ecosystem`,
`89-intel-oss-clients`, `92-intel-cosmetics-chat`, `105-intel-apollo-plugins`, `138-unofficial-sources`.
`138` already touched Codeberg and SpigotMC; this file verifies those leads and goes deeper per host.

Tags: `[WEB]` = read from the public page/API in this sweep; `[LOCAL]` = artifact saved in scratch and read
here; `[INFERRED]` = my deduction; `no-data` = searched, nothing found.

---

## 0. Headline

1. **Codeberg is the only non-GitHub host with real Lunar client code.** Four projects matter:
   `afterlike/Moonlight` (Forge 1.8.9, client-side Apollo handshake + Lunar websocket peer detection +
   launcher version fetch), `earthsworth/lunar-api` (a third-party Lunar backend implementing the
   authenticator/cosmetics/emotes/jams/friends/Styngr services), `earthsworth/celestial` (FOSS Lunar
   launcher) and `Candicey/2TQCL` (Lunar Client Qt 2 launcher injector + agent patches). `[WEB]`
2. **GitLab is second.** It carries the Celestial launcher's earlier home, the `weave-mc/weave` mod loader
   (Lunar 1.8 supported), two Weave mods for Lunar (`Candicey/Celestial`, `candicey-weave/cracked-account`)
   and one 1.8.9 Forge PvP client (`cubewhy/LiquidLunar`). `[WEB]`
3. **`Moonlight` is the highest-value find for us.** It is a working public 1.8.9 implementation of the
   *client side* of Apollo: `PlayerHandshakeMessage`, the `mod_status` map with real Lunar option keys,
   channel registration, and the Lunar websocket login/heartbeat. Its launcher code also documents the
   `/launcher/launch` request body and a range-read trick for pulling `lunarBuildData.txt` out of
   `lunar.jar` without downloading the whole jar. `[LOCAL]`
4. **Gitee, Bitbucket, SourceForge and GitBook produced no Lunar code.** Gitee has one 1.8.9 MCP config
   repo; Bitbucket has nothing Lunar; SourceForge only rehosts Lunar's official installer; no Lunar GitBook
   was found. Details in §7. `[WEB]`
5. **MCP forums/archives are not Lunar, but they are the 1.8.9 mapping source.** MCPBot exports for 1.8.9
   survive at `mcp.zeith.org` and `mcpbot.unascribed.com`, plus `mcp.golde.org`. Useful for any 1.8.9
   decompile work. `[WEB]`
6. **MinecraftForum archive has no Lunar code threads.** Only support threads with Lunar stack traces,
   plus ordinary MCP 1.8.9 setup threads. `[WEB]`

No project on these hosts publishes Lunar's real client source. The source-level Lunar trees remain the
GitHub ones already documented in `54`/`88`; what is new here is independent client-side and backend
reimplementations.

---

## 1. Codeberg

Codeberg API metadata and selected source files were downloaded into scratch (see §9). Repo pages
themselves refused the fetch tool, so contents were read from the API and raw files. `[WEB]` + `[LOCAL]`

### 1.1 `afterlike/Moonlight` — 1.8.9 Apollo client-side implementation (top find)

- URL: https://codeberg.org/afterlike/Moonlight
- Description: "A Forge 1.8.9 mod that spoofs a Lunar Client connection by implementing the Apollo protocol". `[WEB]`
- License: **GPL-3.0** (README). Codeberg API returns no license object; the README is the statement. `[WEB]`
- Last update: **2026-04-12** (`12f31f9` "feat: randomize mod status seed per installation to prevent
  fingerprinting"; API `updated_at` 2026-04-12T15:13:21+02:00). `[WEB]`
- Size: 36 files in the tree (`moonlight-tree.json`). `[LOCAL]`
- Contents (verified from source):
  - `apollo/ApolloHandler.java` — registers five channels and sends the handshake. `[LOCAL]`
  - `apollo/ModStatusGenerator.java` — deterministic per-UUID `mod_status` map built from real Lunar
    option keys. `[LOCAL]`
  - `peers/{WSClient,SubscriptionManager,PeerRegistry,PeerData}.java` and `peers/auth/AuthClient.java` —
    Lunar websocket connection, JWT auth, cosmetic subscription, heartbeat. `[LOCAL]`
  - `version/VersionFetcher.java` + `MoonlightConfig.java` — launcher API and jar build-data extraction. `[LOCAL]`
  - `platform/mixin/...` for Forge/FML handshake interception. `[LOCAL]`
- What we can take (facts and shapes, not GPL code):
  - **Handshake shape:** `PlayerHandshakeMessage{minecraft_version{MinecraftVersion.enum="v1_8"},
    lunar_client_version{LunarClientVersion.git_branch="master", git_commit=<build hash>,
    semver="v<version>"}, embedded_checkout_support=EMBEDDED_CHECKOUT_SUPPORT_WINDOW, mod_status{...}}`
    packed as `Any` into `lunar:apollo` via a `C17PacketCustomPayload`. `[LOCAL]`
  - **Channel set registered in `REGISTER`:** `lunar:apollo`, `apollo:json`, `lunarclient:pm`,
    `badlion:timers`, `transfer:channel`, NUL-separated. `[LOCAL]`
  - **`mod_status` keys are Lunar's real option keys**, e.g. `cooldowns.enabled`, `direction-hud.enabled`,
    `waypoints.enabled`, `radio.enabled`, `team-view.enabled`, `hitbox.<type>-line-color`,
    `nametag.nametag-background-opacity`, `chat.chat-height`, `zoom.variable-zoom`. This is an independent
    cross-check of the option registry from `54`/`88`. `[LOCAL]`
  - **Websocket:** `wss://websocket.lunarclientprod.com/game`, header `Accept: application/x-protobuf`,
    service names `lunarclient.websocket.cosmetic.v2.CosmeticService` and
    `lunarclient.websocket.heartbeat.v1.HeartbeatService`, 60 s heartbeat, 2 s→30 s exponential backoff,
    JWT supplied by a fetcher callback. `[LOCAL]`
  - **Launcher API:** `POST https://api.lunarclientprod.com/launcher/launch` with
    `{hwid:"0", hwid_private:"0", os, arch, launcher_version:"3.3.3", version:"1.8.9", branch:"master",
    launch_type:"OFFLINE", installation_id:<uuid>, os_release, module:"lunar"}` and
    `User-Agent: LunarClient/3.3.3`; response `launchTypeData.artifacts[]` contains `lunar.jar`. Then a
    HEAD for length and HTTP Range reads over the ZIP EOCD/central directory to extract
    `lunarBuildData.txt` (`lunarVersion`, `fullGitHash`) without downloading the jar. `[LOCAL]`
  - Caveat: the project's README calls it a spoof; the values are copied from the real launcher API, so
    treat endpoints as verified protocol facts and the "realistic" mod-status values as plausible, not
    authoritative.

### 1.2 `earthsworth/lunar-api` — third-party Lunar backend

- URL: https://codeberg.org/earthsworth/lunar-api
- License: **AGPL-3.0** (README/description). Updated **2025-12-26**, 5 stars, 346 commits, 1.6 MiB,
  Java/Kotlin. `[WEB]`
- Contents: "A 3rd-party LunarClient backend implementation inspired by Solar-Sockets". README status:
  authenticator, cosmetics, emotes, jams, conversation & friends, Styngr API, game metadata implemented;
  launcher metadata pending. Java websocket backend under `src`, dashboard frontend, OpenAPI at `/api-docs`. `[WEB]`
- What we can take:
  - A **local Lunar-compatible server** for testing our Rust client and Java helper. The documented JVM
    overrides are exactly the service-override hooks noted in `88` §5:
    `-DserviceOverrideAuthenticator=ws://127.0.0.1:8080/ws/auth`,
    `-DserviceOverrideAssetServer=ws://127.0.0.1:8080/ws`,
    `-DserviceOverrideApi=http://127.0.0.1:8080/api/lunar`,
    `-DserviceOverrideStyngr=http://127.0.0.1:8080/api/styngr`. `[WEB]`
  - A second implementation of the authenticator handshake and cosmetic push shape, independent of
    `ohlunaaa/lunar-protocol` (proto dump) and of the Prometheus patches.
  - AGPL network copyleft: use as a test oracle, do not copy into our distributed code.

### 1.3 `earthsworth/celestial` — FOSS Lunar launcher

- URL: https://codeberg.org/earthsworth/celestial (GitLab mirror `cubewhy/celestial`, GitHub `CubeWhyMC/celestial`).
- License: **GPL-3.0**. Updated **2026-04-25**, 13 stars, 799 commits, 11 tags, 2.9 MiB, Kotlin 85.4% / Java 14.5%. `[WEB]`
- Contents: open-source Lunar launcher with all Lunar-supported versions on one JRE, external browser login,
  custom API endpoints, Java agent injection, Weave support, version JSON dump and offline launch. `[WEB]`
- What we can take: launcher version resolution and per-version JSON handling, java-agent injection path,
  Weave attach flow, offline launch. Compare against `research/85-launcher-parity-matrix.md`. GPL: ideas only
  unless we accept the license.

### 1.4 `Candicey/2TQCL` — Lunar Client Qt 2 (launcher injector + agent)

- URL: https://codeberg.org/Candicey/2TQCL
- License: no license in Codeberg metadata; README footer points at upstream `Nilsen84/lcqt2` LICENSE. Updated
  **2024-12-03**, branch `master`. `[WEB]`
- Contents: continuation of `lunar-client-qt`, three components: a Rust injector that patches the launcher's
  JavaScript, a GUI, and a Java agent implementing game patches. README lists the agent patches: cosmetics
  unlocker, cracked account, FPS spoof, freelook, no hit delay, staff mods (X-Ray), plus internal panorama and
  GeckoLib debug tools. Requires Java 17. `[WEB]`
- What we can take: the injector/agent split and the patch list as a checklist for what a Lunar launcher can
  modify; not the code (no clear license).

### 1.5 `strangerrrrs/client-spoofer` — 1.8.9 client brand/version spoofer

- URL: https://codeberg.org/strangerrrrs/client-spoofer
- License: not stated in the README or API metadata in this sweep (check before reuse). Updated
  **2026-11-30**. `[WEB]`
- Contents: Ornithe/Fabric 1.8.9 mod with Lunar Client, OneClient, Essential and LabyMod profiles and
  badges; commands `/cs client|status|toggle|badges|nametags|autofetch`; Lunar version auto-fetch; badge
  detection uses the Minecraft session and sends player UUIDs to the selected services. `[WEB]`
- What we can take: how Lunar's brand/version announcement and tab-list badge are modelled, and which
  third-party clients share the surface. Useful for our client-detection tests.

### 1.6 Other Codeberg repos

| Repo | Facts | Value |
|---|---|---|
| https://codeberg.org/earthsworth/earthtweaker | Weave Loader fork; updated 2025-11-30; branch `legacy-weave`; README says Lunar 1.8 supported, 1.7/1.12+ not. | Same substrate as Weave; low delta. `[WEB]` |
| https://codeberg.org/pillow/privacy-tweaks | Patcher for the Lunar launcher: removes analytics/Sentry/ads/updates, enables devtools, can MITM textures/UI to localhost:17171. Already noted in `138`. | Launcher asar work; not client. `[WEB]` |
| https://codeberg.org/SkidSolutions/OpenPrestige | Prestige crack with Lunar support claimed on **1.21.11**, not 1.8.9. | Out of target version. `[WEB]` |
| https://codeberg.org/mobjakdebug/celestial | Fork of `earthsworth/celestial`. | Duplicate. `[WEB]` |

---

## 2. GitLab

Project metadata came from the GitLab API and raw READMEs were saved to scratch. `[WEB]` + `[LOCAL]`

### 2.1 `weave-mc/weave` — the mod loader Lunar mods run on

- URL: https://gitlab.com/weave-mc/weave
- License: **GPL-3.0** (README). Last activity **2026-10-04**, default branch `master`. `[WEB]`
- Contents: Weave Loader, a universal Minecraft client mod loader. README support matrix: Vanilla, Forge,
  Fabric, Ornithe, **Lunar ✅**, Labymod ✅; Badlion/Feather ❌. Versions 1.8 through 1.20 supported on the
  GitLab readme; the Codeberg fork readme says Lunar on 1.8 only. `[WEB]`
- What we can take: how a mod loader injects into a closed client via mappings and mixin-like hooks; the
  Lunar 1.8 entrypoint contract. This is the substrate for the two Lunar mods below. GPL.

### 2.2 `Candicey/Celestial` — Weave mod for Lunar (Bedwars stats, GUI)

- URL: https://gitlab.com/Candicey/Celestial (project is named Celestial; README still headed "Celestial")
- License: **GPL-3.0** (README, with the author noting he wanted CC BY-NC but Weave is GPL). Last activity
  **2023-04-04**. `[WEB]` + `[LOCAL]`
- Contents: Weave mod for Lunar with Bedwars stats in chat/hover, a settings GUI, keybind settings and
  `/celestial bedwars specify|who|party` commands. Installs to the Weave mods folder. `[WEB]` + `[LOCAL]`
- What we can take: a small end-to-end example of a Lunar-targeting Weave mod: entrypoint, mixins, config
  GUI, release layout.

### 2.3 `candicey-weave/cracked-account` — Weave mod for Lunar login

- URL: https://gitlab.com/candicey-weave/cracked-account
- License: **GPL-3.0**. Archived. Last activity **2023-08-04**, 14 commits, 5 tags/releases. `[WEB]`
- Contents: adds a "Cracked Account" button to Lunar's login screen; F10 changes the name in the
  singleplayer/multiplayer menus. Requires Zenith Core and Weave Manager. `[WEB]` + `[LOCAL]`
- What we can take: where the login screen is hooked and how the Weave mod bootstrap is structured.

### 2.4 `cubewhy/LiquidLunar` — 1.8.9 Forge PvP client

- URL: https://gitlab.com/cubewhy/LiquidLunar
- License: **GPL-3.0-or-later**. Last activity **2023-08-07**, 113 commits, 9 tags/releases. `[WEB]`
- Contents: "LiquidLunar is an open source Minecraft 1.8.9 PvP client" built on Forge with Mixin. README
  explicitly says it did not use Lunar Client code. A companion MCP variant exists at
  `CubeWhyMC/LiquidLunarMCP`. `[WEB]` + `[LOCAL]`
- What we can take: a 1.8.9 PvP/HUD client structure, Mixin usage and module layout. Not Lunar-specific.

### 2.5 `cubewhy/celestial` and `cubewhy/LunarClient-CN` — launcher lineage

- https://gitlab.com/cubewhy/celestial — same Celestial launcher as Codeberg; GitLab activity
  **2024-01-29**, GPL-3.0. `[WEB]`
- https://gitlab.com/cubewhy/LunarClient-CN — deprecated Chinese Lunar launcher; last release
  `Deprecated-1.4.1` (2023-10-29), superseded by Celestial. `[WEB]`
- What we can take: history of the LunarCN API override approach (redirect Lunar's API to a Chinese mirror),
  which the `lunar-api` project later implemented as a real backend.

### 2.6 Other GitLab hits (not Lunar)

| Project | Facts | Verdict |
|---|---|---|
| https://gitlab.com/SurvivalMode/asteroid | "1.8.9 Hacked Client for Java Edition", Fabric; updated 2026-04-15, 1 star. | 1.8.9 client base, not Lunar/HUD parity. `[WEB]` |
| https://gitlab.com/artrinix/minecraft/wyvern/wyvern-client | 1.8.9 WIP client branch. | Same lane, thin. `[WEB]` |
| https://gitlab.com/EMC-Framework/EMC | Cross-version modding framework 1.8.9–1.17.1. | Architecture reference only. `[WEB]` |
| https://gitlab.com/aurora-gsi-minecraft/mc1.8.9 | Aurora GSI for Forge 1.8.9. | Peripheral. `[WEB]` |

---

## 3. SpigotMC resources (Minecraft forum code threads)

These are distribution/thread pages, not code hosts; source links point back to GitHub. Apollo itself is
already covered in `105`; the legacy plugins are pre-Apollo 1.8 interop worth knowing.

| Resource | Facts | What we can take |
|---|---|---|
| https://www.spigotmc.org/resources/api-apollo.116331/ | Official Apollo, 1.3.0, last update **2026-11-17**, 3,143 downloads, first release 2024-04-22. Discussion https://www.spigotmc.org/threads/api-apollo.644910/ (18 replies). `[WEB]` | Canonical module list/config examples; same content as `105`. |
| https://www.spigotmc.org/resources/lunartags-1-8-x-lunarclient-nametags.108471 | LunarTags 1.8.x 1.0, 2023-03-09, 426 downloads, source `m3xicang0d/LunarNametags`. Uses the legacy `LunarClient-API` for 1.8 nametags. A review accuses the uploader of repackaging m3xicang0d's code. `[WEB]` | Legacy nametag override flow on 1.8. |
| https://www.spigotmc.org/resources/lunarutils-1-7-1-8.84156/ | LunarUtils 1.7–1.8, 1.3.0, 2021-01-08, 17 reviews. Titles, waypoints, cooldowns, client checker. Depends on a `LunarClientAPI` bukkitapi jar hosted on MediaFire (untrusted binary link, not followed). `[WEB]` | Legacy plugin-message module semantics before Apollo. |
| https://www.spigotmc.org/resources/lunar-client-api.102908 | Lunar Client API, 2022-06-25, 2,464 downloads. Interop layer for LunarUtils. `[WEB]` | Legacy channel API shape. |
| https://www.spigotmc.org/resources/lunar-client-utilities.99749 | Lunar Client Utilities, 2022-02-18. Author says it never worked as intended; features moved to "Staff Utils". `[WEB]` | Low value. |
| https://www.spigotmc.org/resources/lunarskript.119449 | LunarSkript, 2024-09-21, Skript addon for Apollo (beams, nametag, staff mods, notifications). Source `al3xwarrior/LunarSkript`. `[WEB]` | Example of scripting exposure of Apollo modules. |

The Apollo resource is the only Lunar-official page in this set; everything else is third-party and
legacy. `[INFERRED]`

---

## 4. MCP forums and archives

No Lunar code here, but this is the working 1.8.9 mapping source that the MCP-based client work depends on.

| Source | Facts | Use |
|---|---|---|
| http://mcpbot.unascribed.com/ | Static MCPBot data exports preserved by ArchiveTeam. `[WEB]` | Base/snapshot/stable CSVs for 1.8.9. |
| https://mcp.zeith.org/mcp/1.8.9 | 1.8.9 exports: `mcp-1.8.9-srg.zip` (460K) and `mcp-1.8.9-csrg.zip` (332K), dated 2015-12-29, with md5/sha1 sidecars. `[WEB]` | The actual 1.8.9 SRG/CSRG mappings. |
| https://mcp.golde.org/ | MCP pack archive (`mcp918` = 1.8.8, etc.) plus an MCPBot mirror at https://mcpbot.golde.org/. `[WEB]` | Alternate mirror. |
| https://hypixel.net/threads/guide-setting-up-mcp-for-versions-eg-1-12-2-1-8-9.4112010 | 2021-04-12 guide for wiring 1.8.9 mappings into an MCP 1.8.8 workspace. `[WEB]` | Concrete 1.8.9 MCP setup steps. |
| `mcpbot.bspk.rs` / `export.mcpbot.bspk.rs` | Dead; content only via archive.org. Noted in prior research too. `[WEB]` | Use mirrors above. |

---

## 5. MinecraftForum archive

`no-data` for Lunar code. What exists:

- Lunar support/crash threads only: "Bug on lunar client" (2025-06-24, `com.moonsworth.lunar.ichor`
  mixin failure), "Can someone please help me with lunar client" (2025-04-13), "I have issue with my lunar
  client at 1.21.1" (2025-02-24), "Lunar client weird font" (2018-01-03), "Lunar Client Launcher
  (1.19.2, 1.19.1, 1.19)" (2022-05-17, an ad post with removed links). `[WEB]`
- MCP 1.8.9 development threads, no code dumps: "Help with errors while creating a custom Minecraft 1.8.9
  client using MCP918" (2024-12-23), "Trying to decompile mc with mcp 918..." and "Decompile failed mcp 918..."
  (2021-04-22). `[WEB]`
- The forum is read-only/archived; nothing in it adds code beyond the MCP mapping mirrors in §4. `[INFERRED]`

---

## 6. Ranked top 15

Ranked by value to Lunar One: direct Lunar/Apollo/1.8.9 relevance first, then how much unique material is
readable, then license adaptability. `[INFERRED]` ordering on `[WEB]`/`[LOCAL]` facts.

| # | Project | Host | License | Last update | What we take |
|---:|---|---|---|---|---|
| 1 | `afterlike/Moonlight` | Codeberg | GPL-3.0 | 2026-04-12 | 1.8.9 Apollo handshake, `mod_status` real option keys, channel list, Lunar websocket, launcher `/launch` body + range-read of `lunarBuildData.txt`. |
| 2 | `earthsworth/lunar-api` | Codeberg | AGPL-3.0 | 2025-12-26 | Local Lunar backend: authenticator/cosmetics/emotes/jams/friends/Styngr; service-override JVM flags; OpenAPI. Test oracle. |
| 3 | `earthsworth/celestial` | Codeberg (also GitLab/GitHub) | GPL-3.0 | 2026-04-25 | Launcher: all versions one JRE, agent injection, Weave, version JSON dump, offline launch, custom API. |
| 4 | `Candicey/2TQCL` | Codeberg | Unclear (upstream lcqt2 LICENSE) | 2024-12-03 | Launcher JS injector + agent patch checklist (cosmetics, cracked account, FPS, freelook, no-hit-delay, staff mods). |
| 5 | `weave-mc/weave` | GitLab | GPL-3.0 | 2026-10-04 | Mod-loader injection into Lunar 1.8; mapping/mixin substrate. |
| 6 | `Candicey/Celestial` | GitLab | GPL-3.0 | 2023-04-04 | Complete small Weave mod for Lunar: entrypoint, mixins, config GUI, Bedwars stats. |
| 7 | `cubewhy/LiquidLunar` | GitLab | GPL-3.0-or-later | 2023-08-07 | 1.8.9 Forge/Mixin PvP client structure, HUD/module layout (not Lunar code). |
| 8 | MCPBot 1.8.9 exports (`mcp.zeith.org`, `mcpbot.unascribed.com`, `mcp.golde.org`) | MCP mirrors | MCP license (restrictive) | 2015 mapping dates | 1.8.9 SRG/CSRG mappings for decompile work. |
| 9 | `strangerrrrs/client-spoofer` | Codeberg | Unverified | 2026-11-30 | Lunar brand/version announcement + badge model, version auto-fetch. |
| 10 | `candicey-weave/cracked-account` | GitLab | GPL-3.0 | 2023-08-04 | Lunar login-screen hook + Weave mod bootstrap. |
| 11 | `earthsworth/earthtweaker` | Codeberg | GPL-3.0 (Weave fork) | 2025-11-30 | Weave fork with Lunar 1.8 support; delta to loader behaviour. |
| 12 | SpigotMC Apollo resource | SpigotMC | MIT (Apollo) | 2026-11-17 | Official Apollo distribution page and config examples (duplicates `105`). |
| 13 | SpigotMC LunarTags 1.8.x | SpigotMC | Source on GitHub (unverified) | 2023-03-09 | Legacy 1.8 nametag override via `LunarClient-API`. |
| 14 | SpigotMC LunarUtils 1.7–1.8 | SpigotMC | Not stated on page | 2021-01-08 | Pre-Apollo module semantics: titles, waypoints, cooldowns, client check. |
| 15 | SpigotMC Lunar Client API + Utilities | SpigotMC | Not stated | 2022 | Legacy channel API shape; low quality but documents the old interop. |

Near misses: `cubewhy/LunarClient-CN` (deprecated launcher, 2023), `pillow/privacy-tweaks` (launcher
telemetry patcher), `SkidSolutions/OpenPrestige` (Lunar support on 1.21.11 only), `voice_1_614609175/
minecraft-mcp-1.8.9` on Gitee (MCP config files, MulanPSL-2.0), `Pumpkin_233/unofficial-skyblock-addons-
nightly-builds` on Gitee (1.8.9 HUD mod jars, not Lunar), `TeamJM/journeymap-api` on Bitbucket (1.8.9+
waypoint/overlay API, not Lunar).

---

## 7. Host-by-host dead ends

- **Gitee** `no-data` for Lunar Client, LunarClient, Moonsworth or Apollo. Searches in English and Chinese
  returned only ordinary Minecraft projects (console client mirrors, `go-mc`, server launchers, Paper
  integration, JsMacros, a UE5 Minecraft). The closest 1.8.9 hits are §6 near misses. `[WEB]`
- **Bitbucket** `no-data` for Lunar. No repo named lunarclient or describing a Lunar client appeared;
  "moonlight"/"moonchild" results are unrelated (Elite Dangerous logger, 1997 game port). `[WEB]`
- **SourceForge** has no Lunar source. `https://sourceforge.net/app/lunar-client/mac/` is a reupload of
  Lunar's official macOS installer (License "Free", latest update 2025-09-25, `3.4.9.dmg`) with no source
  code. `https://sourceforge.net/projects/clicker.mirror/` is a C++ autoclicker "tested on Forge, Vanilla,
  Lunar and Badlion, 1.8.9 and 1.7.10", last update 2022-03-27 — a Lunar-compatible tool, not Lunar code. `[WEB]`
- **GitBook-style docs** `no-data` for Lunar. No `*.gitbook.io` Lunar site was found. `lunarclient.dev`
  is Nextra/MDX served from the `LunarClient/lunarclient.dev` GitHub repo, not GitBook. The Chinese Celestial
  docs site `https://lunarclient.top/docs` returned HTTP 502 on this sweep and could not be classified. `[WEB]`
- **MinecraftForum** has no Lunar code thread; support posts only (§5). `[WEB]`
- **SpigotMC** has no Lunar client-side code; all Lunar resources are server plugins or distribution pages (§3). `[WEB]`

---

## 8. Cross-host duplicates and provenance notes

- **Celestial** is one project mirrored across GitLab (`cubewhy/celestial`), Codeberg
  (`earthsworth/celestial`), GitHub (`CubeWhyMC/celestial`) and forked on Codeberg (`mobjakdebug/celestial`).
  Prefer the Codeberg copy for current state (2026-04-25). `[WEB]`
- **Weave** is on GitLab (`weave-mc/weave`), forked on Codeberg (`earthsworth/earthtweaker`), and upstreamed
  on GitHub (`Weave-MC/Weave-Loader`). `[WEB]`
- **LCQT2** on Codeberg (`Candicey/2TQCL`) is a copy of the GitHub `Nilsen84/lcqt2` project; the README
  links GitHub releases. `[WEB]`
- **`afterlike/Moonlight`** is not the GitHub `randomguy3725/MoonLight` hacked client; same name, unrelated
  code. `[INFERRED]`
- **LiquidLunar** (GitLab) is a Forge 1.8.9 client by the LunarCN author, explicitly not derived from Lunar
  Client. Do not file it as Lunar source. `[WEB]`

---

## 9. Scratch inventory

Root: `C:\Users\jpzan\AppData\Local\Temp\swarm\sweep141\`. All SHA-256 verified after download with
`Get-FileHash -Algorithm SHA256`. Text/JSON/Java/Markdown only; no jars or executables were downloaded.

| File | Origin | Size | sha256 |
|---|---|---:|---|
| `moonlight-repo.json` | Codeberg API `afterlike/Moonlight` | 2,705 B | `787d041aec60fc660bfb38a1dc8e9a2878700570cd98169b03f99c3cbf0819d4` |
| `moonlight-tree.json` | Codeberg API tree, branch `main` | 18,306 B | `5dde4393dd0e4f82209171093c31584b5f919935af448202276ec3cd26d635a6` |
| `moonlight-ApolloHandler.java` | raw Codeberg | 4,797 B | `c4b8af8abc072b47968b196526071978eeb019b6d54bf234ef3f7654e8afa51a` |
| `moonlight-ApolloMessageHandler.java` | raw Codeberg | 4,882 B | `d5737f7ee90fed7c123f044b3fdc36b3748e9f26b6e8935fc275c3068fe9abfd` |
| `moonlight-ModStatusGenerator.java` | raw Codeberg | 6,384 B | `79fbce058e1e8f8e462a108b9c5dd3a3472551692513214e53d428fc72925fe7` |
| `moonlight-WSClient.java` | raw Codeberg | 17,951 B | `5b7d6319d83d24a3bced9cd24522d64bc4f131aca2366356a76b660f0cf64f97` |
| `moonlight-SubscriptionManager.java` | raw Codeberg | 2,968 B | `2c0690845fabde8a147439cac53f6a5767c52f44048902f58fbf1c48a37b3d86` |
| `moonlight-AuthClient.java` | raw Codeberg | 12,152 B | `b527d6e6fa35e6681a11181cad8ee6c8f90b9a72c409a1003bead756ea186baa` |
| `moonlight-VersionFetcher.java` | raw Codeberg | 8,320 B | `3beac5864f8fe9bb74692bd10975934c3ae4df9a932f52d54dea205feaec813c` |
| `moonlight-mixins.moonlight.json` | raw Codeberg | 435 B | `db72e39bbde4c4fd61d75ea621ae6b1b397f816f6eb42f0d43273b64c9febbc9` |
| `moonlight-gradle.properties` | raw Codeberg | 193 B | `ad92db6bb9f64f3576596a8563662a3582f60e6065f3f9a54aefdd89e54c3ec5` |
| `gitlab-liquidlunar-readme.md` | GitLab raw | 2,188 B | `156ebc87e84d51dc54c51235b62667a834332ddbe9b7f846af2c7c4ddb81521b` |
| `gitlab-celestial-readme.md` | GitLab raw | 1,438 B | `41c2600789f21a9b5437f2d786c8883b525a305598944d2a984cdf892f15a603` |
| `gitlab-cracked-account-readme.md` | GitLab raw | 1,277 B | `d74ad3fee2213552f5695f5ff177c21d18a26f1d2c3c5136a22358accccc68d0` |
| `gitlab-lunar-agent-readme.md` | GitLab raw | 1,621 B | `67905aadc958ddc88722b76e9cf3a717b295324d5b12a928371ee22345807b18` |
| `gitee-mcp189-readme.md` | Gitee raw | 936 B | `c3d970157eba0794f6ea56b2d0d2f81dfc0676087d7daeda273bf01f56ca242b` |
| `2tqcl-readme.md` | Codeberg raw | 4,434 B | `6eaa36399f720142254863a5bbc18d116364c4f52403522a988bcb698ee08ddb` |
| `earthtweaker-readme.md` | Codeberg raw | 2,376 B | `eee05b1b5bf1e5c0acb8c51dad08f038c58cc9bfb4a8eb7c6ab72489465448c4` |

Also in scratch: repository metadata JSON for the Codeberg and GitLab projects named above
(`*-repo.json`, `gitlab-*.json`) and `lunarclient-top-docs.html` (the HTTP 502 body from
`lunarclient.top`). A full line-by-line manifest is in `download-manifest.tsv`.

---

## 10. Links treated as untrusted (not followed / not downloaded)

- `https://www.spigotmc.org/resources/lunarutils-1-7-1-8.84156/` dependency jar on MediaFire
  (`bukkitapi-1.0-...jar`) — third-party binary, no hash.
- SourceForge Lunar Client macOS page (`3.4.9.dmg`) — official installer reupload; an executable, not
  fetched.
- Any "cracked Lunar" material surfaced while searching Gitee/GitLab (e.g. descriptions claiming full cosmetics unlocks) —
  binaries of unknown provenance; only repositories with readable source were recorded.
