# 139 — GitHub deep sweep: Lunar / 1.8.9 client material

**Date:** 2026-12-20. **Scope:** public GitHub only. **Writes:** this file only.
**Method:** unauthenticated GitHub REST repository search (`api.github.com/search/repositories`),
repo metadata from the search payloads, raw README/source fetches from `raw.githubusercontent.com`,
and recursive git-tree reads via the API for the highest-value repos. Nothing downloaded was executed.
No jars, natives, installers or release binaries were fetched.
**Scratch:** `%TEMP%\swarm\sweep139\` (search JSON, READMEs, tree JSON, raw source; manifests with
size + sha256).
**Read first:** `54-web-harvest-lunar-one.md`, `88-intel-lunar-ecosystem.md`, `89-intel-oss-clients.md`,
`92-intel-cosmetics-chat.md`, `105-intel-apollo-plugins.md`, `138-unofficial-sources.md`.

Tags: `[WEB]` = read this sweep from the listed URL/API payload; `[INFERRED]` = my deduction;
`no-data` = searched, nothing found. Stars and push dates move; they are a snapshot.

---

## 0. Headline

1. **`Solar-MC/SLAP` is the find of the sweep** `[WEB]`: 396 Lunar `.mapping` files under
   `mappings/com/lunar/bridge/`, in a simple CLASS/METHOD/FIELD/ARG text format, mapping Lunar's
   obfuscated classes to readable bridge names. Independently useful as a second Lunar name table
   next to LMP/solstice/Reversal. It is a 2021 tree with **no license file**.
2. **`ZOONGG/Sorel` (MIT)** `[WEB]` is a current Lunar companion: it reads the official launcher's
   profile database, injects Weave mods and Java agents, ships a cosmetics ASM extension, and has a
   native bridge plus Veyra catalog integration. The MIT license makes it the cleanest substantial
   Lunar launcher-side source found.
3. **`curxxed-mc/lunar-agent`** `[WEB]` is a runtime remapper/mixin patcher for Lunar 1.8.9. Its
   `combined.csv` is **plain MCP 1.8.9 mappings** (27,892 rows, zero "lunar" strings), not Lunar
   names; the Lunar value is the transformer code, not the CSV.
4. **Native Lunar 1.8.9 internals are public in C++**: `x64x70/fusion` (122★, JNI SDK mirroring
   Minecraft classes, MinHook, ImGui, ASM patcher), `Steve987321/toadclient` (MIT, mapping generator
   + hooks + modules), `clock/minecraft-internal` (JNI + `mappings.cpp`). All three are cheat
   internals; none is licensed for reuse except toadclient (MIT).
5. **`adoringlol/Lunar-tiles-lib`** `[WEB]` documents Lunar's own mod-menu control types and HUD
   editor integration, and shows how to discover Lunar's internals structurally at runtime with a
   per-build fingerprint cache. No license.
6. **Legacy Lunar plugin-channel protocol is fully typed in `Solar-Tweaks/minecraft-protocol-lunarclient`**
   (MIT) `[WEB]`: 41 JS packet definitions plus the numeric ID map (voice 0–2/16–19, cooldown 3,
   hologram 4–6, nametags 7–8, notification 9, server_rule 10, server_update 11, staff_mods 12,
   teammates 13, title 14, update_world 15, world border 20–22/29–30, waypoint 23–24, ghost 25,
   emote 26, boss_bar 28, mod_settings 31). This matches the 2021 gist in `138` and adds schemas.
7. **`grialion/lunar-websocket-docs`** `[WEB]` documents the pre-protobuf assets websocket
   (`wss://assetserver.lunarclientprod.com/connect`) handshake keys and the `PlayerInfo` reply shape.
8. **No new Lunar deobfuscation or source tree appeared.** The only hits are reuploads/derivatives
   (`lukrshers-lgtm/Lunar-Client` contains a `Lunar Client 1.8.9.jar`, no license), an **empty**
   `mobapedia/lunar-deobfuscated` repo, and existing projects already covered in `54`/`88`.
9. **Mappings status unchanged**: LMP `mappings` last pushed 2026-08-11; `solstice` 2022; no new
   release. SLAP is an independent stale set, not a newer one.
10. Long tail is mostly 1.8.9 PvP/ghost clients, MCP/OptiFine workspaces and launchers. The useful
    non-Lunar additions are MCP/LWJGL3, OptiFine source, Radiant (MCP+OptiFine M6-pre2), Argentum
    (Ornithe 1.8.9 renderer perf), Hydrogen (MIT ghost client) and Yqloss Mixin.

**Counts:** 25 repository-search queries → 634 unique repos → 60 inspected in the table → 58 READMEs,
35 trees and 9 raw files saved with hashes in scratch.

---

## 1. Method and limits

- Queries run (exact strings): `lunarclient`, `lunar client 1.8.9`, `moonsworth`, `lunar apollo`,
  `lunar cosmetics`, `lunar mappings`, `lunar deobf`, `lunar launcher`, `lunar client source`,
  `1.8.9 client`, `1.8.9 hud`, `pvp client 1.8.9`, `mcp 1.8.9`, `optifine 1.8.9`,
  `ichor minecraft`, `genesis lunar`, `replaymod 1.8.9`, `lunar waypoints`, `staff mods lunar`,
  `lunar websocket`, `lunar proto`, `lunar emote`, `lunar jar`, `1.8.9 forge mod`,
  plus an accidental combined-string query that returned 0.
- Each query kept the first 50 best-match results. The union was de-duplicated by `full_name`.
- Unauthenticated search is limited to 10 requests/minute and core API to 60/hour; tree reads
  stopped once at the hourly limit and were resumed after the reset.
- **GitHub code search was not available** (it requires authentication; HTTP 401 in earlier
  sweeps too), so module/file-level discovery comes from trees and READMEs, not code search.
- Repo metadata (stars, license SPDX, language, `pushed_at`) comes from the search payload.
  "Last push" below is that timestamp, not a verified last-commit date; a push can be a branch
  or a tag.
- Only small text/JSON/source files were downloaded. Nothing was built or run.

---

