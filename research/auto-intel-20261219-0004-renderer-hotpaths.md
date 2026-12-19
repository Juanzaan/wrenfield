# auto-intel 20261219-0004 - Minecraft 1.8.9 renderer hot paths (rotation 8)

Date: 2026-12-19. Read-only pass in `ojbs-lunarclient making`, Windows.
One new file, this one. Nothing under `crates/`, `java/`, `assets/` or existing `research/*.md` was modified.
Rotation topic: **8 - Minecraft 1.8.9 renderer hot paths and optimization opportunities** (least-covered
remaining area after the launcher and OSS-client auto-intel files).

Tags: **[WEB]** read from a live page this session; **[LOCAL]** read from an artifact, source tree or repo
file in this checkout; **[INFERRED]** reasoned from the source material, not measured here.

---

## 0. Verdict

- The 1.8.9 terrain path is the hot organ: **2 chunk-build workers + 5 "Chunk Batcher" threads**, a
  100-entry update queue and **4 per-layer buffers per 16^3 section** in vanilla **[LOCAL: decompiled 1.8.9]**.
- Three 1.8.9 render stacks are newer than our dossiers: **SodiumForge/Radium** (Sodium 0.8.15 on Forge),
  **Argentum** (Celeritas on Ornithe), and **metal189** (native Metal engine on macOS) **[WEB/LOCAL]**.
- We already have the HUD FBO, a text display-list cache and a width cache in the helper; dossier 84's
  "no font/measure cache" row is stale as of this tree read. We still have **no chunk/entity/block-entity
  culling transformer and no chunk renderer replacement** **[LOCAL: 84, 46, 73]**.

---

## 1. Exact sources

### Local artifacts

- Vanilla 1.8.9: `%APPDATA%\.minecraft\versions\1.8.9\1.8.9.jar` (8,461,484 bytes), decompiled under
  `%TEMP%\swarm\hotsites\decomp` (8,409 files). Classes cited below: `bho` (ChunkRenderDispatcher),
  `bht` (RenderChunk), `bfr` (RenderGlobal), `bfk` (EntityRenderer), `bff` (RegionRenderCache),
  `bgf` (BlockModelRenderer).
- OptiFine: `%USERPROFILE%\.lunarclient\offline\multiver\OptiFine_v1_8.jar` - **2,683 entries**, of which
  **9** are `net/optifine/render/*.class` (`ChunkVisibility`, `VboRegion`, `VboRange`, `RenderEnv`,
  `AabbFrame`, `Blender`, `CloudRenderer`, `GlAlphaState`, `GlBlendState`) **[LOCAL]**.
- Lunar: `%USERPROFILE%\.lunarclient\offline\multiver\lunar.jar` - **20,927 entries / 19,499 classes**;
  only **8** `com/moonsworth/lunar/**` classes match `render` by name (most rendering lives in the
  `legacy-...jar` and `%TEMP%\lunar-re`) **[LOCAL]**.
