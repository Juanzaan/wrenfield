# 91 - 1.8.9 performance intel sweep (web)

Date: 2026-12-18. Worker: web-intel agent 4. Mission: current 1.8.9 performance
mods, forks, benchmarks and techniques since research/76, ranked by expected FPS win
for this client. Scratch: `%TEMP%\swarm\intel4\` (nothing executed; no binaries run).

**Tags.** `[WEB]` = found on the web/GitHub/Modrinth listing, not verified in source
here. `[DOC]` = already established in a prior dossier in this repo (76, 70, 32, 18).
`[INFERRED]` = reasoned consequence, not directly observed. `no-data` = searched,
nothing found. No in-game benchmark was run by this worker.

**Method.** Web search plus Modrinth API v2 queries (project/version metadata,
changelogs, bodies) and GitHub/Modrinth pages. No repo was cloned this pass; class
names marked `[DOC]` come from research/76, which did clone and read them.

---

## 0. Headline

- The 1.8.9 performance ecosystem has moved since 76. There is now a real
  Sodium-class stack on Ornithe/Legacy Fabric: **Argentum** (Celeritas-based, ARR),
  **Sulfide** (Sodium 0.6 based, requires Radium 0.8.7+), **Radium** (Sodium fork,
  repo now 404), **Carbon** (Embeddium/Sodium fork), **Nothirium 1.8.9 port**, and a
  WIP **VulkanMod + LWJGL3 1.8.9** renderer `[WEB]`.
- **PolyPatcher is still the densest open Java technique source** for 1.8.9. Its
  changelog and README name every optimisation: font display-list cache, batch model
  rendering, special tile entities once per frame, tile-entity render distance,
  entity culling with interval, back-face culling, chunk update limit, Compact LUT
  (explicitly replacing BetterFPS/OptiFine fast math), EnumFacing allocation
  reduction, ResourceLocation dedup, HUD caching `[WEB]`.
- **JVM story is split.** Forge 1.8.9 is still a Java 8 runtime (Parallel GC default;
  `-XX:+UseG1GC` needed). Ornithe/Legacy Fabric 1.8.9 can run on Java 25 with
  Legacy LWJGL3, which unlocks ZGC and compact object headers `[WEB]`. Our launcher
  ships `jre-legacy` (Java 8) today `[DOC README]`, so ZGC is a runtime-change lane,
  not a flag flip.
- **The one measured 1.8.9-vs-modern table found** (vendor blog, one rig) puts Forge
  1.8.9 + OptiFine + 15 legacy mods at 142 avg / 38.6 1% low / stutter every ~5 s,
  versus modern Fabric + Sodium at 480 avg / 182 1% low `[WEB]`. Treat as shape, not
  truth: hardware and Java versions differ.
- **No independent 1.8.9 FPS benchmark of Argentum, Sulfide, Nothirium, EntityCulling
  1.8.9, Phosphor Legacy or FoamFix was found.** Most publish no number at all.
  The measured table in §3 is the whole corpus, with its caveats.
- Biggest transferable wins for us, in order: **Sodium-class chunk pipeline**,
  **async entity/block-entity occlusion**, **font display-list + width cache**,
  **HUD FBO correctness**, **Phosphor-style lighting**, **tile-entity distance and
  batch draw**, **JVM GC tuning**. Rust/JNI is a good fit for the mesh/sort/occlusion
  parts and a bad fit for leaf calls (our own `light` 0.72x and `deflate` 0.82x
  medians are the evidence `[DOC 76]`).

---

## 1. Inventory

### 1.1 OptiFine alternatives and forks (1.8.9)

| Project | Repo / page | License | What it is | 1.8.9 status |
|---|---|---|---|---|
| OptiFine HD U M6_pre2 | https://optifine.net | ARR | The reference client; Fast Render, Render Regions, Smart Animations, math, chunk loading | Latest 1.8.9 build `[WEB]` |
| OptiFabric / Legacy OptiFabric | https://github.com/tildejustin/optifabric ; Modrinth `legacy-optifabric` | no-data (not read) | Runtime bridge that patches OptiFine into Fabric; requires the OptiFine jar in `mods/` | Works on 1.8.9 Legacy Fabric `[WEB]` |
| Argentum (+ Extras, Cera) | https://github.com/QuicksilverMC/Argentum | ARR (Celeritas LGPL-3.0, SwanSong OSL-3.0) | OptiFine-class renderer replacement for Ornithe 1.8.9 | Ornithe 1.8.9, 1.3.1 (2026-12-16) `[WEB]` |
| TotallyFine | https://github.com/Coccocoahelper/TotallyFine | LGPL-3.0 `[DOC 76]` | OptiFine-replacement details + particle culling | Ornithe 1.8.9 `[DOC 76]` |
| NotFine | https://github.com/jss2a98aj/NotFine | no-data | Extra video settings + leaf render modes | **No 1.8.9 build**; 1.7.10 only `[DOC 76]` / `[WEB]` |
| Polydium (VulkanMod+) | https://github.com/Polyfrost/Polydium | Polyform Shield | Vulkan backend plus assorted client optimisation | Modrinth lists 1.8.9 among versions, but the body targets 1.21.11-26.1.2 `[WEB]` - ambiguity, treat as modern until a 1.8.9 file is read |
| VulkanMod-LWJGL3-1.8.9 | https://github.com/hopccne/VulkanMod-LWJGL3-1.8.9 | no-data | Full 1.8.9 render modernization: LWJGL2 to LWJGL3, OpenGL to Vulkan, plus its own culling/batching/chunk building. The Ornithe showcase calls the engine "Kalia" `[WEB]` | WIP `[WEB]` |

`OptiFine alternatives` list (LambdAurora) has a 1.8.9 page: https://alternatives.microcontrollers.dev/1.8.9/modlist `[WEB]`.

### 1.2 Sodium / Embeddium-class renderers ported to 1.8.9

| Project | Repo / page | License | Technique | Measured claim |
|---|---|---|---|---|
| Argentum | https://github.com/QuicksilverMC/Argentum | ARR | Celeritas terrain meshing; instanced entity rendering (players, mobs, animals, attachments); block-entity instancing/baking; optimized nametags, clouds, rain, snow, font, HUD; entity + particle occlusion culling; direct-to-window rendering | none published `[WEB]` |
| Sulfide (formerly ZDraw) | https://modrinth.com/project/8SXz1rAx | no-data (API did not resolve the project) | Based on Sodium 0.6; requires Radium 0.8.7+; 1.8.9 Legacy Fabric/Ornithe | none published; `1.5-SNAPSHOT` `[WEB]` |
| Radium | https://github.com/SonaGG/Radium (404 on 2026-12-18) | LGPL-3.0 `[DOC 76]` | Sodium fork "made to have compatibility with 1.8.9" | none published `[WEB]` |
| Carbon | https://github.com/ChlorineMC/Carbon-Mod | LGPL-3.0 `[DOC 76]` | Embeddium/Sodium fork on Legacy Fabric; buffer arenas, graph culling, compact vertex format | no 1.8.9 number; upstream Sodium claims large gains `[DOC 76]` |
| SaltLib | https://github.com/DeexCoding/SaltLib | zlib-style custom `[DOC 76]` | Sodium-like chunk renderer | Author: "seems like only 10% with modern devices", more on Intel iGPU `[DOC 76]` |
| Nothirium 1.8.9 port | https://github.com/my-life-is-bad/Nothirium-1.8.9-port | ARR | Section render cache, per-pass VBOs, threaded compile, translucent sort; requires RenderLib 1.8.9-1.4.5 | "Significantly improves chunk rendering performance" `[WEB]`, no number |
| Sodium Forge 1.8.9 port | Hypixel thread https://hypixel.net/threads/sodium-1-8-9-forge-port.5851372 | no-data | Port of the Legacy Fabric Sodium to Legacy Forge | none `[WEB]` |

**Note on the name "Radium".** Modrinth `radium` is a modern Forge/NeoForge Lithium fork (source `Reforged-Hub/radium-upstream`) `[WEB]`. The 1.8.9 Radium is the SonaGG Sodium fork `[DOC 76]`. They are different projects `[INFERRED]`.

### 1.3 Culling, memory, lighting, networking, ticking, HUD, caps, pregen

| Project | Repo / page | License | Exact technique / class | 1.8.9 |
|---|---|---|---|---|
| EntityCulling | https://github.com/tr7zw/EntityCulling | tr7zw Protective License | Async voxel path-tracing; `OcclusionCullingInstance.isAABBVisible`, `CullTask.run`, `FastBrickedCache` `[DOC 76]` | Yes, Modrinth lists 1.8.9 `[WEB]` |
| EntityCulling 1.8.9 port | https://modrinth.com/mod/entityculling-1-8-9-port | no-data | Same algorithm, mixin port; requires RenderLib 1.8.9-1.4.5 | `1.8.9-6.5.0` `[WEB]` |
| FoamFix | https://github.com/asiekierka/FoamFix | GPL-3.0 with classpath exception `[DOC 76]` (Modrinth: LicenseRef-Custom) | `PropertyValueMapper` state bit-packing, `Deduplicator`, `BlockPosPatch`, registry bitsets | Yes `[WEB]` |
| Phosphor-Legacy | https://github.com/Grayray75/phosphor-legacy | LGPL-3.0 | Lighting engine rewrite; `LightingEngine`, `PooledLongQueue`, `WorldChunkSlice` `[DOC 76]` | Yes `[WEB]` |
| Phosphor Legacy Forge | https://github.com/HowardZHY/Phosphor-Legacy-Forge | GPL-3.0-or-later | Same, Forge port | Yes `[WEB]` |
| BetterFps | https://github.com/Guichaguri/BetterFps | LGPL-2.1 `[DOC 76]` | Rivens/Taylor trig, beacon/hopper throttles, TNT cap, chunk tick radius, model-box culling | 1.2.0 for 1.8.9 `[WEB]` |
| FastCraft | CurseForge; deobf https://codeberg.org/quat/fastcraft-deobfuscation | ARR `[DOC 76]` | Broad chunk/light/gen client+server optimisation | Yes; no reproducible number `[DOC 76]` |
| Patcher (original) | https://sk1er.club/mods/patcher | no-data | Sk1er HUD/entity/font/chunk fixes; base of PolyPatcher | 1.8.9 `[WEB]` |
| PolyPatcher | https://github.com/Polyfrost/PolyPatcher | CC BY-NC-SA 4.0 (Lithium/Hydrogen portions LGPL-3.0) | Full list in §2.1 | 1.8.9 Forge, `1.10.4` (2026-08-27) `[WEB]` |
| LegacyEnhance | https://github.com/Hankung7183/LegacyEnhance | CC BY-NC-SA 4.0 | Patcher + Lithium + Krypton + EntityCulling port; batch model draw, display-name cache | 1.8.9 Legacy Fabric; discontinued `[WEB]` |
| LegacyOptimize | https://github.com/Coccocoahelper/LegacyOptimize | LGPL-3.0 `[DOC 76]` | Lithium subset: data tracker lock, piston/redstone allocation, sine LUT, Direction | Yes `[DOC 76]` |
| legacy-krypton | https://github.com/LooFifteen/legacy-krypton | LGPL-3.0 `[DOC 76]` | Netty native compression/encryption, varint decode, auto-flush control | Yes `[DOC 76]` |
| Legacy VanillaFix | https://github.com/YetAnotherMcModder/Legacy-VanillaFix | MIT | Particle frustum culling, crash handling | Yes `[DOC 76]` |
| FPS Reducer | https://modrinth.com/mod/fps-reducer | ARR | Caps FPS when unfocused/idle, suppresses audio | `1.8.9-1.10.3` `[WEB]` |
| Idle Tweaks | https://github.com/Armandukx/IdleFPS | CC BY-NC-ND 4.0 | Reduces resource usage while backgrounded | Yes `[WEB]` |
| MenuFPSUnlocker | https://github.com/Ptk671/MenuFPSUnlocker | CC0 | Removes the menu FPS cap | Yes `[WEB]` |
| Async Logger | https://github.com/decce6/AsyncLogger | LGPL-3.0 | Async Log4j loggers + filtering on a dedicated thread (LMAX Disruptor) | Yes `[WEB]` |
| Ksyxis | https://github.com/VidTu/Ksyxis | MIT | Removes spawn chunks at world load | Yes `[WEB]` |
| Slipstream | https://github.com/rhysdh540/Slipstream | MIT | Optimized frame presentation on macOS | 1.8.9 Ornithe build exists `[WEB]` |
| MicroOptimizations | https://codeberg.org/MicrocontrollersDev/MicroOptimizations | LGPL-2.1 | Small Forge 1.8.9 optimisations | **Broken/discontinued** per its own page `[WEB]` |
| Max FPS | Modrinth `maxfps1.8.9` | GPL-3.0-or-later (modpack) | 1.8.9 performance modpack, 19 FPS mods | Yes `[WEB]` |
| FPSMaster | https://github.com/FPSMasterTeam/FPSMaster | GPL-3.0 | PvP client/mod with vanilla performance optimisations | Yes `[WEB]` |
| Rapid Optimization | Modrinth `rapid_optimization` | MIT (modpack) | Chinese optimization modpack, cross-version | Yes `[WEB]` |
| Polished GUI | Modrinth `polished-gui` | ARR | GUI bug fixes + performance | Yes `[WEB]` |
| Chunk-Pregenerator | https://www.curseforge.com/minecraft/mc-mods/chunkpregenerator | ARR | Async chunk pre-generation, retrogen, profiling | `1.8.9-4.4.9.1` (2026-01-25) `[WEB]` |
| Chunky | https://github.com/pop4959/Chunky | no-data | Chunk pre-generation for servers | 1.8.9 client support no-data `[WEB]` |

### 1.4 JVM / GC

| Guide | URL | What it says for 1.8.9 |
|---|---|---|
| MC Competitive Guide | https://mc-guides.codeberg.page/guide/setup/settings/jvm_arguments | Java 8: `-XX:+UseG1GC -XX:MaxGCPauseMillis=50 -XX:GCTimeRatio=99 -XX:+UseStringDeduplication`; 1.8.9 adds `-XX:+ExplicitGCInvokesConcurrent` (G1 only); Java 25 for Ornithe/Legacy Fabric with Legacy LWJGL3 `[WEB]` |
| MC Optimization Guide (Radk6/PTFE) | https://github.com/Polytetrafluoroethylene-PTFE/MC-Optimization-Guide | Forge 1.8.9 = Java 8; Ornithe 1.8.9 = Java 25 + Legacy LWJGL3; Java 8 flag is `-XX:+UseG1GC` (Parallel is default); Java 25 `-XX:+UseCompactObjectHeaders -XX:+UseZGC` `[WEB]` |
| Aikar G1 flags | https://aikar.co/2018/07/02/tuning-the-jvm-g1gc-garbage-collector-flags-for-minecraft/ | Server-oriented G1 set: `-XX:+UseG1GC -XX:+ParallelRefProcEnabled -XX:MaxGCPauseMillis=200 -XX:+UnlockExperimentalVMOptions -XX:+DisableExplicitGC -XX:+AlwaysPreTouch -XX:G1NewSizePercent=30 -XX:G1MaxNewSizePercent=40 -XX:G1HeapRegionSize=8M -XX:G1ReservePercent=20 -XX:G1HeapWastePercent=5 -XX:G1MixedGCCountTarget=4 -XX:InitiatingHeapOccupancyPercent=15 -XX:G1MixedGCLiveThresholdPercent=90 -XX:G1RSetUpdatingPauseTimePercent=5 -XX:SurvivorRatio=32 -XX:+PerfDisableSharedMem -XX:MaxTenuringThreshold=1` `[WEB]` |
| DataDalton guide | https://github.com/DataDalton/Minecraft-Performance-Guide | Java argument discussion, Aikar-derived `[WEB]` |
| Lunar memory tuning | research/70 M7 | `memorySavings` on sets `MinHeapFreeRatio=30`, `MaxHeapFreeRatio=40` via `HotSpotDiagnosticMXBean` `[DOC 70]` |

### 1.5 Rust / JNI native optimisation inside Java game clients

| Project | Repo | License | Technique | Measured claim |
|---|---|---|---|---|
| Oxidizium | https://github.com/Tater-Certified/Oxidizium | MIT (bundled Nalim jar GPLv3) | Rewrites Java classes in Rust; currently `MathHelper`; backends Panama, Nalim, Membrane; requires Java 22+ | Nalim roughly 3x faster than Panama for leaf calls, ~50x vs pre-FFM Panama on JDK 19 per Nalim README `[WEB]`; no 1.8.9 build |
| Ferrite | https://github.com/VoiceLessQ/Ferrite | no-data | "Calls into native Rust over JNI for the hot paths"; Java keeps Minecraft integration + mixins; Rust does per-tick math | none published `[WEB]`; for MC 26.3 |
| CoreSwap | https://github.com/unknowbug/CoreSwap | no-data | Worldgen core migrated from C++ to Rust behind a `worldgen.dll` JNI bridge (`Java_wg_CppWorldgen_*` to `wg_*`) | none published `[WEB]` |
| mcRust | https://bitz.is-a.dev/repos/mcRust | no-data | Offloads chunk meshing and entity frustum culling from JVM to Rust via Project Panama FFM | none published `[WEB]`; MC 26.3 |
| DarkClient | https://github.com/TheDarkSword/DarkClient | no-data | Rust modification framework; injects native library into a running Minecraft JVM and drives it through JNI; supports obfuscated MC up to 1.21.11 | none published `[WEB]` |
| Lunar One (ours) | this repo | private | Rust JVMTI agent + Java 8 helper; native kernels benchmarked through JNI | `mesh` 1.25x at 8 sections, `transform` 3.7x, `light` 0.72x, `deflate` 0.82x `[DOC 76/70]` |

---

## 2. Technique dossiers

### 2.1 PolyPatcher: the full 1.8.9 performance set

Repo https://github.com/Polyfrost/PolyPatcher, CC BY-NC-SA 4.0, fork of Sk1er Patcher `[WEB]`. Class paths below are from research/76's clone `[DOC 76]`; the feature names and changelog are `[WEB]`.

**Render / entity**

- Entity culling with a configurable interval (ms) and a "Smart Entity Culling" that disables itself under OptiFine shaders. Classes `util.world.render.culling.EntityCulling` `[DOC 76]`.
- Entity and player back-face culling (`Entity Back-face Culling`, `Player Back-face Culling`).
- Tile-entity render distance and faster tile-entity unloading (`TileEntityMixin_RenderDistance` `[DOC 76]`).
- Special tile entities (beacons) drawn once per frame instead of twice (1.10.0 changelog).
- Batch model rendering, one draw call (`ModelRendererMixin_BatchDrawing` `[DOC 76]`), plus reduced item-model quad counts (1.9.0).
- VisGraph scan limit (`VisGraphMixin_LimitScan` `[DOC 76]`).
- Chunk update limit (`ChunkMixin_Optimization` `[DOC 76]`), low animation tick 1000 to 500.
- Compact LUT / fast math, explicitly "replaces BetterFPS / OptiFine Fast Math" (1.10.0 changelog); `MathHelperMixin_CompactLUT` `[DOC 76]`.
- Reduced `EnumFacing` allocations (1.10.0 changelog).
- FastUtil in Forge internals; Forge block-state improvements; model transformation memory reduction (1.10.0).

**HUD / font**

- Optimized Font Renderer and Cache Font Data, with a published side-by-side video (`https://streamable.com/0oype9`) `[WEB]`.
- HUD caching plus a configurable cached-FPS count `[WEB]`; `screen.render.caching.HUDCaching` and `hooks.FontRendererHook` `[DOC 76]`.
- ResourceLocation string deduplication from Hydrogen (1.10.2), clearing the sin table for memory (1.10.2).
- Downscale pack images to 64x64.