## 2. The 60 inspected repos

License column is GitHub's SPDX detection: **NONE** = no license file, **NOASSERTION** = a file
exists but is not a recognized SPDX license. "Clean" follows the house rule: MIT/Apache-2.0/CC0/
Unlicense and GPL-family are usable for private work (`Y`); no license or ARR-style terms are
reference-only (`N`). Tally: **20 clean** (10 MIT, 1 Apache-2.0, 1 Unlicense, 8 GPL-3.0),
**7 NOASSERTION**, **33 NONE**.

### 2.1 Lunar-specific tooling, agents and clients

| # | Repo (URL) | ★ | Last push | License | Lang | What it contains | Adds something we lack? | Clean |
|---|---|---|---:|---|---|---|---|---|
| 1 | `x64x70/fusion` https://github.com/x64x70/fusion | 122 | 2025-08-28 | NOASSERTION | C++ | Lunar 1.8.9 internal ghost client, 187 entries: `fusion/src/base/{java,menu,moduleManager,patcher,renderLoop,sdk}`; JNI SDK wrappers mirroring Minecraft classes (`Minecraft`, `EntityPlayerSP`, `WorldClient`, `RenderManager`, `GameSettings`, `Entity`, `ItemStack`, `AxisAlignedBB`, `Vec3`, `Timer`); MinHook + ImGui; `asm/` Java ASM `ClassPatcher` for reach patching. | Native internal architecture, JNI class wrappers, ASM patching pattern. Unmaintained. | N |
| 2 | `Steve987321/toadclient` https://github.com/Steve987321/toadclient | 51 | 2026-10-07 | MIT | C++ | Lunar 1.7.10/1.8.9 internal cheat, 658 entries: `ToadClient/src/Toad/{Hooks,Inject,MC,Modules}`; hooks on `wglSwapBuffers`, `ws2_32`, raw input; `MC/mapping_generator.cpp` + `mappings.cpp`; modules (clickers, aim assist, velocity, blink, bridge assist, ESP, block ESP, chest stealer, config); Loader + vendored libs. | Mapping generation and a full internal module set; MIT is reusable. | Y |
| 3 | `clock/minecraft-internal` https://github.com/clock/minecraft-internal | 10 | 2026-12-18 | NONE | C++ | JNI internal for Lunar 1.8.9, 87 entries: `client/{entry,hooks,gui,esp,config,mappings,c_minecraft,c_world,c_entity,c_render_manager,c_timer}.cpp/.hpp`, MinHook, ImGui. | Another current native internal with its own mappings layer. | N |
| 4 | `Nilsen84/lunar-launcher-inject` https://github.com/Nilsen84/lunar-launcher-inject | 52 | 2026-09-20 | NONE | Rust | 12 entries: Rust CDP client (`chrome_debugger.rs`), `payload.js` overriding `child_process.spawn` to add JVM args and re-enable agent attaching; loads `.jar` as `-javaagent` and `.dll/.so/.dylib` as `-agentpath`. | Launcher-level agent injection without patching the launcher binary. | N |
| 5 | `Fweak/lunar-launcher-node` https://github.com/Fweak/lunar-launcher-node | 9 | 2023-06-25 | NONE | JS | Node launcher using the Electron remote-debugging port and a `payload.js`, modelled on Nilsen84's injector. | Same idea in JS; older/simpler. | N |
| 6 | `xoogal/LunarLaunchWrapper` https://github.com/xoogal/LunarLaunchWrapper | 11 | 2026-01-01 | MIT | Kotlin | CLI wrapper that downloads and launches Lunar with `--module`/`--version`, usable from Prism or another launcher. | Launch-from-any-launcher pattern; MIT. | Y |
| 7 | `couleur-tweak-tips/Moony` https://github.com/couleur-tweak-tips/Moony | 28 | 2023-05-05 | GPL-3.0 | PowerShell | Minimal unlocked Lunar launcher: pick version, auto-join server, account switch, custom JRE. Deprecated by its author. | Launcher UX/flow reference; deprecated. | Y |
| 8 | `GameParrot/lunarcmd` https://github.com/GameParrot/lunarcmd | 8 | 2023-05-25 | GPL-3.0 | Swift | CLI launcher for Lunar on Linux, version chooser, pywebview login helper. | Linux launch flow. | Y |
| 9 | `LunarClientProxy/Launcher` https://github.com/LunarClientProxy/Launcher | 0 | 2021-12-24 | NONE | C# | WinForms launcher derived from LCProxy, launches Lunar without the official launcher. | Proxy launcher concept only; old. | N |
| 10 | `ZOONGG/Sorel` https://github.com/ZOONGG/Sorel | 2 | 2026-11-01 | MIT | C# | 541 entries. .NET 8 launcher/mod manager: reads official Lunar profile DB and switches `gameProfile`; import/validate/enable Weave mods and Java agents; loadouts; package catalog; downloads Weave 1.3.4 with SHA-256 check; redacted crash analysis; Velopack updates. `extensions/Sorel.Cosmetics/` ASM transformers (`CosmeticsUnlockTransformer`, `CosmeticsPersistenceTransformer`); `native/Sorel.Native/bridge.c`; `runtime/` adapters and catalog jars; `tools/`, `docs/` (80 md files). | Launcher profile-DB integration, agent/package manager, cosmetics ASM, native bridge. Best MIT source here. | Y |
| 11 | `curxxed-mc/lunar-agent` https://github.com/curxxed-mc/lunar-agent | 11 | 2026-11-16 | NONE | Java | 30 entries: `AgentBootstrap`, `ModLifecycleInvoker`, `MappingRegistry`, `RuntimeRemapper`, `MixinAnnotationPatcher`, `MinecraftBootstrapTransformer`, `Environment`, `AccessorConflictPatcher`, `combined.csv` (MCP 1.8.9). Injects mod jars into Lunar without Weave. | Agent-based mod loading + runtime remapping. Moved to `curxxed-mc/mod-agent`. | N |
| 12 | `Monmcgt/Lunar-Agent` https://github.com/Monmcgt/Lunar-Agent | 9 | 2023-10-19 | NONE | Java | Java agent for Lunar `1.8.9-b4db1c9`, Hypixel Bedwars stats command/HUD. | Older agent example; narrow feature. | N |
| 13 | `koxx12-dev/LunarAntiAntiAgent` https://github.com/koxx12-dev/LunarAntiAntiAgent | 8 | 2024-01-02 | NONE | Java | 16 entries: Gradle wrapper plus a single `src/main/java/io/github/koxx12dev/Agent.java`. | A compact example of an agent aimed at Lunar's anti-agent checks. | N |
| 14 | `laiongabriel/lunar-agents` https://github.com/laiongabriel/lunar-agents | 1 | 2026-11-23 | NONE | Java | 73 entries, five standalone ASM agents: `accuratecps`, `altmanager`, `fastplace`, `nohitdelay`, `unrestricted` (`UnrestrictedTransformer`), each with build.ps1 and stubs. Loaded by a companion launcher-inject. | Small, readable per-feature agent examples. | N |
| 15 | `MLegend0/CloaksPlusAgent` https://github.com/MLegend0/CloaksPlusAgent | 2 | 2025-01-14 | GPL-3.0 | Java | Java agent that enables Cloaks+ cloaks on Lunar 1.8.9. No README. | Cloak service integration. | Y |
| 16 | `eliaghp15-art/ravenforge` https://github.com/eliaghp15-art/ravenforge | 3 | 2026-10-20 | NOASSERTION | Java | 158 entries. Forge shim inside Lunar: `ravenbridge/` mixins (rendering, chat, input, tick, attack), `ravenforge/{common,client,event,fml,relauncher,script}` reimplementations (event bus, `MinecraftForge`, `ForgeHooks`, FML packets, `Mod`, `ReflectionHelper`), `script/{ScriptCompiler,JavacProcessCompiler,LaunchShim}`, compile stubs for MC/Mixin/LWJGL. | A working Forge compatibility layer inside Lunar, and a javac shim for Lunar's compiler-less JRE. | N |
| 17 | `adoringlol/Lunar-tiles-lib` https://github.com/adoringlol/Lunar-tiles-lib | 0 | 2026-10-26 | NONE | Java | 58 entries, 38 Java files: Weave library adding tiles to Lunar's mod menu (`LunarMod`, `Toggle`, `Slider`, `ColorPicker`, `Dropdown`, `Keybind`, `Hud`, `HudRenderer`, `HudText`, `HudAnchor`); `internal/lunar/{Discovery,LunarBridge,LunarRuntime,Members,Keys,Kind,OptionSpec,TileClassFactory,TextHudClassFactory}`; structural class discovery with per-build fingerprint cache. | Lunar mod-menu integration and the full control-type list; HUD editor semantics. | N |
| 18 | `douzooo/Stellar` https://github.com/douzooo/Stellar | 0 | 2024-04-25 | NONE | (none) | Weave mod that modifies Lunar source to use any cosmetic; relies on a custom server. 187-byte README. | Little beyond a pattern; cosmetic unlock via server. | N |
| 19 | `ColumbinaHyposeleniaYS/LunarForge` https://github.com/ColumbinaHyposeleniaYS/LunarForge | 7 | 2026-10-07 | NONE | Java | 989 entries (238 Java, 599 PNG). Forge 1.8.9 mod that remakes Lunar: core transformers (`ModuleHooks`, `RenderHooks`, `CameraCombat`, `TabList`, `OneSeven`, `PortHooks`, `Splash`), cosmetics (`CosmeticCatalog`, `LunarCdn`, Gecko `GeoModel/GeoAnimation`, `Molang`, `ObjModel`, `WingModel`, emote `Bobj`/`EmoteRenderer`), GUI (ClickGUI, home screen, themes, locker, emote wheel, HUD options, widgets), modules (combat/HUD/…), assets. | A complete 1:1-style Lunar remake reference: GUI, locker, cosmetics renderer, HUD. Based on `MegaPVP/LunarForge` (Codeberg). No license. | N |
| 20 | `Xi-mizuiro/LunarChinese` https://github.com/Xi-mizuiro/LunarChinese | 2 | 2026-12-19 | MIT | Java | 106 entries. Java agent for Lunar 1.8.9 localization: `lunarzh/agent/{LunarZhAgent,FontTransformer,LegacyLabelTransformer,SettingsNormalizer}`, `BrowserHookTransformer` + `BrowserRegistry` (hooks Lunar's browser/Ultralight UI), `CjkFont`, `LunarZhConfig`, multiple config GUIs, `i18n.js`, `panel.js`, `zh_CN.json`, OFL fonts; stubs for `com.moonsworth.lunar.client.l.f.c.*`, `net.minecraft.client.*`, launchwrapper. | Lunar browser/WebOSR hook point, font injection and i18n schema; MIT. | Y |
| 21 | `Solar-MC/SLAP` https://github.com/Solar-MC/SLAP | 5 | 2021-06-02 | NONE | Kotlin | 523 entries: Gradle project plus `mappings/com/lunar/**` with **396 `.mapping` files** (bridge classes such as `Bridge`, `MinecraftBridge`, `ChatHudBridge`, `ClientConnectionBridge`, `BipedEntityModelBridge`, …). Format: `CLASS obf readable`, indented `METHOD name desc`, `FIELD`, `ARG`. | A second independent Lunar name table (2021 vintage) to cross-check LMP/solstice/Reversal. No Lunar version marker. | N |
| 22 | `Solar-Tweaks/minecraft-protocol-lunarclient` https://github.com/Solar-Tweaks/minecraft-protocol-lunarclient | 4 | 2022-08-24 | MIT | JS | 59 entries: `src/LCPlayer.js`, `src/scheme.js`, `src/packets/{mapper,client/*,server/*,shared/*}`; legacy Lunar plugin-channel packets (boss bar, cooldown, ghost, hologram CRUD, mod settings, nametag override/update, notification, server rule/update, staff mods, teammates, title, update world, world border CRUD, voice channels, emote broadcast, waypoint add/remove). | Complete legacy packet schema set with field types; MIT. Deprecated in favour of `MinecraftJS/LunarBukkitAPI`. | Y |
| 23 | `grialion/lunar-websocket-docs` https://github.com/grialion/lunar-websocket-docs | 2 | 2022-07-04 | NONE | (docs) | README-only protocol notes for `wss://assetserver.lunarclientprod.com/connect`: handshake keys (`accountType`, `arch`, `Authorization`, `branch`, `clothCloak`, `gitCommit`, `hatHeightOffset`, `hwid`, `launcherVersion`, `lunarPlusColor`, `os`, `playerId`, `protocolVersion`, `server`, `showHatsOverHelmet`, `showHatsOverSkinLayer`, `username`, `version`), JoinServer/PlayerInfoRequest/UpdateVisiblePlayers packet ids (6, 48, 50), `PlayerInfo` reply example. | Handshake parameter list and player-info schema for the old asset socket. | N |
| 24 | `PringlePot/LCWebsocket` https://github.com/PringlePot/LCWebsocket | 12 | 2026-04-25 | NONE | Java | Console Lunar websocket client; README says it broke when Lunar moved to protobuf. | Historical socket client. | N |
| 25 | `Lunar-Panel/LCLib` https://github.com/Lunar-Panel/LCLib | 3 | 2023-05-20 | NONE | TS | Node library for Lunar's asset websocket: state handling, reconnect, utilities. README warns it is stale after a Lunar internal update. | Older socket library; stale. | N |
| 26 | `unethicalteam/multiverproxy` https://github.com/unethicalteam/multiverproxy | 2 | 2024-09-24 | NONE | JS | Cloudflare Worker (`worker.js`, 2 entries) proxying `launcherupdates.lunarclientcdn.com/latest.yml` and `api.lunarclientprod.com/launcher/launch` for 1.8.9 multiver. | How the launcher metadata/launch API is proxied; useful for our launcher bridge. | N |
| 27 | `zhgmx/Moonlight` https://github.com/zhgmx/Moonlight | 10 | 2026-04-12 | GPL-3.0 | Java | 70 entries. Forge 1.8.9 mod that impersonates Lunar: Apollo handler (`ApolloHandler`, `ApolloMessageHandler`, `ModStatusGenerator`), peer registry (`WSClient`, `SubscriptionManager`, `PeerData`), auth client, tab-list icon mixins, version fetcher. | An independent Apollo implementation and Lunar peer-detection path; GPL. | Y |
| 28 | `leafypout/LunarClientSpoofer` https://github.com/leafypout/LunarClientSpoofer | 41 | 2020-12-30 | NOASSERTION | Java | Forge mod that makes servers think the player is on Lunar (old Bukkit API era). | Historical spoofing; superseded by Moonlight. | N |
| 29 | `Televize/LunarStaffPlugin` https://github.com/Televize/LunarStaffPlugin | 0 | 2019-10-10 | NONE | Java | 16 entries: Spigot plugin (`LunarStaffPlugin`, `LunarCommand`, `LunarListener`, `ConfigHandler`, `Mod`) toggling Lunar staff mods on Spigot 1.7–1.8. | Legacy staff-mod enabling without the full API. | N |
| 30 | `LongCold-ColdEternity-Team/Lunar-Local-Cosmetics-Unlocker` https://github.com/LongCold-ColdEternity-Team/Lunar-Local-Cosmetics-Unlocker | 5 | 2026-09-06 | NOASSERTION | C++ | Lunar 1.7.10/1.8.9 local cosmetics unlocker, v1.4 notes mention OpenGL/ClassCastException fixes and per-cosmetic IDs. README is Chinese. | Current local-cosmetic patching notes. | N |
| 31 | `Zyhloh/NoMoreLunarPlus` https://github.com/Zyhloh/NoMoreLunarPlus | 6 | 2026-09-26 | MIT | C# | Removes ads and Lunar+/store upsells from the Lunar launcher. | Launcher UI patching; MIT. | Y |
| 32 | `sduoduo233/LunarInputFix` https://github.com/sduoduo233/LunarInputFix | 17 | 2024-01-11 | NONE | C# | DLL injected with Process Hacker to fix Chinese IME in Lunar; README notes official IME support now exists. | Historical IME fix. | N |
| 33 | `philsarisk/lunar-client-capes` https://github.com/philsarisk/lunar-client-capes | 7 | 2023-11-16 | Unlicense | (none) | Fork of `TheExploration/lunar-client-capes`: Forge 1.8.9 mod showing 660+ Lunar capes, missing ~350 cloaks at release. | Cape catalogue approach; Unlicense. | Y |
| 34 | `abhibestdev/LCEmotes` https://github.com/abhibestdev/LCEmotes | 6 | 2019-07-08 | NONE | Java | 2019 Lunar emote broadcast implementation (README is two lines). | Legacy emote wire reference only. | N |
| 35 | `vmlf6502/SoManySweats` https://github.com/vmlf6502/SoManySweats | 6 | 2026-08-10 | GPL-3.0 | Java | 1.8.9 Forge mod for Lunar showing Hypixel Bedwars stats in the tab list, 61 entries. Tree also contains `ReplayMod-v1_8-2.6.14.jar` and another jar (binary reuploads, not fetched). | Tab-list stat layout; the jars are a packaging warning, not a source. | Y |
| 36 | `Kolijn0/SkinStudio` https://github.com/Kolijn0/SkinStudio | 0 | 2026-10-07 | NONE | JS | 30 entries: Node HTTP API rendering skins to PNG/GIF/APNG (`src/{renderer,minecraft,poses,cosmetics,emotes,gif,apng,server}.js`); supports Lunar cosmetics and `l_dance`-style emotes. | Server-side skin + Lunar cosmetic/emote rendering without a GPU. | N |
| 37 | `SILENCE-SIMSOOL/Lunar-Injector` https://github.com/SILENCE-SIMSOOL/Lunar-Injector | 1 | 2026-11-07 | GPL-3.0 | Rust | 33 entries: `app/` egui UI, `bridge/` Rust JNI bridge, `shared/`; features HitDelayFix, autoclicker range mode, process detection. GPL. | Rust injector + bridge split. | Y |
| 38 | `testaccount11262/Zenith` https://github.com/testaccount11262/Zenith | 0 | 2025-04-27 | NONE | (none) | "A Lunar Client 1.8.9 ghost internal cheat for Injector." Empty README. | Low-trust; inspect before use. | N |
| 39 | `neptunewin/neptuneclient` https://github.com/neptunewin/neptuneclient | 1 | 2024-09-18 | NONE | (none) | Injectable ghost client for Lunar/Badlion 1.8.9; README lists aim assist, reach, ESP, autoclicker and points to `neptune.gen.tr` (external download — not followed). | Feature list only; external binary site is untrusted. | N |
| 40 | `chiikabu/lunar-for-roblox-decompiled` https://github.com/chiikabu/lunar-for-roblox-decompiled | 136 | 2026-11-09 | NONE | C | Decompiled **Lunar for Roblox** 1.0.16 (Moonsworth's Roblox launcher, not the Minecraft client): Electron bundles, NSIS installer scripts, native DLL decompilation, IPC channel docs. | Adjacent product; only useful for Electron/IPC patterns. | N |
| 41 | `betterclient/lunarclient-sodium-hacks` https://github.com/betterclient/lunarclient-sodium-hacks | 14 | 2024-06-03 | GPL-3.0 | Java | Replaces Lunar's sodium module on **1.19.4** using Lunar's official third-party-mod override. Not 1.8.9. | Not applicable to 1.8.9; only the override mechanism is interesting. | Y |
| 42 | `Vaption/LunarClientProfiles` https://github.com/Vaption/LunarClientProfiles | 3 | 2024-04-30 | MIT | (none) | 97 entries. Public archive of community Lunar profiles: `profiles/<name>/{controls,general,mods,performance}.json` plus `profiles/data.json`, with source/release links. | Real-world Lunar config files for import/defaults testing. | Y |
| 43 | `lukrshers-lgtm/Lunar-Client` https://github.com/lukrshers-lgtm/Lunar-Client | 0 | 2026-12-13 | NONE | (none) | 9 entries: Gradle files, images, `Lunar Client 1.8.9.jar`, `LunarForge-main.zip`. | **Binary reupload.** Do not fetch or run; no license, no provenance. | N |
| 44 | `Josheyerr/lunar-revamped-client` https://github.com/Josheyerr/lunar-revamped-client | 0 | 2026-10-09 | NONE | (none) | Tree is a single README: no builds are actually published. | Nothing. Name-only. | N |
| 45 | `mobapedia/lunar-deobfuscated` https://github.com/mobapedia/lunar-deobfuscated | 0 | 2026-12-11 | NONE | (none) | **Empty repository**: the tree API returns 409 Conflict for both `main` and `master` (no commits). | Nothing. A name-only decoy. | N |
| 46 | `Stars-Azusa/Reversal` https://github.com/Stars-Azusa/Reversal | 14 | 2026-01-06 | GPL-3.0 | Java | 8,028 entries: full MCP 1.8.9 client source with a PvP module layer (Chinese README). Not the Lunar Reversal. | Generic 1.8.9 client base, not Lunar-specific. | Y |
| 47 | `ClientPlayground/Lunar-Client` https://github.com/ClientPlayground/Lunar-Client | 6 | 2021-03-14 | NONE | GLSL | "1.7.10 / 1.8.9, version unknown, resources only" — shader/resource dump, 65-byte README. | Resource-only; no license. | N |
| 48 | `MythicalLTD/LunarPlusPlus` https://github.com/MythicalLTD/LunarPlusPlus | 2 | 2026-07-22 | MIT | Rust | 145 entries. Tauri 2 + SvelteKit patcher for Lunar's `app.asar`: `src-tauri/src/{asar_ops,patch_engine,patch_io,pipeline,source_diff,injector,launcher,path_check}.rs`, `patches/builtins/` (ad blocker, disable Sentry/updates, devtools, remove ads/news/radio/partner servers, unique installation id), Svelte routes for patches/settings. | Launcher asar patch management with backups; MIT. | Y |

