# 54 — Web harvest for Lunar One

**Date:** 2026-12-18. **Scope:** public web/GitHub/crates.io only. **Writes:** this file only.
**Method:** GitHub REST repository search/metadata, raw files, blobless `git clone --no-checkout` into
`%TEMP%\swarm\web`, crates.io API, web search/fetch. No jars, game binaries, account data, or proprietary
local files were downloaded into this repository.

License shorthand below: **port** = practical source to study/adapt; **notice** = permissive license, retain
copyright/license; **copyleft** = do not merge into a closed-source distributed build unless its terms are
accepted; **reference** = read ideas/facts only because there is no suitable license or third-party ownership
dominates. Private, non-distributed analysis is possible for all of them, but keeping provenance now avoids a
later rewrite.

## 0. Highest-value grabs

1. **`ReverseEngineeringEnthusiasts/Lunar-Client-Reversal`** — a buildable, renamed Lunar 1.8.9 tree with
   3,711 compiling Lunar files, 5,772 readable reference files, module/config sources, 5,582 cosmetics,
   182 emotes, language data, three stock profiles, and the deobfuscation pipeline. This is much more useful
   than another mappings-only dump. GPL-3.0 covers the authors' original work; Lunar/Mojang assets remain
   third-party. Snapshot is Lunar **2.22.35-2637**, not the installed/latest 2.23.41 line.
2. **`Polyfrost/DataStorageV2`** — the actual OneClient 1.8.9 bundle manifests: **102 bundle entries / 84
   unique entries** across HUD, Performance, QoL, and Utility. GPL-3.0. This is the authoritative OneClient
   module inventory, not a marketing approximation.
3. **`makoclient/makoclient`** — a Rust 1.8.9 client with protocol 47, renderer, physics, HUD, 61 mods,
   launcher, integrated server, WASM plugin sandbox, and 1,400+ vanilla differential scenes. GPL-3.0.
4. **`lukalul/luka-client`** — current 1.8.9/1.7.10 client with Apollo, replay/free camera, Vulkan path,
   Lunar profile import, SnapTap, sound mixer, media HUD, crash recovery, and many modules absent from our
   registry. GPL-3.0; its Vulkan renderer is AGPL-3.0.
5. **Rust `molang` 1.0.0** — Apache-2.0 pure-Rust compiler + bytecode VM with queries, arrays, evaluation
   limits, deterministic math options, and host-provided world queries. Best direct Rust Molang candidate.
6. **Lunar Reversal's built-in `OptionDumpMod`** — dumps real option IDs, hierarchy, categories, slider count,
   and colour count to `optionManagerStructure_dump.txt` and `featureStructure_dump.txt`; use this rather than
   scraping a web list when a runnable 2.22.35 tree is available.

---

## 1. Lunar-specific source, mappings, assets, protocol

### 1.1 Lunar Client Reversal — the main prize

Repo: https://github.com/ReverseEngineeringEnthusiasts/Lunar-Client-Reversal  
Audited snapshot: https://github.com/ReverseEngineeringEnthusiasts/Lunar-Client-Reversal/tree/06ad89a568f162d1436981f002291d086fc001a8  
Pipeline: https://github.com/ReverseEngineeringEnthusiasts/Lunar-Client-Reversal/blob/main/pipeline-work.md  
Notice: https://github.com/ReverseEngineeringEnthusiasts/Lunar-Client-Reversal/blob/main/NOTICE.md  
**Language:** Java 17 plus Python/Java/shell tooling. **License:** GPL-3.0 for original deobfuscation/cleanup;
`NOTICE.md` expressly excludes Mojang, Moonsworth, OptiFine, Forge, ReplayMod, and libraries. **Use:** port
implementation details into research/helper code only after checking the relevant file's ownership; the tools
and factual schemas are the cleanest part.

Verified tree contents:

| Path | What it gives Lunar One |
|---|---|
| `src/main/java/com/moonsworth` | 3,711 compiling, renamed Lunar sources. Module logic, config, UI, networking, cosmetics, mixins. |
| `src/reference/java` | 5,772 readable but non-compiling Lunar sources, including multiver code and `ModsSettings`. |
| `src/main/java/com/moonsworth/lunar/client/config/option/` | Option tree, number ranges, key version pairs, JSON persistence, option categories/traits. |
| `src/reference/java/com/moonsworth/lunar/client/config/ModsSettings.java` | The actual feature registration/imports, preferable to counting directories. |
| `src/reference/java/com/moonsworth/lunar/client/mod/misc/debug/OptionDumpMod.java` | Two working dump actions. Emits full option-manager and feature structures with IDs and counts. |
| `tools/mappings-snapshot/restructure/module-renames.tsv` | 764 rows mapping old module classes into `client/mod/{combat,hud,misc,movement,player,render}`; 424 unique top-level classes, including child/debug classes, **not 424 player-visible mods**. |
| `src/main/resources/assets/profiles/{Arena PvP,Hypixel Skyblock,UHC}/mods.json` | Stock profile schemas and defaults. Arena PvP has 36 top-level module IDs. |
| `src/main/resources/lang/lunar/en_US.json` | 359,410-byte language tree with 15 root sections; UI labels/features/settings/messages. |
| `libs/lunar-assets/textures/assets/lunar/cosmetics.json` | 5,582 entries with id/name/resource/category/indexType/morph/geckolib flags/colours/tags/release date/scalable. |
| `libs/lunar-assets/textures/assets/lunar/cosmetics/compat.json` | Slot compatibility source for the compat/eviction engine. |
| `libs/lunar-assets/textures/assets/lunar/cosmetics/indexes/` | `bodywear.json`, `cosmetic_morphs.json`, `hats.json`, `shader_textures.json`. |
| `libs/lunar-assets/textures/assets/lunar/cosmetics/{constants,functions}.molang` | Lunar's shared cosmetic Molang library. |
| `libs/lunar-assets/textures/assets/lunar/emotes/emotes.json` | 182 emotes, 54 prop meshes, 9 action BOBJ paths, 12 other prop BOBJ paths. |
| `tools/kin2tsrg.py`, `tools/kin2tiny.py`, `tools/export_mappings.py` | `.kin` conversion and mapping export. |
| `tools/KinRemapper.java`, `tools/deobf_pipeline.py` | Descriptor-aware remap/decompile pipeline and clash handling. |