**Lane for us.** Java patch for all of the above; the font/HUD pieces already have a Rust-side twin (glyph raster + string layout cache `[DOC 70]`). PolyPatcher is CC BY-NC-SA, so reimplement from the feature list, never paste.

### 2.2 Argentum / Celeritas (Ornithe 1.8.9 renderer)

Repo https://github.com/QuicksilverMC/Argentum, ARR. Bundles the LGPL-3.0 Celeritas renderer `[WEB]`.

**Techniques named in the README.**

- Rewritten terrain meshing from Celeritas (the Sodium-lineage section snapshot, async mesh, arena upload, graph culling shape described in 76 §2.1 `[DOC 76]`).
- Entity instancing for players, mobs and animals including armor and arrows; optimized nametags.
- Block-entity instancing and baking.
- Faster enchantment glint; item baking in GUIs.
- Rewritten text renderer (1.1.0) with modern font JSON providers (bitmap, space, reference, unihex) and the old ASCII sheet as fallback; a faster font path.
- Optimized cloud, rain and snow rendering; selected HUD elements.
- Entity and particle occlusion culling.
- Direct rendering: frames draw straight to the window instead of through Minecraft's framebuffer (1.1.0 changelog).
- Borderless fullscreen default (1.1.1); AMD driver fixes with Pylon (1.2.0).