### 2.2 1.8.9 base workspaces, MCP, OptiFine, HUD and client libraries

| # | Repo (URL) | ★ | Last push | License | Lang | What it contains | Adds something we lack? | Clean |
|---|---|---|---|---|---|---|---|---|
| 49 | `Marcelektro/MCP-919` https://github.com/Marcelektro/MCP-919 | 247 | 2021-07-16 | NOASSERTION | Java | 24,332 entries: fully decompiled, unmodified MCP for Minecraft 1.8.9, Eclipse workspace. | Clean vanilla 1.8.9 source to diff against our tree. | N |
| 50 | `Marcelektro/MavenMCP-1.8.9` https://github.com/Marcelektro/MavenMCP-1.8.9 | 117 | 2024-08-06 | NONE | Java | MCP 1.8.9 restructured for Maven, clean package layout, Linux/Windows, IntelliJ. | Maven-ized MCP workspace. | N |
| 51 | `Mitteny/MCP919-Gradle` https://github.com/Mitteny/MCP919-Gradle | 10 | 2023-08-25 | NONE | Java | 5,889 entries: MCP 1.8.9 with a Gradle build. | Gradle MCP. | N |
| 52 | `yapeteam/minecraft-1.8.9-lwjgl3` https://github.com/yapeteam/minecraft-1.8.9-lwjgl3 | 35 | 2026-02-20 | Apache-2.0 | Java | 6,455 entries: MCP 1.8.9 upgraded to LWJGL 3, incorporating lwjgl3ify/MCLWJGL3 ideas. | Modern GL input/windowing migration path; Apache. | Y |
| 53 | `Oval/OptiFine-1.8.9-M5-SRC` https://github.com/Oval/OptiFine-1.8.9-M5-SRC | 14 | 2021-02-06 | NONE | (none) | 2 entries: README plus `OptiFine 1.8.9 M5 SRC.zip` (the decompiled source is inside the archive, not in the tree). | OptiFine source we can read instead of only runtime RE. | N |
| 54 | `dxxxxy/mcp1.8.9op` https://github.com/dxxxxy/mcp1.8.9op | 28 | 2026-01-04 | NOASSERTION | Java | Fixed MCP 1.8.9 + OptiFine workspace with a one-command `setup.bat/sh`. | Ready-to-run MCP+OptiFine setup. | N |
| 55 | `LofizKittyCat/GradleMCPBase` https://github.com/LofizKittyCat/GradleMCPBase | 29 | 2024-07-16 | MIT | Java | Gradle MCP 1.8.9 with OptiFine. | Gradle MCP+OptiFine base; MIT. | Y |
| 56 | `Izikie/Radiant` https://github.com/Izikie/Radiant | 18 | 2026-12-18 | NOASSERTION | Java | 6,938 entries: MCP 1.8.9 + OptiFine M6-Pre2, pre-optimized tweaks, bug/exploit fixes, QoL. | A maintained MCP+OptiFine source base with fixes. | N |
| 57 | `zPeanut/Hydrogen` https://github.com/zPeanut/Hydrogen | 152 | 2026-11-24 | MIT | Java | 303 entries: open-source mixin-based Forge 1.8.9 ghost client (modules, HUD, settings). | MIT 1.8.9 mixin client architecture. | Y |
| 58 | `QuicksilverMC/Argentum` https://github.com/QuicksilverMC/Argentum | 35 | 2026-12-18 | NONE | Java | 790 entries: client performance mod for Ornithe 1.8.9 based on the Celeritas rendering engine: rewritten terrain meshing, instanced entity/block-entity/item rendering, optimized nametags. | Modern 1.8.9 renderer optimization ideas from Celeritas. | N |
| 59 | `Necron-Dev/YqlossClientMixin` https://github.com/Necron-Dev/YqlossClientMixin | 18 | 2026-01-05 | NOASSERTION | Kotlin | Yqloss Client features rewritten as Sponge Mixin for Forge 1.8.9; archived at 2.1.0; README says it drops OneConfig and uses NanoVG for 2D GUI. | Mixin-based HUD/GUI feature patterns. | N |
| 60 | `prplz/MemoryFix` https://github.com/prplz/MemoryFix | 25 | 2019-08-27 | NONE | Java | 24 entries: `CapeImageBuffer`, `ClassTransformer`, `FMLLoadingPlugin`, `ResourcePackImageScaler`, `UpdateChecker`. Fixes the OptiFine cape leak, oversized resource-pack icons, and `System.gc()` on world change. | Three concrete 1.8.9 memory leaks worth porting. | N |