The downloaded 2.22.35 cosmetic snapshot contains: 2,660 cloaks, 491 hats, 449 pets, 449 bandannas, 415
dragon wings, 255 masks, 210 suits, 159 backpacks, 101 bodywear, 97 shoes, 66 auras, 61 neckwear, 43 shields,
40 belts, 39 glasses, 31 companions, 10 wristwear, and a few hand-held items. It is older/smaller than the
local 5,866-entry catalogue; merge by numeric `id`, never by array position.

Build/version evidence: `tools/localpatches/resources/lunarBuildData.txt` has `lunarVersion=2.22.35-2637` and
`fullGitHash=1c884515c8fddc28c336ff5614ef3207bb3b2d97`. The pipeline explicitly reports **zero obfuscated
class overlap** between its build and the public Lunar Mapping Project set. Treat names in this tree as
inferred, not recovered originals.

### 1.2 Public mappings and deobfuscation aids

| Item | License | Harvest / limitation |
|---|---|---|
| https://github.com/Lunar-Mapping-Project/mappings | MIT | Main tree has per-class `.mapping` files. Releases include complete-ish `93d4dd4/master`, dirty 1.8.9 `a397868`, and Genesis `2.22.25-2632`: https://github.com/Lunar-Mapping-Project/mappings/releases . Use for those exact hashes; obfuscation changes per build. |
| https://github.com/uranometrical/solstice | CC0-1.0 | `mappings/vpatcher-prod/*.mapping`; legally clean name table for the matching vpatcher builds. Older than Reversal. |
| https://github.com/Zffu/LunarClient-Mappings-Tool | MIT | Small mapping utility; secondary to Reversal's descriptor-aware `KinRemapper`. |
| https://github.com/LunarClient/Lorenz | MIT | SRG/CSRG/TSRG/XSRG, Enigma, JAM, Kin, ProGuard reader. Use as a research-time parser/converter. |
| https://github.com/LunarClient/Atlas | MPL-2.0 | Lunar's current binary transformation framework; useful for ASM-tree/agent design, file-level copyleft. |
| https://github.com/LunarClient/LegacyLauncher | MIT | Launchwrapper classloading, class-name mapping, transformer wiring. |
| https://github.com/MoonsworthArchives/Mixin | MIT | Mixin weaving reference for injection points and handlers. |

### 1.3 Apollo / HTTP / asset protocol sources

| Source | License | What to take |
|---|---|---|
| https://github.com/LunarClient/Apollo | MIT | Server API, common models, Bukkit/Bungee/Folia/Minestom/Velocity implementations and examples. Best oracle for option names, defaults, and module timing. |
| https://buf.build/lunarclient/apollo | Public schema service; check terms per artifact | Canonical Apollo protobuf definitions. Maven metadata: https://repo.lunarclient.dev/com/lunarclient/apollo-protos/maven-metadata.xml (`0.2.10` in this sweep). |
| https://lunarclient.dev/apollo/developers/modules | Docs; no code license found | Public module behaviour and version constraints. Private cosmetic/mod-status docs are under `/private-modules`. |
| https://lunarclient.dev/http-api and https://api.lunarclientprod.com/openapi.json | Public API docs | Appearance, rank/nametag/badge data, partner cosmetic grant/revoke shapes. |
| https://github.com/LunarClient/ServerMappings | MIT | Server metadata/icons/schema and validators for the launcher server browser. |
| https://github.com/LunarClient/molangkit | MIT | Lunar's actual Molang dialect (`lunar`/`l`, `option`/`o`, control flow and builtin functions); port semantics/tests into Rust even if using the Rust crate as base. |
| https://github.com/MoonsworthArchives/geckolib-core | MIT | Lunar's GeckoLib core fork; bone transform order, animation controllers, queries, resource-pack override model. |
| https://github.com/bernie-g/geckolib | MIT | Current upstream animation/state machine/easing/reference tests; not a Rust crate and not 1.8.9-specific. |
| https://github.com/LunarClient/wintersky | MIT | Lunar's Three.js particle-effect renderer; emitter/curve model for cosmetic effects. |

### 1.4 Community Lunar runtime/cosmetic/emote material