**Measured claims.** None. No FPS number in the README, changelog or Modrinth body.

**Lane.** Mostly Java patch (GL submission must be on the render thread). The meshing and culling halves map to Rust native/off-thread if we ever own the world renderer. Reading it is fine; ARR means no code reuse.

### 2.3 Sulfide, Radium, Carbon, SaltLib, Nothirium

- **Sulfide** `[WEB]`: Sodium 0.6 based, 1.8.9 Legacy Fabric/Ornithe, `1.5-SNAPSHOT`, requires Radium 0.8.7+. The project page says "Why 1.8.9? Because PvP players are a stubborn bunch... the code was right there begging for optimization." License could not be read (Modrinth API did not resolve project `8SXz1rAx`). No numbers.
- **Radium** `[WEB]`/`[DOC 76]`: SonaGG's Sodium fork for 1.8.9; GitHub now returns 404, so source availability is currently no-data. LGPL-3.0 was read in 76.
- **Carbon** `[DOC 76]`: Embeddium/Sodium fork, LGPL-3.0; `GlBufferArena` best-fit suballocator, `ChunkGraphCuller.computeVisible` BFS, 20-byte `HFPModelVertexType`, bounded `ChunkBuilder` queue (2 tasks/worker).
- **SaltLib** `[DOC 76]`: zlib-style custom license; author claims ~10% on modern devices, more on Intel iGPUs. Only 1.8.9 Sodium-class project with an author estimate.
- **Nothirium 1.8.9 port** `[WEB]`/`[DOC 76]`: ARR, requires RenderLib. `SectionRenderCache` pooled 18^3 arrays, `RenderChunkTaskSortTranslucent` off-thread sort, `ChunkRendererDynamicVbo` sectorized persistent-mapped VBO, `availableProcessors() - 2` ForkJoin workers.