---

## 3. Top 20 by usefulness to Lunar One

Ranking weighs (a) new information we do not already hold from `54`/`88`/`89`/`92`/`105`/`138`,
(b) whether the source is readable and complete, and (c) license adaptability.

1. **`Solar-MC/SLAP`** — 396 Lunar mapping files. Read `mappings/com/lunar/bridge/*.mapping`
   against `research/19-lunar-platform-mappings.md` and the LMP/solstice sets; the mapping file syntax
   is `CLASS <obf> <readable>` + indented `METHOD <name> <desc>`, `FIELD`, `ARG n <name>`.
   No license: use as a cross-check, not as copied data.
2. **`ZOONGG/Sorel`** (MIT) — launcher profile-DB integration, Weave/agent package management and
   cosmetics ASM. Start at `src/Sorel/Compatibility/{ControlledGenesisDiscovery,ControlledGenesisAuth,
   ControlledGenesisExecutor,CompatibilityPlanner,JavaRuntimes,JvmArguments}.cs`,
   `extensions/Sorel.Cosmetics/src/sorel/cosmetics/*.java`, `native/Sorel.Native/bridge.c`,
   `docs/`. MIT permits direct reuse with notice.
3. **`curxxed-mc/lunar-agent`** — runtime remapping and mixin patching. Read
   `src/main/java/net/curxxed/dev/agent/{AgentBootstrap,transformer/RuntimeRemapper,
   MixinAnnotationPatcher,MinecraftBootstrapTransformer,AccessorConflictPatcher}.java`; the
   `combined.csv` is plain MCP 1.8.9 and adds nothing Lunar-specific.