| Source | License / status | Useful content |
|---|---|---|
| https://github.com/prometheusreengineering/minecraft-lunar | AGPL-3.0-or-later | Current, tested Forge 1.8.9/1.12.2 and Fabric mixins. `src/main/java/.../mixin/com/lunarclient/websocket/{cosmetic/v2,emote/v1,spray/v1,badge/v1}/` exposes service stubs/reply shapes; `util/{Replies,LunarPlus,StaffMods,FileUtils}.java` covers local persistence and feature state. Unlocking is local-only, not an asset catalogue. |
| https://github.com/dxxxxy/EssentialCosmeticsUnlocker | License not verified in this sweep | README documents dumping Essential cosmetic texture + geometry to `%APPDATA%/ecu`; useful as an alternate geometry corpus, reference only until license is checked. |
| https://github.com/chirpthetwerp/LCEmotes | License not verified | 2019 legacy `Lunar-Client` emote broadcast implementation: id 26, UUID, emote id, padded payload. Historical wire reference only. |
| https://gist.github.com/Scherso/6cb3c1e435cc2c7e22ab4066e5c76779 | Gist; no license asserted | Complete 1.8.9 Genesis classpath/launch flags, including `lunar-emote.jar`, OptiFine/Ichor inputs, texturesDir, workingDirectory, classpathDir. |
| https://github.com/mchorse/io_export_bobj | GPL-2.0-or-later headers; no license file | BOBJ grammar/export reference (OBJ + bones/weights/keyframes). Use format facts, not exporter code. |
| https://github.com/ReverseEngineeringEnthusiasts/Lunar-Client-Reversal/tree/main/libs/lunar-assets/textures/assets/lunar | Third-party Lunar assets | Direct public cosmetics/emotes/icons/lang inventory. Prefer the JSON/metadata and our own art rather than copying proprietary textures into the product. |

Search coverage notes: unauthenticated GitHub code search returned HTTP 401 (`Requires authentication`);
`grep.app/api/search?q=lunarclient.apollo` hit a Vercel browser checkpoint; the legacy searchcode endpoint
returned 404. Web searches for Lunar material on Gitee/GitLab/gists found no better canonical source than the
repos above. SEO “Lunar source” download repos were excluded.

---

## 2. Open-source clients and client bases worth mining

| Project / exact URL | Lang / MC | Features that add something beyond our current gap list | License / adaptability |
|---|---|---|---|
| https://github.com/Polyfrost/OneLauncher + https://github.com/Polyfrost/OneConfig | Rust/Kotlin/Java; 1.8.9 + current | Full OneClient launcher, unified mod/config/HUD UI, profiles, drop-in mods, compatibility shims. Detailed in §3. | OneLauncher GPL-3.0; OneConfig LGPL-3.0 **plus Additional Terms**, not plain permissive. Port concepts; copyleft if distributing derived code. |
| https://github.com/makoclient/makoclient | Rust; 1.8.9 | Native protocol/render/physics/HUD, 61 mods, Microsoft/offline login, integrated singleplayer, Peakstone WASM plugins with permissions, server-controlled feature switches, vanilla difftest corpus. | GPL-3.0. Highest-value Rust reference; copyleft for distributed derivatives. Snapshot audited: `ac656900ea7df83f8e2f907930c2194df43c9285`. |
| https://github.com/lukalul/luka-client | Java/Kotlin + separate C++ Vulkan; 1.8.9/1.7.10 | Envoy Apollo, SubFrame replay/free-camera/video motion blur, Lunar config import, style presets, SnapTap, hotbar wheel, sound mixer, Now Playing, instant replay, crash guard, screenshot-chat pipeline, extensive Hypixel/faction modules. | Main GPL-3.0; https://github.com/lukalul/luka-vulkan is AGPL-3.0. Excellent feature oracle; copyleft. |
| https://github.com/liquidbounceplusreborn/LiquidbouncePlus-Reborn | Kotlin/Java; legacy 1.8.9 | Mature module/value system, ClickGUI/NewGUI, HUD + HudDesigner, target HUD, NameProtect, MidClick, AutoDisable, Breadcrumbs, JumpCircle, Attack/Enchant effects, ESP, movement/combat automation, many per-server modes. | GPL-3.0. Mine module registry and setting types; copyleft. Snapshot `191ee3d8254bc6711f16b00881687c700c94c2cb`. |
| https://github.com/SkidderMC/FDPClient | Kotlin; 1.8.9 | Maintained LiquidBounce descendant, large module set and current bypass/mode structure. Useful second opinion when Plus-Reborn is stale. | GPL-3.0, with README caveat that some third-party code is not covered. Audit per-file provenance. |
| https://github.com/CCBlueX/LiquidBounce | Kotlin; current/nextgen | Scripting, modern render/UI architecture and maintained module definitions. **Current repo is not the legacy 1.8.9 source**; use legacy fork above for direct 1.8.9 code. | GPL-3.0. Ideas/port only for 1.8.9. |
| https://github.com/evaan/ApeClient | Java; 1.8.9 | External ClickGUI (HOME), mixin base, Darcula-styled desktop/in-game split. Useful if our external editor needs a second window/process model. | GPL-3.0, archived. Small enough for a focused read. |
| https://github.com/LeWarpy/AxolotlClient | JavaScript/Electron launcher + Java; 1.8.9 and newer | Auto Java validation/install, per-version configs, self-updates; smooth Keystrokes animation credited by luka. | MIT. Good launcher/animation source with notice. |
| https://github.com/WizClient/WizClient-1.8.9-Version | Java/MCP; 1.8.9 | Early PvP client base. README explicitly says WIP, buggy, no interface and not optimized. | MIT, archived. Low priority; only inspect for module names. |
| https://github.com/AresClient/ares | Java; Forge 1.12.2, Fabric 1.16.4–1.18.1 | Shared multi-version core, installer, module/GUI/config abstractions, anarchy HUD/combat/render modules. | LGPL-3.0. Architecture reference; not direct 1.8.9 code. |
| https://github.com/kami-blue/client | Kotlin; 1.12.2 | Mature module/settings/command/GUI architecture and utility modules. | LGPL-3.0, archived. Reference for registry/options, not 1.8.9 hooks. |
| https://github.com/IUDevman/gamesense-client | Java; 1.12.2 | PanelStudio ClickGUI/HUD editor, colour/settings model, crystal-PvP modules. | GPL-3.0. GUI and options reference only for 1.8.9. |
| https://github.com/THCFree/salhack (original redirected from `ionar2/spidermod`) | Java; 1.12.2 | Old module set, Schematica integration, combat/utility concepts. README admits mixed provenance. | **NOASSERTION/no clear license**. Reference only; do not copy. |
| https://github.com/RustCraftMC/RustCraft-Public | Rust; 1.8.9 | Native Vulkan/D3D12 client architecture. | **Noncommercial Source-Available 1.0, not ordinary OSS**. Private noncommercial modification allowed; distributed modified versions require public corresponding source; no closed-source distribution/commercial use. |
| https://github.com/dwgx/Minecraft | Java/MCP; 1.8.9 | NanoVG vector UI, HUD editor, module framework, Microsoft auth, IRC client + Netty backend. | License not verified; reference only until checked. |