- Scratch clones made this pass under `%TEMP%\swarm\auto\` (source only, nothing executed):
  - `Radium` = SodiumForge, https://github.com/RtxOP/Radium, HEAD `d2df47f7faf317410154eceec9a7881b40f9b3c6`
    (2026-08-16), 362 Java files, 24 client mixins.
  - `PolyPatcher`, https://github.com/Polyfrost/PolyPatcher, HEAD `71e7fa1d7eca77b59a92a635e7660c1c414069bc`
    (2026-11-16), 288 client mixins of which **77** are `performance.*`.
  - `Argentum`, https://github.com/Polyfrost/Argentum, HEAD `a46d915523a5f6974138b9f040fbb5044d778901`
    (2026-11-25, `1.0.3-beta.16`), 423 Java files, 92 Argentum + 87 Cera client mixins.

### Web

- https://github.com/RtxOP/Radium - SodiumForge README: "Sodium 0.8.15 ported to Minecraft 1.8.9 / Forge",
  measured "~50 FPS -> ~105 FPS at render distance 7" **[WEB; the same text is in the local clone]**.
- https://github.com/Polyfrost/Argentum - created 2026-10-02, 640 commits, all-rights-reserved,
  Celeritas-based terrain meshing, entity/block-entity instancing, occlusion culling **[WEB]**.
- https://github.com/Polyfrost/PolyPatcher and https://modrinth.com/mod/patcher - 1.8.9/1.12.2 Forge
  patcher, 1.10.2, ~1.3M downloads **[WEB]**.
- https://github.com/bomberfish/metal189 - native Metal renderer for 1.8.9 Forge on Apple silicon **[WEB]**.
- https://github.com/TheUsefulLists/UsefulMods/blob/main/Performance/Performance189.md - 1.8.9
  performance-mod index (PolyPatcher, Phosphor Legacy Forge) **[WEB]**.

Prior internal dossiers read for status: `research/84`, `46`, `81`, `82`, `73`, `76`, `77`, `25`, `26`.

---

## 2. What is new since our last docs

| find | evidence | why it matters |
|---|---|---|
| **SodiumForge/Radium** is a working Sodium 0.8.15 port for Forge 1.8.9 | HEAD `d2df47f`; 362 Java files; README 50->105 FPS at RD 7 **[LOCAL/WEB]** | Dossier 76 listed Carbon/SaltLib/Nothirium and a different `VexorMC/sodium` Radium; this fork is complete, readable, and uses MCP `stable_22` names. |
| **Argentum** ports Celeritas to Ornithe 1.8.9 | created 2026-10-02, 640 commits; HEAD `a46d915`; 423 Java files **[WEB/LOCAL]** | Adds instanced entities, baked block entities, deferred nametags, particle/entity occlusion, and a Celeritas settings UI. ARR: read technique, reimplement. |
| **metal189** replaces the GL pipeline on macOS | README measured table **[WEB]** | Proves how much headroom exists outside the Java draw path: baseline 911-1107 fps at 1080p vs vanilla 71-88. Not portable to Windows, but it names the ceiling. |
| **PolyPatcher** is still the maintained Forge 1.8.9 patch set | HEAD `71e7fa1`; 288 client mixins, 77 performance **[LOCAL]** | A concrete, per-mixin list of what can be transformed without a renderer rewrite. |
| OptiFine 1.8 artifact is thin on render classes | 2,683 entries, 9 `net/optifine/render` classes **[LOCAL]** | OptiFine's chunk wins live in patched vanilla classes (xdelta), not in standalone classes; do not expect to port them from the jar alone. |

---

## 3. Vanilla 1.8.9 baseline, with numbers

Frame spine from `research/25` and `research/77`: `ave.av()` -> `bfk.a(FJ)` ->
`bfk.a(IFJ)` renderWorldPass -> `bfr.setupTerrain` -> `bfr.updateChunks` -> four
`bfr.renderBlockLayer` calls -> `bfr.renderEntities` -> particles/weather/hand -> GUI.

New numbers read directly from the decompiled source this pass:

- `bho` (ChunkRenderDispatcher): **2** chunk-build threads, **5** `ChunkBatcher` threads, update queue
  capacity **100**, buffer-builder pool **5**; one extra `bhp` for the main-thread path **[LOCAL: bho:20-41]**.
- `bht` (RenderChunk): one `bmt` BufferData per `adf` layer, i.e. **4** (solid, cutout, cutout-mipped,
  translucent); two `ReentrantLock`s per chunk; `FloatBuffer` of 16 floats for the model-view copy
  **[LOCAL: bht:17-38]**.
- `bff` (RegionRenderCache): **8,000**-entry `int[]` and `alz[]` caches for a 16^3 section neighbourhood
  **[LOCAL: bff:14-16]**.
- `bfr` (RenderGlobal): a **10**-deep `Framebuffer[]` ring, **8** `Vector4f` frustum planes, and static
  display lists for sky/clouds/stars built with `glNewList(..., 4864)` **[LOCAL: bfr:48-72, 177-266]**.
- `bfk` (EntityRenderer): two **1,024**-float weather arrays; a 24-entry post-shader JSON list
  **[LOCAL: bfk:60-98]**.
- `bgf` (BlockModelRenderer): per-call `float[Direction.values().length * 2]` and `BitSet(3)`, then
  per-quad loops over all directions - allocation in a chunk-mesh inner loop **[LOCAL: bgf:33-61]**.

These are the shapes the ports below replace.

---

## 4. What the ports do, with constants

### 4.1 SodiumForge / Radium (LGPL-3.0)

- **Region storage:** `RenderRegion` is **8 x 4 x 8 = 256 sections** (`REGION_WIDTH=8`, `HEIGHT=4`,
  `LENGTH=8`); one `ChunkRenderList`, one staging buffer, per-pass `SectionRenderDataStorage` per region
  **[LOCAL: RenderRegion.java:35-49]**.
- **Mesh storage:** compact vertex **stride 20 bytes** (20-bit packed position, 15-bit texture);
  each facing buffer starts at **128 KiB** (`new ChunkMeshBufferBuilder(..., 128 * 1024)`) and grows by
  doubling **[LOCAL: CompactChunkVertex.java:STRIDE; ChunkBuildBuffers.java:38]**.
- **Upload budget:** `max(10% of average frame duration, 2 ms)` plus a staging-buffer size limit
  (`FRAME_DURATION_UPLOAD_FRACTION = 0.1f`, `MIN_UPLOAD_DURATION_BUDGET = 2_000_000L`)
  **[LOCAL: RenderSectionManager.java:85-87, 903]**.
- **Builder threads:** `clamp(max(maxThreads / 3, maxThreads - 6), 1, 10)`, thread priority
  `NORM_PRIORITY - 2` **[LOCAL: ChunkBuilder.java]**.
- **CPU render-ahead:** fences per frame, option range **1..6**, default off/1
  (`cpuRenderAhead = false`, `cpuRenderAheadLimit = 1`) **[LOCAL: SodiumOptions.java:90-91,
  SodiumOptionsScreen.java:197]**.
- **Arena:** max buffer **4 GiB**, free-buffer reuse factor **1.4**, average-size calculation after
  **16** segments **[LOCAL: GlBufferArena.java]**.
- **Culling:** async culling on by default, fog occlusion on, entity culling on
  **[LOCAL: SodiumOptions.java:53-61]**; occlusion uses a ray-based section tree plus a 6-direction
  visibility bitmask (`VisibilityEncoding`), on its own "Sodium Async Cull Thread"
  **[LOCAL: OcclusionCuller.java, RenderSectionManager.java]**.
- **Translucent sorting:** topology-graph sort with a half-space epsilon of **0.001** and
  preallocated full-size working quads **[LOCAL: TopoGraphSorting.java]**.

### 4.2 Argentum / Celeritas (ARR; technique only)

- Terrain meshing replaced by Celeritas; **92** Argentum + **87** Cera client mixin entries
  **[LOCAL: mixins.argentum.json, mixins.cera.json]**.
- **Entity instancing:** entity vertex is **12 floats = 48 B** (position 3, UV 2, normal 3, colour 4);
  the instance record is **19 ints = 76 B** (4x vec3 model rows = 36 B, effect time 4 B, light 3 B,
  colour 4 B, overlay 4 B) **[LOCAL: InstancedVertexFormats.java]**.
- Batches are keyed by `(texture, kind, id, pass)` with texture-array pools and expiry
  **[LOCAL: InstanceBatcher.java]**.
- Other features named in the README: baked block entities, deferred nametags, flat light pipeline,
  particle and entity occlusion culling, item baking in GUIs, faster font rendering.

### 4.3 PolyPatcher (CC BY-NC-SA 4.0)

The performance mixin list is a checklist of cheap, isolated wins: `EntityRendererMixin_EntityCulling`,
`RenderGlobalMixin_LimitVisGraphScan`, `VisGraphMixin_LimitScan`, `ModelRendererMixin_BatchDrawing`,
`TileEntityRendererDispatcherMixin_BatchDraw`, `RenderChunkMixin_OptimizeSpecialTileEntities`,
`FontRendererMixin_Optimization`, `MathHelperMixin_CompactLUT`, `EffectRendererMixin_ParticleCulling`,
`ChunkMixin_Optimization`, `BlockPosMixin_ReduceAllocations`, `EnumFacingMixin_ReduceAllocations`
**[LOCAL: mixins.patcher.json]**.

### 4.4 metal189 (measured, macOS only)

Apple M4 Pro, render distance 16, forest scene, 2026-10-03 **[WEB: README]**:

| renderer | 1920x1080 |
|---|---:|
| vanilla OpenGL | 71-88 fps |
| metal189 baseline (vanilla-exact) | 911-1107 fps |
| metal189 advanced defaults | 245-247 fps |
| advanced + RT shadows/reflections/AO/GI | 124-137 fps |
| 300 mobs, baseline static / rotating | 228 / 506 fps |
| 300 mobs, vanilla OpenGL | 83 / 136 fps |

The lesson is architectural: the Java-side scene graph and draw submission, not the GPU, is the 1.8.9
bottleneck.

---

## 5. Our current status

- `84` performance row: "Partial - HUD FBO only; no chunk/entity/tile culling transformers" and the HUD
  row claims "no font/measure cache" **[LOCAL: 84 section 1]**.
- `46` performance section (line 222): every row `none` except OptiFine agent compatibility `partial`;
  HUD caching, entity distance, Turbo block entities, per-mesh VBO, VAO pool, lazy chunk loading, render
  regions, chunk-update merge, particles and dynamic FPS are all open **[LOCAL: 46]**.
- `73` verdict: the HUD has a full-screen FBO but "no general geometry batcher: no multi-draw, no
  persistent-mapped HUD upload, no GL display lists outside the font cache" **[LOCAL: 73:115]**.
- `81`: 121 registry rows, only 23 implemented HUD rows; 16 of 102 Lunar modules have a HUD draw path.
- `84` native bench: transform 3.70x, mesh 1.25x, hash 1.20x, collision 1.05x, frustum 1.00x,
  light 0.72x, deflate 0.82x versus Java **[LOCAL: tools/native-bench/RESULTS.md]**.

**Correction to 84, from this tree read:** `java/ojbs-helper/src/OjbsHelper.java` already contains

- HUD FBO with `HUD_CACHE_THROTTLE_MILLIS = 50` and a 1,000 ms redraw backstop (lines 229, 461, 9916-9920);
- a per-string display-list cache: **512 entries / 4 MiB**, 200-tick TTL, trim every 50 ticks, 80 B per
  glyph-pass estimate (lines 421-444, 3847-3866);
- a `getStringWidth` cache (lines 410-412, 3893-3912);
- a bounded Rust-side `HudCache`: **64 entries / 2 MiB** (`crates/ojbs-hud/src/hud_cache.rs`).

So the remaining HUD gap is **geometry batching / multi-draw**, not text caching. The parity doc should be
re-read against the tree before the next planning pass.

---

## 6. What to steal next - ranked top 5

Effort: **S** < 1 day, **M** 1-3 days, **L** 1-2 weeks **[INFERRED]**.

| rank | move | steal from | effort | why / first step |
|---:|---|---|---|---|
| 1 | **Entity + block-entity occlusion culling with an interval** | PolyPatcher `EntityRendererMixin_EntityCulling`; EntityCulling `OcclusionCullingInstance`; Lunar entity/tile distance 48 | **M** | Transform-only, no chunk renderer. Cache an AABB line-of-sight test per entity for N ms; skip under OptiFine shaders (PolyPatcher's "smart" rule). |
| 2 | **Chunk rebuild/upload budgeting + builder threads + dirty-chunk dedupe** | Radium upload budget and thread formula; Lunar lazy chunk loading / chunk-update merge | **M** | Vanilla has 2 workers and no per-frame budget. Cap uploads at `max(10% frame, 2 ms)`, raise workers to `clamp(max/3, max-6, 1..10)`, dedupe `chunksToUpdate`. |
| 3 | **Region storage + compact vertices + buffer arena** | Radium `RenderRegion` (8x4x8), 20 B vertex, 128 KiB facing buffers, 1.4 reuse factor | **L** | The real memory/draw-call win, but it replaces the chunk renderer. Prototype one region with per-pass storage before touching the whole world. |
| 4 | **Async ray occlusion / visibility graph + fog occlusion** | Radium `RayOcclusionSectionTree`, `OcclusionCuller`, async cull thread | **L** | Depends on 3 for section storage. Start with the CPU-side graph on vanilla `RenderChunk`s to measure before committing. |
| 5 | **HUD solid-geometry batch + multi-draw** | PolyPatcher `ModelRendererMixin_BatchDrawing`; Radium range-based draws | **M** | Our HUD is the layer we own: cache text is done, but every rect still goes through immediate mode. Merge quads by texture/state and draw with `glMultiDrawArrays` where available. |

Not recommended as a JNI kernel: the lighting rewrite. Our own bench has Rust light at **0.72x** Java
**[LOCAL]**. Do it as a Java transformer (Phosphor-style) or move it off-thread.

---

## 7. Failure modes and licensing

- **Mixin remapping:** Radium's own comments record a failed injection because MCP class names inside
  `@At` selectors are not remapped to notch names by Mixin 0.7.11. Our transformer should anchor on
  method names or mapped refs, not class names inside selectors **[LOCAL: Radium MinecraftMixin.java]**.
- **OptiFine shaders vs entity culling:** PolyPatcher disables culling when shaders are active; plan the
  same gate **[WEB/LOCAL]**.
- **Region height:** 4 sections per region means 4 vertical regions for a 256-high 1.8.9 world; do not
  hard-code one region per column **[INFERRED from 8x4x8]**.
- **Licensing:** Radium LGPL-3.0, PolyPatcher CC BY-NC-SA 4.0, Argentum ARR, metal189 per its own
  licence. Read for technique; do not paste ARR code.
- **No measured number for us:** every expected gain in section 6 is [INFERRED] until the probe is run.

---

## 8. One-line reference

Vanilla 1.8.9 = 2 builders + 5 batchers + 4 layer buffers; SodiumForge = 8x4x8 regions, 20 B vertices,
10% frame upload budget, <=10 builders; Argentum = 48 B entity vertex + 76 B instance; our gap = culling
and batching, not text caching.

---

## 9. Ten-line summary

1. Vanilla 1.8.9 terrain is built by 2 worker threads + 5 batchers with 4 per-layer buffers per section.
2. SodiumForge/Radium now runs Sodium 0.8.15 on Forge 1.8.9: 8x4x8 regions, 20-byte vertices, 128 KiB facing buffers.
3. Its upload budget is max(10% frame, 2 ms); builder threads clamp(max/3, max-6, 1..10) at priority NORM-2.
4. Argentum ports Celeritas to Ornithe 1.8.9 with 92 + 87 client mixins: entity instancing, baked block entities, occlusion culling.
5. Argentum's entity vertex is 48 B and its instance record 76 B, batched by texture array.
6. metal189 replaces GL on macOS: baseline 911-1107 fps at 1080p vs vanilla 71-88; 300 mobs 228/506 vs 83/136.
7. PolyPatcher still ships 288 client mixins, 77 of them performance, including entity culling and VisGraph scan limits.
8. Our helper already has the HUD FBO (50 ms), 512-entry/4 MiB text display lists and a width cache; dossier 84's HUD row is stale.
9. We still have no chunk/entity/block-entity culling, no chunk renderer replacement, and no HUD geometry batcher.
10. Best next moves: entity culling (M), chunk budget/threads (M), region storage (L), async occlusion (L), HUD batch (M).