4. **`x64x70/fusion`** — full Lunar internal in C++: `fusion/src/base/sdk/` (JNI wrappers per
   Minecraft class), `menu/`, `moduleManager/modules/{clicker,combat,visual}`, `patcher/`, and
   `asm/.../ClassPatcher.java`. Unmaintained and unlicensed; read for architecture.
5. **`adoringlol/Lunar-tiles-lib`** — the best public description of Lunar's mod-menu control surface
   (button, range, slider, checkbox, toggle, date, password, radio, text, text area, players, colour
   picker, dropdown, keybind, multi-number, modifiable list, packs, inventory slots, category,
   crosshair editors) and HUD editor integration. Read `README.md`,
   `.../internal/lunar/{Discovery,LunarBridge,Keys,Kind,Members,OptionSpec}.java`.
6. **`Xi-mizuiro/LunarChinese`** (MIT) — Lunar UI/font/browser hooks: `lunarzh/agent/*`,
   `lunarzh/{BrowserHookTransformer,BrowserRegistry,CjkFont,LunarZhConfig}.java`,
   `resources/lunarzh/{i18n.js,panel.js,zh_CN.json}`. The `stubs/` tree also records which Lunar
   classes the author had to reference.
7. **`eliaghp15-art/ravenforge`** — a working Forge event/FML shim inside Lunar plus a runtime
   `javac` shim. Read `src/main/java/ravenforge/**`, `ravenbridge/*Mixin.java`,
   `script/{ScriptCompiler,JavacProcessCompiler}.java`.