### Requested names with no clean official OSS source found

- **Raven B4:** paid closed source. GitHub's DMCA record expressly says B3/B4 were never open sourced:
  https://github.com/github/dmca/blob/master/2025/07/2025-07-15-raven-b4.md . Do not treat `Raven-B`,
  `Open-BFour`, or “Raven B4 source” reuploads as licensed code. Older open-source Raven/Raven bS is a
  different codebase.
- **Rise:** no verified official source repo; search results were unofficial copies/SEO shells. Closed/commercial.
- **Prestige:** no verified official source repo. Search results were download-only or unrelated forks; nothing
  suitable to adapt.
- **Feather client:** no official client source found. **OrnitheMC/feather**
  (https://github.com/OrnitheMC/feather, CC0-1.0) is a Minecraft mapping set, not Feather Client. It is still
  useful for 1.8.9 mappings/`mergedv2`.
- **Vulcan:** the well-known Vulcan project is an anti-cheat, not an open 1.8.9 PvP client. No official Vulcan
  client source was found. LiquidBounce's `movement/speeds/vulcan/` files are anti-cheat-specific modes, not a
  Vulcan client source tree.
- **Future:** closed/commercial; no official source. Use Gamesense/KAMI Blue/Ares for equivalent module ideas.

---

## 3. OneClient / Polyfrost — concrete 1.8.9 merge list

### 3.1 Authoritative bundle inventory

Source: https://github.com/Polyfrost/DataStorageV2  
Snapshot: `94604388df560f2e6258f3cc1040cce9e4c09609`  
Root: `data/oneclient/bundles/.mrpacks/1.8.9-ornithe/`  
**License:** GPL-3.0. Each `mods/*.pw.toml` is a small package manifest; harvest metadata, not jar payloads.

- **HUD (8 entries):** `evergreenhud`, `vanillahud`, plus shared `oneconfig`, `polycompose`, `polyplus`,
  `pylon`, `osl`, `fabric-language-kotlin`.
- **Performance (20 entries):** `argentum`, `argentum-extras`, `asynclogger`, `cera`, `exploint`, `gla`,
  `legacydynamicfps`, `polydium`, `sarcio`, `sciophobia`, `slipstream`, `soundfix`, `starlight`,
  `windows-priority-boost`, plus the six shared entries above.
- **QoL (57 entries):** `animations`, `autotext`, `better-screens`, `betterhurtcam`, `blur`, `chatblock`,
  `chatting`, `chattweaks`, `colorsaturation`, `confirm-disconnect`, `confirmresetkeys`, `crosshair`,
  `damagetint`, `droppeditemtweaks`, `favorita`, `forgecompat`, `fovchanger`, `freelook-oneconfig`,
  `glintcolorizer`, `hybedwars`, `hybridge`, `hychatter`, `hyinfo`, `hylobby`, `keyyyyyyyy`,
  `legacyskinlayers`, `legacywaveycapes`, `mountopacity`, `noteable`, `numerical-enchantments`,
  `o-itemphysiclite`, `oofmod`, `overflowparticles`, `overlaytweaks`, `packed-packs`, `polyblur`,
  `polynametag`, `polytime`, `polyweather`, `polyzoom`, `redaction`, `rendertweaks`, `screencapper`,
  `scrolltweaks`, `shaketweaks`, `smooth-scrolling-refurbished`, `smooth-skies`, `tipper`, `tntcountdown`,
  `tooltip-scroll`, `vignette-tweaks`, plus the six shared entries.
- **Utility (17 entries):** `behindyou`, `bettergamma`, `betternightvision`, `crashpatch`,
  `custom-block-highlight`, `hitbox`, `polysprint`, `smartsearch`, `soundtweaks`, `spark`, `urchin-mod`,
  plus the six shared entries.

Official announcement: https://polyfrost.org/blog/oneclient-announcement . Notable differentiators are mod-loader
mods managed in one menu/HUD editor, arbitrary user mods, SkyBlock bundles on both generations, custom item
positions/sizes, a claimed 1:1 1.7 animations implementation, chat tabs/copy-with-screenshot/chat heads, and
crash recovery instead of closing the game. Project/mod list: https://polyfrost.org/projects/oneclient .

### 3.2 OneConfig UI/config framework

Repo: https://github.com/Polyfrost/OneConfig (snapshot `f280e0f801fb6568965ea60a941dd309eb5a916f`).  
License file: https://github.com/Polyfrost/OneConfig/blob/v1/LICENSE — LGPL-3.0 + Additional Terms v1.0.

Features/paths worth merging:

- Player surface: card-per-mod settings, search, dedicated keybind page, Right Shift, move/scale/restyle HUD,
  independent profiles. These are in `README.md`; implementation lives under `modules/` and `minecraft/`.
- Config compatibility instead of forcing every mod onto our API:
  `minecraft/src/main/java/org/polyfrost/oneconfig/internal/mixin/compat/` has Axolotl, Cloth, Midnight,
  MoulConfig, OSL, RConfig, SkyHanni/Skyblocker, YACL, ukulib and more.
- Unified third-party on/off switches:
  `minecraft/src/main/java/org/polyfrost/oneconfig/internal/mixin/compat/toggle/` covers Blur, WaveyCapes,
  Zoomify, GammaUtils, SkinLayers, Viewmodel, WWaypoints, TooltipScroll and many others.
- Cross-version input/event plumbing:
  `minecraft/src/main/java/org/polyfrost/oneconfig/internal/legacy/{InputConstants,InputQuirks,KeyCodes,LegacyInputEvents}.java`.
- Platform abstraction:
  `minecraft/src/main/java/org/polyfrost/oneconfig/api/platform/v1/internal/{OptionsImpl,KeysImpl,ScreenPlatformImpl,DesktopPlatformImpl}.java`.

### 3.3 EvergreenHUD — enlarge the HUD registry immediately

Repo: https://github.com/Polyfrost/EvergreenHUD , GPL-3.0, snapshot
`579dd81068bbc25ff22e0e24f83a88736a789f4f`. Implementation:
`src/main/kotlin/org/polyfrost/evergreenhud/client/hud/`.

- Combat: CPS, Keystrokes, Mouse Strokes, Combo, Reach, Block Place Count.
- Player: Armor Status, Potion Effects, Inventory, Item Counter, Item Tracker, Item Lore, Saturation,
  Player Preview, Player Head.
- World: Position, Facing, Direction/compass strip, Speed, Biome, Block Above, Day, In-Game Time, Entity Counter.
- Performance/session: FPS (average/median/percentiles), Ping, TPS, Memory, Server Address, Play Time,
  Resource Pack.
- Clocks/custom/online: analogue Clock, Digital Clock, Custom Text, Custom Image, Shape, Weather, Social Stats,
  Battery, Shader pack.
- Tree also contains `media/{LyricsHud,MediaCard,MediaHud}.kt` and OS backends under `utils/media/` — a ready
  design for Now Playing title/artist/progress/lyrics.
- Useful polish: custom keystroke rows/colours/fade and mouse trail; armour durability/percent/name/count;
  inventory ender-chest and held-shulker preview; shared font/colour/background/radius/shadow/padding defaults;
  cached text HUD and value gradients (`utils/{CachedTextHud,ValueGradient}.kt`).

### 3.4 Chatting — nearly the whole chat gap in one repo

Repo: https://github.com/Polyfrost/Chatting , GPL-3.0, snapshot
`3abb4572d94cbbe8969ac73ce4a749a0de0f1227`.

- Default ALL/PARTY/GUILD/PM tabs, shift-click multi-select, outgoing channel routing, custom prefix/suffix/
  substring/regex tabs: `src/main/kotlin/org/polyfrost/chatting/chat/{ChatTab,ChatTabs,ChatTabsJson,ChatTabsRenderer}.kt`;
  guide `docs/chattabs.md`.
- Copy/delete/save-message-as-image to file/clipboard, search, clear history, Ctrl+right-click copy:
  `src/main/java/org/polyfrost/chatting/chat/{ChatButtons,ChatHover,ChatScreenshot}.java`.
- Movable/scalable HUD with exact width, separate open/closed heights, background/radius/shadow/fade:
  `chat/ChatDimensions.kt`, `hud/ChatWindowHud.kt`, `config/ChattingConfig.kt`.
- 3D-layer chat heads, chat peek while moving, new-message animation, smooth scrolling, command shortcuts:
  `chat/{ChatHeads,ChatScrolling,SmoothChat,ChatShortcuts}.kt`.

### 3.5 PolyPatcher — performance and settings catalogue

Repo: https://github.com/Polyfrost/PolyPatcher . **License:** CC BY-NC-SA 4.0, with some LGPL Lithium/Hydrogen
code; noncommercial/share-alike is not a fit for arbitrary closed distribution. Snapshot
`71e7fa1d7eca77b59a92a635e7660c1c414069bc`.

Best merges, with exact implementation locations:

- HUD FBO caching + cache FPS: `src/main/java/club/sk1er/patcher/screen/render/caching/HUDCaching.java` and
  `mixins/performance/hudcaching/`. This is a second implementation oracle for our top performance gap.
- Occlusion/entity culling, exclusions for nametags/dragons/withers/armour stands:
  `util/world/render/culling/EntityCulling.java`, `mixins/performance/EntityRendererMixin_EntityCulling.java`.
- Chunk update limit, render visibility scan cap, lazy work:
  `mixins/features/ChunkRenderDispatcherMixin_LimitUpdates.java`,
  `mixins/performance/{RenderGlobalMixin_LimitVisGraphScan,VisGraphMixin_LimitScan}.java`.
- Tile-entity distance/batching/unload and special-entity single rendering:
  `mixins/performance/{RenderChunkMixin_OptimizeSpecialTileEntities,TileEntityRendererDispatcherMixin_BatchDraw,WorldMixin_TileEntityUnload}.java`.
- Font data caching/optimized renderer, batch model/textured-quad draws:
  `mixins/performance/{FontRendererMixin_Optimization,ModelRendererMixin_BatchDrawing,TexturedQuadMixin_BatchDraw}.java`.
- Memory/startup: entrypoint caching, parallel ASM discovery, skip first model bake, FastUtil registry changes,
  compact trigonometry LUTs, reduced `BlockPos`/`EnumFacing` allocations, texture/enchantment/NBT/network-payload
  leak fixes under `mixins/performance/` and `mixins/performance/forge/`.
- Useful player options: per-state FOV (sprint/fly/bow/speed/slowness/water), unfocused FPS/sound, raw modern
  key handling, natural capes, fullbright/smart fullbright, clean projectiles, entity render distances,
  unstacked ground items, static items, overlay opacity/height controls, separate F3+S/F3+T reloads.
- UI/screens: compact consecutive chat with timeout, safe chat clicks, image-link preview, item damage/count/
  enchant glances, protection percentages, inventory scale/position, click-out-to-close, smart disconnect,
  screenshot manager with copy/upload/favourite/delete/preview.

The complete option list is in `README.md`; central option declarations are in
`src/main/java/club/sk1er/patcher/config/PatcherConfig.java`.

### 3.6 OneLauncher Rust backend

Repo: https://github.com/Polyfrost/OneLauncher , GPL-3.0-only, Rust 1.97, snapshot
`acbdd2de401137639cff662c084c3a5739d05692`.

Packages map directly to launcher gaps:

- `packages/oneclient_auth` + `oneclient_core/src/accounts.rs` — account flows/store.
- `packages/oneclient_mc/src/{download,profile}.rs` — Minecraft install/profile resolution.
- `packages/oneclient_java` + `oneclient_core/src/java_store.rs` — Java discovery/provisioning.
- `packages/oneclient_content/src/modpacks/{install,mrpack,update,remove,share,duplicates,unlisted}.rs` —
  modpack install/update/dedupe/import/export.
- `packages/oneclient_db/src/models/{cluster,cluster_bundle,cluster_optional_mod,setting_profile,game_session,java}.rs`
  — instance/bundle/profile/session persistence.
- `packages/oneclient_app/src/{crash_report,launcher,updater,account_prompt}.rs` — crash surface and updating.
- `packages/oneclient_polyplus/src/{instances,models}.rs` — OneClient bundle enablement on imported instances.

Changelog ideas worth copying: preserve manually dropped resource packs, legacy-version profile resolution,
per-version memory presets capped at half RAM, launcher crash log, G1 concurrent `System.gc()`, duplicate mod
handling, OneClient bundles on imported instances, and OneConfig-aware crash-dialog install.

### 3.7 Other Polyfrost repos with concrete features

| Repo | License | Features to mine |
|---|---|---|
| https://github.com/Polyfrost/OverflowAnimationsV2 | GPL-3.0 | Sneak/cape/backwards-walk animations, 1.8 hurt tilt, red damage tint on armour/held items/capes, Dinnerbone, old camera, third-person crosshair, 1.7/1.8 tab, inventory effects, old tooltips/slots/chat, sky/fog/light fixes and server-authorized old mechanics. |
| https://github.com/Polyfrost/OverflowParticles | GPL-3.0 | Per-particle hide, tint/replace colour, 0.5–5x size, up to 10x spawn multiplier, lifetime fade. |
| https://github.com/Polyfrost/PolyPlus | GPL-3.0 | First-launch setup (sprint, motion blur, GUI scale), branded loading, bad-memory warning, raw-input switch on 1.8.9. |
| https://github.com/Polyfrost/CrashPatch | GPL-3.0 | Keep game alive after crash, recovery UI/log workflow; complements our missing crash handler/minidump. |
| https://github.com/Polyfrost/PolyCrosshair | GPL-3.0 | Standalone custom crosshair and third-person/GUI controls. |
| https://github.com/Polyfrost/PolyNametag | GPL-3.0 | Standalone nametag opacity/shadow/own-nametag behaviour. |
| https://github.com/Polyfrost/PolySprint | AGPL-3.0 | Toggle sprint/sneak behaviour and server-safe controls. |
| https://github.com/Polyfrost/VanillaHUD | GPL-3.0 | Restyle vanilla hotbar/status/tab/title/actionbar/scoreboard; recent changelog has redraw-only-on-change caching and 1.8.9 optimizations. |

---

## 4. Rust crates/libs — best five and secondary finds

### Top five

| Crate/lib | Version + license verified 2026-12-18 | What it solves for Lunar One |
|---|---|---|
| https://github.com/makoclient/makoclient | Workspace snapshot above; GPL-3.0 | The only audited full Rust 1.8.9 answer: `mako-protocol` protocol 47 codec/client/crypto/NBT/chunks; `mako-render`; `mako-physics`; `mako-world`; `mako-mods`; HUD/menu; Tauri launcher. `mako-difftest` supplies the correctness methodology, and `mako-peakstone` supplies sandboxed WASM modules. Use as GPL reference or accept GPL for derived distribution. |
| https://crates.io/crates/mc-launcher-core / https://github.com/Star-tears/mc-launcher-core | 0.1.2, MIT | Permissive launcher SDK: version inheritance, vanilla/Fabric/Quilt/Forge/NeoForge install, libraries/assets/natives with checksums, Microsoft PKCE/Xbox/XSTS/Minecraft login helpers, progress callbacks, structured Java commands and per-profile isolation. It is not a network protocol or GUI; Java runtime provisioning remains ours. |
| https://crates.io/crates/molang / https://github.com/bedrock-crustaceans/molang | 1.0.0, Apache-2.0; Rust 1.92+ | Pure-Rust Molang compiler + VM. `QueryTable`, host variables/context, client arrays, custom math, evaluation budgets, cache, versioned parsing, `strict-math` and `platform-quirks`. Add Lunar's `lunar`/`option` dialect and run `molangkit` conformance cases. New crate (103 downloads at snapshot), so conformance-test before replacing the current evaluator. |
| https://crates.io/crates/bevy_silk / https://github.com/ManevilleF/bevy_silk | 0.10.0, MIT | Verlet cloth implementation with pinned points, constraints/sticks, gravity/friction, acceleration smoothing, optional Avian/Rapier collisions. Port the small solver into our 5x8 cloak grid; do not pull Bevy into the Java helper just for cloth. |
| https://crates.io/crates/image / https://github.com/image-rs/image | 0.25.10, MIT OR Apache-2.0; Rust 1.88+ | `webp` feature uses pure-Rust `image-webp`; PNG/JPEG/GIF and resizing/encoding for cosmetics, badges, sprays and screenshot-chat. Keep `.mcmeta` as a small `serde_json` model with frame ordering, per-frame duration, interpolation and strip slicing; no superior dedicated mcmeta crate was found. |

### Secondary Rust finds

- **`bedrock-skin` 0.2.9** — https://crates.io/crates/bedrock-skin ,
  https://github.com/THEBOSS9345/bedrock-skin-rs , **Unlicense**, Rust 1.88+. Parses modern and pre-1.12 Bedrock
  geometry, resource patches and Blockbench animation JSON with keyframes/smooth interpolation/Molang; renders
  skins/capes/armour/held items to PNG/GIF in a safe software rasterizer. Excellent preview/turntable oracle and
  a possible parser base. Not GeckoLib-specific; validate Lunar easing/query semantics separately.
- **`bbmodel-rs` 0.1.0** — https://crates.io/crates/bbmodel-rs , **MIT**, edition 2024. Tiny 391-line
  `.bbmodel` data model with serde/glam options, only 41 downloads and no repository link. Useful schema seed,
  not a renderer. No crates.io result for `geckolib` existed.
- **`nolana` 1.0.0** — https://crates.io/crates/nolana , https://github.com/arexon/nolana , **MIT**. Smaller
  alternative Molang parser (~3k Rust lines). `molang` has the stronger VM/host/determinism story; Nolana is a
  useful second parser for differential tests.
- **`webp` 0.3.1** — https://crates.io/crates/webp , **MIT OR Apache-2.0**. libwebp FFI conversion/encoding
  alternative if `image-webp` misses an encoding feature; prefer `image` for the existing pure-Rust decode path.
- **OneLauncher** and **QuantumLauncher** (https://github.com/Mrmayman/quantumlauncher) are production Rust
  launcher references, both GPL-3.0. OneLauncher has the more relevant instance/bundle/content architecture.
- **RustCraft** is source-available noncommercial, not a permissive dependency. **Mako** remains the stronger
  Rust 1.8.9 client reference.

---

## 5. Module/options data to expand beyond Lunar's public ~110

### 5.1 Direct Lunar registry and option extraction

Use Reversal in this order:

1. `ModsSettings.java` for real registration and category ownership.
2. `tools/mappings-snapshot/restructure/module-renames.tsv` for names; filter out `*Debug*`, child mods,
   duplicate handler classes, and internal tests before assigning user-visible module IDs.
3. Run `OptionDumpMod`'s `dumpAllOptionManagerStructures` and `dumpAllFeatureStructures`; ingest both text dumps
   into the module registry generator. They contain option IDs and hierarchy plus category/slider/colour counts.
4. Cross-check labels against `src/main/resources/lang/lunar/en_US.json` and stock defaults against all three
   `assets/profiles/*/mods.json`.

High-value module names visible in the 2.22.35 map that go beyond the older 46/110 lists include `AudioSubtitles`,
`HorseStats`, `F3Display`, `InventoryHud`, `HotbarKeyOverlay`, `InventorySearch`, `ItemDropProtection`,
`SlotBinding`, `SlotLocking`, `Minimap`/Bettermap, `LightOverlay`, `ShulkerPreview`, `StorageOverlay`,
`DungeonWaypoints`, `DungeonSecretWaypoints`, `PanoramaMaker`, `Radio`, `SoundChanger`, `KillSounds`,
`KnockbackTrainer` + stats/graph/jump-timing, `TeamView`, and a large current SkyBlock suite (dungeon solvers,
waypoints, fishing/farming/visitor trackers, Kuudra, Slayer, Bazaar, wardrobe/inventory helpers).

### 5.2 OneClient additions

Prioritize the Evergreen list in §3.3, Chatting tabs/search/screenshots/heads, and these standalone bundle
modules missing or weak in a Lunar-only registry: `Noteable`, `Favorita`, `SmartSearch`, `PackedPacks`,
`BetterScreens`, `ScreenCapper`, `ChatBlock`, `ChatTweaks`, `ConfirmResetKeys`, `ConfirmDisconnect`,
`DroppedItemTweaks`, `RenderTweaks`, `OverlayTweaks`, `ShakeTweaks`, `TooltipScroll`, `MountOpacity`,
`LegacyWaveyCapes`, `Urchin`, `Spark` profiling, and `WindowsPriorityBoost`.

### 5.3 luka additions

All have concrete paths under `cbui-ornithe/src/main/java/dev/cbui/`:

- Input/movement: `feature/snaptap/SnapTapModule.java`, `rawinput/RawInputModule.java`,
  `lookaround/LookAroundModule.java`, `snaplook/SnapLookModule.java`, `steadycam/SteadyCamModule.java`.
- Inventory/HUD: `hotbarwheel/HotbarWheelModule.java`, `centerinventory/CenterInventoryModule.java`,
  `breakprogress/BreakProgressModule.java`, `grounditems/GroundItemsModule.java`,
  `saturation/SaturationModule.java`, `leveldigits/LevelDigitsModule.java`.
- Social/session: `autoreconnect/AutoReconnectModule.java`, `chatmacros/ChatMacrosModule.java`,
  `nowplaying/NowPlayingModule.java`, `hypixel/QuickPlayScreen.java`, `hypixel/SessionStatsModule.java`,
  `leaveguard/LeaveGuardModule.java`, `online/LukaOnlineModule.java`.
- Capture/replay: `instantreplay/InstantReplayModule.java`, `shotchat/` (desktop capture, clipboard server,
  PNG repack, upload queue), and top-level `subframe-ornithe/`.
- Performance/recovery: `crashguard/` (GL rescue + recovery + log paste), `profiler/FpsProfilerModule.java`,
  top-level `bakeplus-ornithe/` and `hcfopt-ornithe/`.
- World/render: `soundmixer/`, `skyclock/`, `skyhorizon/`, `weather/`, `worldfx/`, `labels/` (batched labels),
  `renderscale/`, `viewangle/`, `viewoverlays/`, `hitboxes/`, `hideblocks/`.
- Migration/config: `config/LunarImport.java`, `StylePresets.java`, `ProfileFiles.java`, `OptimalPreset.java`.
  These are useful even if no luka module code is ported.

### 5.4 LiquidBounce legacy additions

Source root:
`liquidbounceplusreborn/LiquidbouncePlus-Reborn/src/main/java/net/ccbluex/liquidbounce/features/module/modules/`.

- Client/UI: `client/{HudDesigner,NewGUI,ClickGUI,HUD,NameProtect,MidClick,AutoDisable,Cape,Animations}`.
- Render: `render/{FollowTargetHud,Breadcrumbs,JumpCircle,AttackEffect,EnchantEffect,HoverDetails,ItemESP,BlockESP,BorderWarn,Chams,ESP2D,ItemPhysics,PlayerEdit}`.
- Player automation/options: `player/{AutoTool,InvManager,AutoRespawn,AntiAFK,KeepAlive,PotionSaver,FastUse}` and
  `combat/{AutoPot,AutoSoup,AutoWeapon}`.
- Movement: `movement/{MovementCorrection,SafeWalk,NoWeb,NoJumpDelay,PerfectHorseJump,InventoryMove,TargetStrafe,Parkour}`.
- Server-specific implementations live under `movement/speeds/{aac,hypixel,matrix,ncp,other,spartan,spectre,verus,vulcan}/`.
  Treat those as mode names under one Speed module, not hundreds of independent top-level modules.

### 5.5 General 1.8.9 feature-to-mod crosswalk

https://microcontrollersdev.github.io/Alternatives/1.8.9/lunar_client (source file:
https://github.com/MicrocontrollersDev/Alternatives/blob/main/docs/1.8.9/lunar_client.md) maps Lunar settings to
working community mods. It adds concrete candidates for chat filters/channel hiding, AutoFriend/AutoGG/AutoTip,
LevelHead, Hypixel autocomplete, BedWars stats/resources/coloured beds/hardcore hearts, WAILA, chunk borders,
WorldEdit CUI, Mumble Link, Quickplay, 3D skin layers, Discord presence, in-game account/server switching,
resource-pack management, and raw-input polling fixes. Repository license was `NOASSERTION`; use the factual
links/names, not copied prose.

---

## 6. Scratch artifacts and verification

Scratch root: `C:\Users\jpzan\AppData\Local\Temp\swarm\web`.

- Blobless, no-checkout clones (metadata/tree only): `OneLauncher`, `DataStorageV2`, `Lunar-Client-Reversal`,
  `makoclient`, `luka-client`, `lunar-mappings`, `minecraft-lunar`, `OneConfig`, `PolyPatcher`, `EvergreenHUD`,
  `Chatting`, `LiquidbouncePlus-Reborn`.
- Small extracted data: `lunar-cosmetics.json` (5,582 entries), `lunar-emotes.json` (182), `lunar-en_US.json`,
  `lunar-arena-mods.json` (36 modules), `lunar-module-renames.tsv` (764 rows), and
  `oneclient-189-mod-paths.txt` (102 bundle entries).
- GitHub repository/search responses and the blocked code-search/searchcode/grep.app responses are also there.
  No jar, class, native library, texture pack, or release binary was committed or added to the project tree.

**Recommended implementation order:** Reversal option/module dump → OneClient HUD/chat/PolyPatcher ports → Mako
protocol/difftest study → Rust `molang` conformance → `bedrock-skin` preview parsing → `bevy_silk` cloak solver.