**Lane.** Java patch for GL and the render list; Rust native for mesh build, section cache and vertex sort; off-thread for the translucent sort and mesh workers. Our `mesh` kernel already wins at 8 sections (1.25x) `[DOC 76]`, so the Rust half is justified; the GL half is not.

### 2.4 VulkanMod-LWJGL3-1.8.9

Repo https://github.com/hopccne/VulkanMod-LWJGL3-1.8.9, license no-data `[WEB]`.

Readme: "A complete modernization of Minecraft 1.8.9's rendering pipeline", three layers: LWJGL2 to LWJGL3 migration, OpenGL 2.1 to Vulkan, and full 1.8.9 mod/server compatibility. The author in the Minecraft Forum thread says the project also contains hand-written 1.8.9 optimisations independent of the new renderer: culling, batching, multi-core chunk building, entity fixes; the OpenGL path still works on the fixed pipeline `[WEB]`. The Ornithe showcase calls the rendering engine "Kalia" with Vulkan 1.2 and OpenGL 4.1 backends and a modified Sodium extension `[WEB]`; whether the Reddit "Kalia" and this GitHub repo are the same project is `[INFERRED]`, not stated on either page I read.

**Measured claims.** None. Performance is described qualitatively ("Vulkan reduces draw call overhead significantly").

**Lane.** Not a near-term lane for us. It is a whole-renderer replacement. If it matures, it is a Java patch plus launcher/runtime work (LWJGL3), not a Rust kernel.

### 2.5 EntityCulling 1.8.9

- Upstream `tr7zw/EntityCulling`, tr7zw Protective License, now lists 1.8.9 on Modrinth `[WEB]`. Algorithm (from 76): DDA ray march from camera to the entity AABB's visible corners, 3-state cache (unknown/visible/hidden) in 8^3 tiles at 2 bits per block, runs on a worker thread, publishes a boolean per entity `[DOC 76]`.
- A separate "EntityCulling 1.8.9 port" exists on Modrinth `mod/entityculling-1-8-9-port` `[WEB]`, version `1.8.9-6.5.0`, requires `RenderLib v1.8.9-1.4.5`. License no-data.
- PolyPatcher ships its own GL-query variant with a configurable interval `[DOC 76]`.