8. **`ColumbinaHyposeleniaYS/LunarForge`** — a Lunar remake with GUI, locker, cosmetics (GeckoLib,
   Molang, OBJ, wings, emotes), modules and HUD. Useful as an implementation oracle for the UI and
   cosmetic pipeline; **no license**, and it re-uploads a Codeberg original, so attribution is murky.
9. **`Steve987321/toadclient`** (MIT) — internal cheat architecture with `mapping_generator.cpp`,
   hooks, ImGui and module/config layout. MIT is reusable.
10. **`clock/minecraft-internal`** — a second current JNI internal with `mappings.cpp/hpp`.
11. **`Solar-Tweaks/minecraft-protocol-lunarclient`** (MIT) — the complete legacy plugin-channel
    packet schema set and ID map; compare with the `Beaness` gist in `138` and with `research/01`.
12. **`grialion/lunar-websocket-docs`** — handshake keys and `PlayerInfo` fields for the old asset
    socket; complements `88`'s authenticator/game websocket notes.
13. **`zhgmx/Moonlight`** (GPL-3.0) — independent Apollo client implementation, peer registry and
    Lunar tab icon. Read `apollo/*.java`, `peers/*.java`, `platform/mixin/**`.
14. **`SILENCE-SIMSOOL/Lunar-Injector`** (GPL-3.0) — Rust injector/bridge split with an egui front end.
15. **`Nilsen84/lunar-launcher-inject`** — CDP-based launcher injection; small and complete
    (`src/{main,chrome_debugger}.rs`, `payload.js`).