**Measured claims.** Upstream: "drastically improve frame rate depending on entity count", no number `[WEB]`/`[DOC 76]`. No 1.8.9 benchmark found.

**Lane.** Off-thread Rust is the natural home (long ray marches, one byte result per entity). Per-AABB JNI would cross too often; GL-query variant must stay Java on the render thread.

### 2.6 Phosphor Legacy / Phosphor Legacy Forge

Repos https://github.com/Grayray75/phosphor-legacy (LGPL-3.0) and https://github.com/HowardZHY/Phosphor-Legacy-Forge (GPL-3.0-or-later) `[WEB]`.

Technique `[DOC 76]`: encode a position in one `long`; separate `PooledLongQueue` arrays for brightening and darkening per light level; de-duplicate scheduling; process light 15 down to 0; 5x5 `WorldChunkSlice` neighbour cache; defer work until the region is queried. `LightingEngine`, `WorldChunkSlice`, `LightingHooks`, `mixins.common.MixinChunk` `[DOC 76]`.

**Measured claims.** README has a benchmark image, no text number; claims "significant" CPU savings `[DOC 76]`. No independent 1.8.9 number found `[WEB]`.

**Lane.** Java patch first. Our `light` kernel measured **0.72x** through JNI at 8 volumes `[DOC 76]`, so a native light kernel is a loss. Off-thread only if we later own a flat-section light engine.

### 2.7 FoamFix 1.8.9

Repo https://github.com/asiekierka/FoamFix, GPL-3.0 with classpath exception `[DOC 76]` (Modrinth metadata says LicenseRef-Custom `[WEB]`).

Technique `[DOC 76]`: `PropertyValueMapper` assigns each block-state property a bit offset sized to its value count, so a state is one `int` and `withProperty` is mask/shift/or plus an array index; `FoamyBlockState`; `Deduplicator`/`DeduplicatingStorageTrove` intern equal model/transformation/array objects; `BlockPosPatch` rewrites `MutableBlockPos` field accesses to `Vec3i`; registry availability bitsets (`dynamicRegistrySizeScaling`).

**Measured claims.** Config text: ~48 MB from dynamic registry scaling; dedup reports bytes via `FoamFixShared.ramSaved`; no public FPS number `[DOC 76]`.