16. **`unethicalteam/multiverproxy`** — the launcher metadata/launch API proxying pattern; read
    `worker.js` (saved, 3,777 B).
17. **`Kolijn0/SkinStudio`** — a server-side Lunar cosmetic/emote renderer; read `src/cosmetics.js`,
    `src/emotes.js`, `src/renderer.js`.
18. **`laiongabriel/lunar-agents`** — five minimal ASM agents, each one feature; good templates.
19. **`Marcelektro/MCP-919`** — vanilla 1.8.9 source for diffing; no license asserted.
20. **`yapeteam/minecraft-1.8.9-lwjgl3`** (Apache-2.0) — LWJGL3 migration reference for the Java side.

Honourable mentions: `Vaption/LunarClientProfiles` (real configs), `MythicalLTD/LunarPlusPlus`
(asar patch manager, MIT), `Solar-MC/SLAP`'s mapping format, `Zyhloh/NoMoreLunarPlus` (launcher ad
removal, MIT), `prplz/MemoryFix` (three concrete leaks).

---

## 4. Already covered elsewhere (do not re-harvest)

| Repo | Already in |
|---|---|
| `Lunar-Mapping-Project/mappings`, `uranometrical/solstice`, `Zffu/LunarClient-Mappings-Tool` | `54` §1.2, `88` §8 |
| `ReverseEngineeringEnthusiasts/Lunar-Client-Reversal`, `Lopesnextgen/LunarClient` | `54` §1.1, `88` §8 |
| `LunarClient/Apollo`, `apollo-bucket-desync-fix`, `ReplayModMixins` | `54` §1.3, `88` §3–4, `105` |
| `ohlunaaa/lunar-protocol` | `88` §5 |
| `prometheusreengineering/{minecraft-lunar,assetviewer}` | `54` §1.4, `88` §7, `92` §5 |
| `0n4u/lunar-unlocker` (CC0-1.0), `Nilsen84/lunar-client-qt`, `TheExploration/lunar-client-capes` | `88` §7, `92` §5, `138` |
| `spikyspikyspiky/lunar-oneclient`, `nullure/moonmark`, `Xi-mizuiro/BedwarsInfoHud`, `Marcelektro/ReplayMod-LegacyFabric` | `89` §2.5 |
| `Polyfrost/*`, `makoclient`, `luka-client`, LiquidBounce forks, `ApeClient`, `AxolotlClient`, `WizClient`, `kami-blue`, `gamesense-client` | `54` §2–3, `89` §2 |

Also seen and not re-listed: `TewPingz/LunarClientAPI`, `FrozedClubDevelopment/LunarClientUtils`,
`RefineDevelopment/LunarUtility`, `czQery/ToolKit`, `JonnyP0g/Sharepoint`, `lyn1dev/waypointAPI`,
`LucasSchmirl/MC_BLC_Lunar_WaypointConverter`, `CrystallicDev/Artemis`,
`CrystallicDev/Artemis-plugin`, `Vaption/Armstrong`, `dxxxxy/EssentialCosmeticsUnlocker`,
`ooTruffle/solar-tweaks-reborn`, and more from `54`/`88`/`89`/`92`/`105`.

---

## 5. Long tail worth knowing (outside the 60)

Short notes from the same 634-repo union, not inspected in depth:

- `MinecraftJS/LunarBukkitAPI` (MIT) and `Solar-Tweaks/...` successor: TypeScript definition of the
  Lunar Bukkit protocol.
- `PringlePot/LunarLauncherLib` (TS), `SmoothPot/Lunar-launcher` (GPL-3.0), `ForgottenSharp/Lunar-Client-QT`,
  `TechHog8984/LunarCModifier` (launcher HTML/CSS/JS patching), `LunarClient/lunarclient.dev` (MDX docs
  source), `flathub/com.lunarclient.LunarClient` (Linux packaging).
- `WumpusYSC/wStaffLunarAddon`, `Manafia-Development/Manafia-Factions` (server-side Lunar integration),
  `jinnXD/lunar-client-qt`, `EDestroyer10/ToastHackV5`, `BlackBoneDel/EFFECT-HUD-`,
  `Kingtendo/TagEssentials`, `juhus5526/Lunar-Minecraft-Client`, `darkchef1/NovaClient`.