**Lane.** Java patch (object layout is Java's). Rust can hash candidate arrays, but crossing per object would eat the win.

### 2.8 BetterFPS and the Compact LUT lineage

- BetterFps https://github.com/Guichaguri/BetterFps, LGPL-2.1, 1.8.9 build 1.2.0 `[WEB]`. Techniques `[DOC 76]`: `RivensFullMath`/`RivensHalfMath`/`TaylorMath` trig, beacon effect throttle (100/200 ticks), hopper throttle (120-tick top-block cache, 2-tick transfer cooldown), `MAX_TNT_TICKS = 100`, chunk tick radius, `ModelBoxLogic` culling, fog clone.
- **No actively maintained 1.8.9 fork was found** `[WEB]`. PolyPatcher's Compact LUT explicitly replaces BetterFPS and OptiFine fast math `[WEB]`. Lithium's Compact Sine LUT is also ported in PolyPatcher and LegacyOptimize `[DOC 76]`.

**Measured claims.** None from BetterFPS. Community reports are mixed, some say it lowers FPS `[DOC 76]`.

**Lane.** Java patch. Our Rust side already has fast trig for HUD/waypoint ring math `[DOC 70]`.

### 2.9 FastCraft, Patcher, NotFine

- **FastCraft** (sfPlayer1, ARR): broad chunk/light/worldgen optimisation for client and server; no reproducible number; deobfuscation project at https://codeberg.org/quat/fastcraft-deobfuscation `[DOC 76]`.
- **Patcher** (Sk1er, https://sk1er.club/mods/patcher): original 1.8.9 mod; PolyPatcher is the maintained fork `[WEB]`. A Hypixel analysis thread claims "around a 30% increase in fps" `[WEB]`, but it is a forum estimate with no method.
- **NotFine** (https://github.com/jss2a98aj/NotFine): OptiFine alternative for 1.7.10; **no 1.8.9 build found** `[WEB]`. The 1.8.9 equivalents are TotallyFine and the relevant PolyPatcher/Argentum settings.

### 2.10 FPS caps, idle reduction, logging, load time

- **FPS Reducer** 1.8.9 (ARR) `[WEB]`: caps FPS when the window is unfocused or there is no input, reduces audio. Same idea as Lunar `shouldLimitUnfocusedFps`/`limitFps` 30 `[DOC 70]`.
- **Idle Tweaks** (CC BY-NC-ND 4.0) `[WEB]`: resource reduction while backgrounded.
- **MenuFPSUnlocker** (CC0) `[WEB]`: removes the menu cap, useful for menu-heavy clients.
- **Async Logger** (LGPL-3.0) `[WEB]`: async Log4j loggers + filtering on a dedicated LMAX Disruptor thread. Published benchmark: 10k simple messages 6146.1 ms to 141.2 ms; 10k with placeholders 6413.2 ms to 96.6 ms; 1.5k with throwables 19572.4 ms to 9.0 ms. This is logging overhead, not FPS, but it removes a real main-thread stall when a mod spams the log.
- **Ksyxis** (MIT) `[WEB]`: removes spawn chunks at load; load time and memory, not frame rate.
- **Slipstream** (MIT) `[WEB]`: macOS frame-presentation optimisation, "sometimes up to tripling your fps". The Windows analogue is the decoupled-present / pipelining path Lunar already ships (`decoupledPresent`, `betterPipelining` `[DOC 70]`).

### 2.11 Chunk pre-generation

- **Chunk-Pregenerator** (Speiger, ARR, closed): 1.8.9 build `1.8.9-4.4.9.1` released 2026-01-25 `[WEB]`. It pre-generates chunks asynchronously, has retrogen/profiling, and configures a CPU budget.
- **Chunky** (pop4959/Chunky): the open-source pregenerator. Its 1.8.9 client support was not verified `[WEB]`; it is primarily a server/modern tool.
- Technique for us: pre-generation removes worldgen and chunk-load stutter rather than raising steady-state FPS. It is a launcher tool or an off-thread Rust coordinator, not an in-client mixin.

### 2.12 Memory and GC tuning for 1.8.9

**Runtime split `[WEB]`.**

- Forge 1.8.9: Java 8. Java 8 defaults to Parallel GC, so `-XX:+UseG1GC` is the first flag.
- Ornithe/Legacy Fabric 1.8.9: Java 25 is supported when Legacy LWJGL3 is installed; that unlocks `-XX:+UseZGC` and `-XX:+UseCompactObjectHeaders`.

**Java 8 G1 set `[WEB]`.** `-XX:+UseG1GC -XX:MaxGCPauseMillis=50 -XX:GCTimeRatio=99 -XX:+UseStringDeduplication`, and for 1.8.9 specifically `-XX:+ExplicitGCInvokesConcurrent` (G1 only). Aikar's larger G1 set is server-tuned and should be tested on a client, not pasted blindly `[WEB]`.

**Measured GC table** from the Silence Hub blog `[WEB]`, one rig (Ryzen 7800X3D, 32 GB DDR5, 6 GB heap, 300 s, Hub 1 with 100 players):

| GC / runtime | Max pause | 1% low | 0.1% low |
|---|---:|---:|---:|
| Parallel GC, Java 8 baseline | 84.6 ms | 52.4 FPS | 18.2 FPS |
| G1GC optimized, Java 17/21 | 14.2 ms | 114.8 FPS | 64.2 FPS |
| Generational ZGC, Java 21 | <0.8 ms | 168.4 FPS | 142.1 FPS |

Caveat: the three rows change both GC and Java version, so the pause improvement is not attributable to GC alone `[INFERRED]`. It is still the only GC table with 1.8.9-adjacent framing found this pass.

**Lunar's own tuning** `[DOC 70]`: `memorySavings` sets `MinHeapFreeRatio=30` and `MaxHeapFreeRatio=40` through the HotSpot MXBean.

**Lane for us.** JVM flag. Concrete first cut: ship a tested G1 argument set for Java 8 (`-XX:+UseG1GC`, `-XX:MaxGCPauseMillis=50`, `-XX:GCTimeRatio=99`, `-XX:+UseStringDeduplication`, `-XX:+ExplicitGCInvokesConcurrent`, `-XX:+AlwaysPreTouch`, `-Xms = -Xmx`), and keep ZGC behind an "Ornithe + Java 25" profile because our launcher currently targets `jre-legacy` `[DOC README]`.

### 2.13 Rust/JNI in Java game clients

- **Oxidizium** (MIT) is the clearest published design: Java keeps Minecraft integration, Rust replaces leaf logic, and three FFI backends are compared. Its own README: Panama works on Java 22+, Nalim is about 3x faster than Panama for leaf calls, Membrane is experimental `[WEB]`. It currently replaces `MathHelper` only, which is exactly the kind of tiny leaf function where JNI overhead dominates `[INFERRED]`.
- **Ferrite**, **CoreSwap**, **mcRust**, **DarkClient** all put Rust behind JNI/FFM for either hot math, worldgen, chunk meshing or framework injection `[WEB]`. None publish FPS numbers.
- **What our own benchmarks say** `[DOC 76/70]`: coarse-grained pure loops win (`mesh` 1.25x, `transform` 3.7x), leaf-ish or memory-bound kernels lose (`light` 0.72x, `deflate` 0.82x). The rule for 1.8.9: one JNI call per batch, never per entity or per block; move data as flat primitive arrays; keep GL and world-object access on the Java side.

---

## 3. Measured claims (the whole corpus found)

| Claim | Source | Value | Context | Caveat |
|---|---|---|---|---|
| Patcher FPS gain | Hypixel analysis thread `[WEB]` | ~30% | Forge 1.8.9 | Forum estimate, no method |
| PolyPatcher on 1.8 Fabric | Polyfrost Modrinth versions page `[WEB]` | "at least 2x better FPS" | 1.8.9 Fabric/Ornithe vs Forge | Vendor claim, no benchmark shown |
| 1.8.9 Forge vs modern Fabric | Silence Hub blog `[WEB]` | 142 avg / 38.6 1% low / stutter ~5 s | 1.8.9 Forge + OptiFine + 15 legacy mods | Vendor blog, one rig; modern rows differ in Java and renderer |
| Modern Fabric + Sodium | Silence Hub `[WEB]` | 480 avg / 182 1% low | Modern Fabric | Same caveat |
| + SilenceUtils | Silence Hub `[WEB]` | 520 avg / 214.5 1% low | Modern Fabric | Vendor product |
| GC pauses | Silence Hub `[WEB]` | 84.6 ms -> 14.2 ms -> <0.8 ms max pause | Parallel/J8, G1/J17-21, ZGC/J21 | GC and Java version both change |
| PodCrash+ benchmark | Hypixel thread 1305771 `[WEB]` | vanilla ~168; Forge+OF ~170; Forge all mods ~157; PodCrash no mods ~116; PodCrash+OF ~160; PodCrash+mods ~140 | 1.8.9, i5-6500/RX480/8GB, 2-min TDM x3 | 2017, huge run-to-run spread (vanilla 156/158/189) |
| Polydium | Modrinth body `[WEB]` | +40% average FPS | Alongside OneClient modpack | Modern versions, not 1.8.9 |
| Slipstream | Modrinth body `[WEB]` | "up to tripling FPS" | macOS frame presentation | macOS only |
| SaltLib | Author quote `[DOC 76]` | ~10% | Modern devices, more on Intel iGPU | Author estimate, no method |
| Async Logger | Modrinth body `[WEB]` | 10k msgs 6146.1 -> 141.2 ms; placeholders 6413.2 -> 96.6 ms; 1.5k throwables 19572.4 -> 9.0 ms | Logging overhead | Not FPS |
| EntityCulling | Upstream description `[WEB]` | "drastically improve frame rate depending on entity count" | Any version | No number |
| Phosphor | README `[DOC 76]` | "significant" CPU savings | Lighting | Benchmark image only |
| FastCraft | Author claim `[DOC 76]` | broad FPS/TPS/lag-spike wins | 1.7.10-1.12.2 | No reproducible number |

**No-data for measured 1.8.9 FPS:** Argentum, Sulfide, Radium, Carbon, Nothirium 1.8.9, EntityCulling 1.8.9, Phosphor Legacy, FoamFix, BetterFPS, VulkanMod 1.8.9, LegacyEnhance, LegacyOptimize, legacy-krypton, FPS Reducer, Chunk-Pregenerator. None of these publish a controlled FPS number that was found.

---

## 4. Stack mapping

Lanes, as requested: **Java patch** (bytecode/mixin via our transformer), **Rust native** (JNI kernel), **off-thread** (Rust worker), **JVM flag**.

| Technique | Lane | Why | Evidence |
|---|---|---|---|
| Chunk mesh build | Rust native | Big pure loop over section data | `mesh` 1.25x `[DOC 76]` |
| Section render cache (18^3) | Rust native | Flat array gather, no objects | Nothirium `[DOC 76]` |
| Translucent vertex sort | Rust native / off-thread | Sort a large vertex buffer | `transform` 3.7x `[DOC 76]` |
| Async entity/block-entity occlusion | Off-thread | Long ray marches, one result per entity | EntityCulling `[DOC 76]` |
| Chunk-graph BFS culling | Rust native / off-thread | Graph traversal, plane tests, no allocation | Carbon `[DOC 76]` |
| Font display-list + width cache | Java patch | GL lists on the render thread | PolyPatcher/Lunar `[DOC 70/76]` |
| HUD FBO correctness + per-element cache | Java patch | Already Java helper | PolyPatcher/BeniCaching `[DOC 76]` |
| Phosphor lighting | Java patch | Native light loses | `light` 0.72x `[DOC 76]` |
| Entity culling (GL-query variant) | Java patch | GL must be on the render thread | PolyPatcher `[DOC 76]` |
| Tile-entity distance + batch draw | Java patch | Cheap branch, GL state | PolyPatcher `[WEB]` |
| Particle frustum culling | Java patch | Per-particle branch; JNI costs more | VanillaFix/TotallyFine `[DOC 76]` |
| VisGraph scan limit | Java patch | One early return | PolyPatcher `[DOC 76]` |
| Compact LUT / fast math | Java patch | Java math calls | PolyPatcher/BetterFPS `[WEB]` |
| EnumFacing allocation reduction | Java patch | Java allocation site | PolyPatcher `[WEB]` |
| ResourceLocation dedup | Java patch | Java strings | PolyPatcher/Hydrogen `[WEB]` |
| BlockState bit-packing | Java patch | Java object layout | FoamFix `[DOC 76]` |
| Model/quad dedup | Java patch | Java object graph | FoamFix/FerriteCore `[DOC 76]` |
| Async logging | Java patch | Log4j config + Disruptor | Async Logger `[WEB]` |
| Chunk update limit / lazy loading | Java patch | Rebuild loop is Java | PolyPatcher/Lunar `[DOC 70]` |
| FPS cap / idle reduction | Java patch + JVM flag | Loop cap plus heap ratios | FPS Reducer, Lunar `[DOC 70]` |
| G1 tuning on Java 8 | JVM flag | GC flags | MC guides `[WEB]` |
| ZGC / compact headers | JVM flag | Requires Ornithe + Legacy LWJGL3 + Java 25 | MC Optimization Guide `[WEB]` |
| Chunk pre-generation | Off-thread / launcher | Generation off the render thread | Chunk-Pregenerator `[WEB]` |

---

## 5. Top 10 by expected FPS win

Criterion: expected steady-state FPS gain for a typical 1.8.9 client (PvP, Hub, SkyBlock), assuming the technique is implemented well. Effort is for us: S, M, L, XL. Every multiplier without a `[WEB]` number is `[INFERRED]` from the technique and from the corpus; I did not benchmark.

| # | Technique | Source (repo, license) | Expected win | Why | Lane | Effort |
|---:|---|---|---|---|---|---|
| 1 | Sodium-class chunk render pipeline: async mesh, section cache, VBO arena, BFS graph culling, compact vertices | Argentum (ARR) / Carbon (LGPL-3.0) / Nothirium 1.8.9 port (ARR) / Sulfide (no-data) | Very high in world scenes; no 1.8.9 number | Chunk rendering is the largest CPU job in 1.8.9 and the only class of mod that rewrites it; every port exists because it pays | Java patch (GL) + Rust native (mesh/cache) + off-thread (workers) | XL |
| 2 | Async voxel occlusion culling for entities and block entities | EntityCulling (tr7zw Protective) / 1.8.9 port (no-data) / PolyPatcher (CC BY-NC-SA) | High when entity count is high; "drastic" but unmeasured `[WEB]` | Removes whole renders behind walls; runs on spare cores; cheap per result | Off-thread Rust | M |
| 3 | FontRenderer string display-list cache + width memo | PolyPatcher (CC BY-NC-SA) / Lunar R1 `[DOC 70]` | High in HUD/chat/sign-heavy scenes | Every HUD string is re-tessellated every frame otherwise; cache hit is one `glCallList` per texture pass | Java patch + Rust HUD glyph cache | S-M |
| 4 | HUD FBO cache with dirty flags, correct blend, per-element measure cache | PolyPatcher/BeniCaching (custom) / Lunar R2 `[DOC 70]` | High in HUD-heavy clients | Turns dozens of HUD draws into one blit; we already own the FBO half | Java patch | S-M |
| 5 | Phosphor-style lighting engine | Phosphor-Legacy (LGPL-3.0) / Phosphor Legacy Forge (GPL-3.0-or-later) | High during block changes, explosions, world load | Removes duplicate light visits and per-update allocation; algorithmic, not micro | Java patch | L |
| 6 | Tile-entity render distance + special TE once per frame + batch tile-entity draw | PolyPatcher (CC BY-NC-SA) | Medium-high in Hub/SkyBlock | Block entities are per-frame GL state churn; distance test removes most of them | Java patch | S-M |
| 7 | Batch model rendering + item-model quad reduction | PolyPatcher (CC BY-NC-SA) | Medium | Collapses many model draws into one and cuts vertex count | Java patch | M |
| 8 | JVM GC tuning: G1 on Java 8, or Ornithe + Java 25 + ZGC | MC guides `[WEB]`, Aikar `[WEB]` | Medium: mostly 1% and 0.1% lows, not average | Measured pause drop 84.6 ms to 14.2 ms (G1) and to <0.8 ms (ZGC) `[WEB]`; same table's lows rise 18.2 to 142.1 | JVM flag | S |
| 9 | Chunk update limiting / lazy chunk loading / TE unload | PolyPatcher (CC BY-NC-SA) / Lunar R3 `[DOC 70]` | Medium: smooths frame time | Bounds rebuild work per frame; Lunar ships a 10-tick default budget | Java patch | S |
| 10 | Micro set: Compact LUT, EnumFacing alloc, ResourceLocation dedup, Async Logger | PolyPatcher (CC BY-NC-SA) / Async Logger (LGPL-3.0) | Low-medium each, additive | Cheap, low-risk transforms; Async Logger measured 43x on log-heavy paths `[WEB]` | Java patch | S |

**Wildcard, not ranked:** VulkanMod-LWJGL3-1.8.9 `[WEB]`. Potentially the largest win of all and the least proven; no license, no numbers, WIP.

**Not FPS but worth shipping:** FPS Reducer / Idle Tweaks (power and thermals), MenuFPSUnlocker (menu smoothness), Ksyxis (load time), Chunk-Pregenerator (removes worldgen stutter).

**Why the ordering:** 1-4 all attack work done every frame in the render loop; 5 attacks the second-largest CPU spike; 6-7 are cheap per-frame GL savings; 8 is real but mostly improves lows; 9-10 are small and additive. The only rows with a published number are 8 (GC) and 10 (Async Logger); everything else is ranked by mechanism, not by measurement.

---

## 6. Delta against research/76 and 70

| Item | In 76/70? | What this sweep adds |
|---|---|---|
| Carbon, SaltLib, Nothirium, Phosphor, EntityCulling, PolyPatcher, FoamFix, BetterFPS | Yes | No change to the technique; updated status and licenses where the web differs |
| Argentum (Celeritas) | No | New Ornithe 1.8.9 renderer, ARR, feature list, 1.3.1 changelog |
| Sulfide / Radium 0.8.7 | No | New Sodium 0.6-based 1.8.9 renderer, requires Radium |
| VulkanMod-LWJGL3-1.8.9 / Kalia | No | Whole-pipeline Vulkan/LWJGL3 modernization for 1.8.9 |
| PolyPatcher changelog detail (1.9.0-1.10.4) | Partial | Exact performance entries: special TE once, batch TE, item quad reduction, Compact LUT replaces BetterFPS, EnumFacing, ResourceLocation dedup, sin-table clear |
| Legacy OptiFabric | No | OptiFine on 1.8.9 Legacy Fabric is a real path |
| FPS Reducer 1.8.9 | Mentioned closed | Exact 1.8.9-1.10.3 artifact |
| Async Logger | No | Measured logging overhead, LGPL-3.0 |
| Slipstream | No | macOS present optimisation, MIT, triple-FPS claim |
| JVM guidance | Partial (70 M7) | Java 8 vs Java 25 split, G1 flag sets, measured GC table |
| Rust/JNI ecosystem | No | Oxidizium, Ferrite, CoreSwap, mcRust, DarkClient |
| Chunk-Pregenerator 1.8.9-4.4.9.1 | No | Current 1.8.9 artifact (Jan 2026) |

---

## 7. Legality

- **Permissive (MIT/CC0/zlib):** Legacy VanillaFix, Ksyxis, MenuFPSUnlocker, Slipstream, Oxidizium, Stackie, Alternate Current, SaltLib. Attribution only.
- **LGPL-3.0 / GPL-3.0:** Carbon, Phosphor-Legacy, LegacyOptimize, TotallyFine, legacy-krypton, Async Logger, FoamFix (GPL-3 + classpath exception), BetterFps (LGPL-2.1), Phosphor Legacy Forge (GPL-3.0-or-later), FPSMaster, Max FPS (modpack). Private, non-distributed use has no obligation; if distributed, LGPL needs relinkable separation and GPL needs source. Prefer reimplementation.
- **CC BY-NC-SA 4.0:** PolyPatcher, LegacyEnhance. Private use fine; distribution is restricted and share-alike. Read the feature list, do not paste code.
- **ARR / protective:** Argentum, Nothirium 1.8.9 port, EntityCulling (tr7zw Protective), FPS Reducer, FastCraft, Chunk-Pregenerator, OptiFine, Polydium (Polyform Shield), Polished GUI. Do not copy code.
- **No license file / no-data:** Sulfide, VulkanMod-LWJGL3-1.8.9, Radium (repo now 404), EntityCulling 1.8.9 port, Ferrite, CoreSwap, mcRust, DarkClient, Chunky. Default is all rights reserved until a license is read.
- **Practical rule:** this is a private build. Borrow techniques, keep a provenance note per file, never ship a copied GPL/ARR file inside `crates/` or `java/`.

---

## 8. Evidence index and limits

**Read this pass `[WEB]`:** Modrinth API v2 (project/version metadata and bodies for patcher, foamfix, phosphor-legacy, phosphorlegacyforge, entityculling, argentum, fps-reducer, slipstream, microoptimizations, maxfps1.8.9, fpsmaster, rapid_optimization, polydium, ksyxis, idletweaks, menufpsunlocker, asynclogger, polished-gui), raw READMEs for PolyPatcher, Argentum and Oxidizium, the MC Optimization Guide 1.8.9 mod list and Java notes, the MC Competitive JVM page, Aikar's G1 article, the Silence Hub comparison, the PodCrash benchmark thread, the Hypixel mod benchmark thread, and search results for Sulfide/Radium/Vulkan/Kalia/OptiFabric.

**Not read:** source code of any mod this pass (no clone); Modrinth pages that render only with JavaScript; GitHub API after it rate-limited (only 3 repo responses succeeded); the Sulfide project API (unresolved); the actual jars or binaries (never downloaded or executed).

**Limits.**

- No in-game benchmark was run. Every FPS statement outside the table in §3 is `[INFERRED]` from mechanism.
- The measured corpus is thin and mostly vendor-published. The PodCrash table is from 2017 with a 1-run-per-cell method; the Silence Hub table is a 2026 vendor blog with one rig and mixed Java versions.
- Version support on Modrinth is metadata, not a guarantee: Polydium lists 1.8.9 while its description targets modern versions, so it is treated as modern until a file is read.
- "Radium" is ambiguous between the 1.8.9 Sodium fork and the modern Lithium fork; the 1.8.9 one's repo is 404 today.
- Licenses are engineering guidance, not legal advice.

---

Bench notes: the actionable three are the chunk pipeline, the occlusion worker and the font/HUD cache; the only two numbers worth trusting are the GC pause table (as shape) and Async Logger's own benchmark. Everything else in 1.8.9 is unmeasured, which is an opening: we can be the client that publishes its own numbers. absolute olliE.