- Cosmetic tooling: `Galxxx/IndexGenerator` (generates Lunar `index.txt`), `muskf/lunarmetadata-worker`
  (Cloudflare Worker editing Lunar's metadata API), `sjsj48/Lunar-Viewer` (3D cosmetic viewer),
  `MacroCR12/LunarCosmetics-ResourcePack`, `KazaKuuu/LunarCosmetics`.
- `MinecraftJS`, `Veyra`, `Solar-Tweaks` and `Weave-MC` organizations contain more Weave/loader code
  than one query can surface; a follow-up should list those orgs directly.

---

## 6. False positives, bait and suspicious material

**False positives (name collision, not Minecraft Lunar):**
`merkelmarrow/lunar-net-protocol` (a university UDP protocol for moon–Earth comms), `Nikita-Semin/lunar_protocol_v2`
(a Russian digital terminal-book art project), `Apollo-11`/AGC repos (`chrislgarry`, `carlosjnr`,
`philspil66`), lunar-science mapping repos (MMGIS, selenography, Chandrayaan), `mani-sh-reddy/Lunar`
(Lemmy iOS client), `iamrasel/lunar-launcher` (Android home app), `ichor-dev/ichor` (Kotlin MC server,
not Lunar Ichor), `jdewera/lunar` and `ToxicData/Lunar` (native DLL memory-mapping libraries),
`hyperjiang/lunar` (Ctrip Apollo Go client).

**Reuploads / binary bait (do not fetch or execute):**
- `lukrshers-lgtm/Lunar-Client` — tree contains `Lunar Client 1.8.9.jar` and `LunarForge-main.zip`, no license.
- `Josheyerr/lunar-revamped-client` — README-only despite the "client builds" description, no license.
- `kgrillo5045038/Lunar-Client`, `demichielmelaine5858/Lunar-Client`, `islahgvcbp2491718/Lunar-Client`,
  `gertrudpenney47289006700/Lunar-Client`, `lemanskikaroliina9028/Lunar-Client` — identical
  "Lunar Client - A Minecraft ... Free in 2026" descriptions with Apache-2.0 metadata; SEO shells.
- `featherclient-mc/Feather-Client`, `Harkbreezeio/rpocket-team-Feather-Client`,
  `Aethyratitan/Feather-rpocket-Client` — identical Feather Client ad text with download links.
- `weirdss3/ShibaGenesisPortedtoCopys`, `gvnrpro/lunar-architect-genesis`, `ani818082-cloud/LunArk-Genesis` —
  "Genesis" name-drops with no verifiable Lunar content; treat as noise until a tree proves otherwise.
- `neptunewin/neptuneclient` → `neptune.gen.tr` (external binary site, not followed).
- `x64x70/fusion` README → UnknownCheats DLL download (not followed).
- `ClientPlayground/Lunar-Client` and other "Resources Only" dumps with no license.

The `Vaption/LunarClientProfiles` ZIPs are configs, not binaries, but still come from third parties;
treat every profile as untrusted input to our config parser.

---

## 7. Scratch artifacts

Root `%TEMP%\swarm\sweep139\` (all files text/JSON/source only; nothing executed):

| Manifest | Contents |
|---|---|
| `search-manifest.tsv` | 25 GitHub search JSON payloads (size + sha256 each) |
| `readme-manifest.tsv` | 58 READMEs (branch, bytes, sha256) |
| `tree-manifest.tsv` | 35 recursive tree JSONs (bytes, sha256, truncated flag, entry count) |
| `raw-manifest.tsv` | 9 raw source files (see below) |

Raw files with size and sha256:

| File | Origin | Bytes | sha256 |
|---|---|---|---:|
| `SLAP-Bridge.mapping` | `Solar-MC/SLAP` `mappings/com/lunar/bridge/Bridge.mapping` | 417 | `cd3ba8fd3d4abbf9a17fbc01b22a505226e9c2ea4b7b7bae5c4b65ae925c6705` |
| `curxxed-combined.csv` | `curxxed-mc/lunar-agent` `src/main/resources/mappings/combined.csv` | 2,221,386 | `4b5fc85efd0343d6189a223c407350ca52cb6f2be0005e53216163fee3d45108` |
| `multiverproxy-worker.js` | `unethicalteam/multiverproxy` `worker.js` | 3,777 | `bc14f155ae711e75fe3a53edcaac25d26e6079f4adcb22792ecc7c30b8c8d5cf` |
| `solar-waypoint_add.js` | `Solar-Tweaks/minecraft-protocol-lunarclient` | 468 | `1ca0ca0335467a3423b8a2a48ccc66f50eb6f426bb161a1482281a653dc6a0d0` |
| `solar-mapper.js` | same, `src/packets/mapper.js` | 885 | `988b89ac3c250864674076d9260c01f320d2ce3bbd1d652ff5a0573ae830b661` |
| `clock-mappings.hpp` | `clock/minecraft-internal` `client/mappings.hpp` | 422 | `00ea87d78d2666a5963a2d095ae87044533554149599700ee5bf0438c3a67aba` |
| `fusion-ClassPatcher.java` | `x64x70/fusion` `asm/.../ClassPatcher.java` | 2,187 | `2077ef51643c410d39b57cca50b8044caa707b2262af3e9be76d36f98b89ad2c` |
| `lunar-tiles-LunarBridge.java` | `adoringlol/Lunar-tiles-lib` | 25,141 | `52a59f546ed363b646e6108b98f41aaf40fe9047cc6c35a89575140432bc95ee` |
| `moonlight-ApolloHandler.java` | `zhgmx/Moonlight` | 4,797 | `c4b8af8abc072b47968b196526071978eeb019b6d54bf234ef3f7654e8afa51a` |

---

## 8. Negative findings

- **No new Lunar deobfuscation/source**: `mobapedia/lunar-deobfuscated` is empty (409 on tree);
  `lukrshers-lgtm/Lunar-Client` is a jar reupload; nothing comparable to `Lunar-Client-Reversal`
  appeared. `no-data` for a public 2.23.x tree.
- **No new mappings release**: LMP unchanged since 2026-08-11; SLAP is from 2021; solstice from 2022.
- **No new Apollo protos**: the only Apollo-related finds are consumers/implementers
  (`Moonlight`, `Artemis`, plugins), not schema sources beyond `ohlunaaa/lunar-protocol` (`88`) and
  the official `Apollo` repo (`105`).
- **GitHub code search is blocked unauthenticated** (HTTP 401), so repos that never mention Lunar in
  metadata can still be missed. Org-level enumeration (LunarClient, MoonsworthArchives,
  Lunar-Mapping-Project, Solar-Tweaks, Weave-MC, Polyfrost) is the reliable next step.
- **Stars are a weak signal**: half the Lunar-specific gems have 0–10 stars, while unrelated
  Apollo-11/AGC and astronomy repos dominate the same queries.
