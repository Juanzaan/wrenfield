# auto-intel 20261220-1934 - 1.8.9 renderer hot paths: GL state churn and per-frame allocation

Date: 2026-12-20. Read-only intel pass in `ojbs-lunarclient making`, Windows.
One new file, this one. Nothing under `crates/`, `java/`, `assets/` or existing `research/*.md` was modified.
No downloaded binary was executed. Source was read only. Scratch lives under `%TEMP%\swarm\auto\hotpaths2`.

Rotation topic: **8 - Minecraft 1.8.9 renderer hot paths** (the least recently covered topic: the previous
renderer auto-intel file is `auto-intel-20261219-0004-renderer-hotpaths.md`). This pass deliberately takes a
different slice: exact GL-state and allocation counts on the frame path, plus the 1.8.9 culling stack that the
prior file did not inspect (RenderLib, EntityCulling, simpleculling).

Tags: **[WEB]** read from a live page this session; **[LOCAL]** read from an artifact, source tree or repo file
on this machine; **[INFERRED]** reasoned from the source material, not measured at runtime.

---

## 0. Verdict

- The tractable 1.8.9 wins are CPU-side allocation and GL state, not GPU fill: the vanilla frame path
  allocates **one `BlockPos` per render chunk** on every camera-moving frame and **64-96 KB of region cache per
  rebuilt section**, and submits **3 `GlStateManager` calls per visible chunk layer** around each draw
  **[LOCAL: decompiled 1.8.9; arithmetic INFERRED]**.
- At render distance 8 the `ViewFrustum` holds **4,624** render chunks; at 16 it holds **17,424**
  (`(2d+1)^2 * 16`) **[LOCAL: `bga.a(int)`; INFERRED multiplication]**. That is the per-call allocation count
  of `updateChunkPositions`, because the `BlockPos` is created inside the innermost loop before the equality
  check **[LOCAL: `bga.java:45-65`]**.
- A bare biped model costs **100 `GlStateManager` calls** in `ModelBiped.render` alone: **9** in the method plus
  **7 parts x 13** in `ModelRenderer.render` **[LOCAL: javap counts]**. `RendererLivingEntity.doRender` adds
  **13**, and its `e()` adds **6**; each render-layer method adds **8** state calls plus **30/29 raw `GL11`**
  calls **[LOCAL: javap counts]**.
- Our in-game Java HUD still has **31 immediate-mode `glBegin`/`glEnd` blocks** (18 `OjbsWorld`, 11
  `OjbsHelper`, 2 `Hooks`) and exactly **one** `glNewList`/`glCallList` pair **[LOCAL: regex counts over the
  three files]**. The text caches exist; the geometry batcher does not.
- The current 1.8.9 ecosystem answer is a **GPU occlusion pass** (EntityCulling: 65,536 boxes, 28-byte records,
  one 14-index instanced cube draw, one frame delay) plus **renderer/AABB caches** (RenderLib) plus a
  **single async culling thread** **[LOCAL: cloned sources]**. That is the missing transformer in 46/84.

---

## 1. Exact sources

### Local artifacts

- Vanilla 1.8.9 jar: `%APPDATA%\.minecraft\versions\1.8.9\1.8.9.jar`, **8,461,484 bytes**, **5,597** zip
  entries, **2,507** `.class` entries **[LOCAL: .NET ZipFile read]**.
- Decompiled/javap scratch from the prior hot-sites pass: `%TEMP%\swarm\hotsites\decomp\*.java` and
  `%TEMP%\swarm\hotsites\javap\*.txt` (UTF-16LE javap dumps) **[LOCAL]**. Classes used here: `bfr`
  (RenderGlobal), `bfk` (EntityRenderer), `bjl` (RendererLivingEntity), `bct` (ModelRenderer), `bbj`
  (ModelBiped), `bfn` (ItemRenderer), `bht` (RenderChunk), `bho` (ChunkRenderDispatcher), `bff`
  (RegionRenderCache), `bga` (ViewFrustum), `bft` (RenderList), `bmt` (BufferData).
- Mappings: `research/mcp/1.8.9/joined.srg` + `research/mcp/mcp_stable-22-1.8.9/methods.csv` **[LOCAL]**.
- This checkout: `java/ojbs-helper/src/OjbsWorld.java`, `OjbsHelper.java`, `Hooks.java`,
  `crates/ojbs-hud/src/hud_cache.rs`, `canvas.rs` **[LOCAL]**.
- Prior dossiers: `research/25`, `26`, `46`, `70`, `73`, `77`, `81`, `82`, `84`, `85`, `86`,
  `auto-intel-20261219-0004-renderer-hotpaths.md` **[LOCAL]**.

### Scratch clones (source only, nothing built or run)

| repo | HEAD | date | files | licence |
|---|---|---|---|---|
| `my-life-is-bad/RenderLib-1.8.9-port` | `0555f8543b2036cbea3b0708e223d7e507dc93fe` | 2026-11-29 | 112 | **ARR** (`LICENSE.txt`) |
| `my-life-is-bad/EntityCulling-1.8.9-port` | `de24f58f0b3e0c0dbd3f9629c05c6707d42aeda7` | 2026-11-29 | 52 | **ARR** (`LICENSE.txt`) |
| `larryngton2/simpleculling` | `5e688dd5544fc390544de225d33b41647f2c1d61` | 2026-10-14 | 18 | no licence file |

Paths: `%TEMP%\swarm\auto\hotpaths2\{RenderLib,EntityCulling,simpleculling}` **[LOCAL]**.

### Web

- https://github.com/my-life-is-bad/RenderLib-1.8.9-port and
  https://deepwiki.com/my-life-is-bad/RenderLib-1.8.9-port - RenderLib is the shared dependency of the
  Nothirium and EntityCulling ports **[WEB]**.
- https://github.com/my-life-is-bad/EntityCulling-1.8.9-port and
  https://modrinth.com/mod/entityculling-1.8.9-port - 1.8.9 port, **2.8K** downloads, requires RenderLib
  v1.4.5; OpenGL occlusion culling when the hardware supports it, ray tracing otherwise **[WEB]**.
- https://github.com/tr7zw/entityculling and https://bravith.com/mods/entity-culling - upstream algorithm
  description: async path tracing, 128-block default trace distance, 64 blocks for block entities, 50-block
  oversized entities always drawn, glowing entities never culled, beacons and similar whitelisted **[WEB]**.
- https://github.com/RtxOP/Radium - SodiumForge, Sodium 0.8.15 on Forge 1.8.9, README "~50 FPS -> ~105 FPS
  at render distance 7" **[WEB]**.
- https://github.com/QuicksilverMC/Argentum and https://github.com/Polyfrost/Argentum and
  https://modrinth.com/mod/argentum - Celeritas-based 1.8.9 rendering mod; Modrinth **57.9K downloads**;
  "users have reported 2-5x" framerates; ARR **[WEB]**.
- https://modrinth.com/mod/graphite - "Graphite - A Vulkan-based rendering engine for Minecraft 1.8.9",
  Ornithe, **1.1K downloads**, Polyform Shield 1.0.0, published/updated four months ago **[WEB]**. The
  linked repo `https://github.com/SonaGG/Graphite` returned "repository not found" on a shallow clone
  attempt this pass **[LOCAL negative finding]**.
- https://www.curseforge.com/minecraft/mc-mods/rose-glasses - Rose Glasses, MIT, 1.8.9 Forge, last file
  2026-11-19; stores visual chunk data beyond render distance, `/roseglass distance` default **32**, disk
  cache ON by default, not an LOD mod **[WEB]**.
- https://modrinth.com/mod/nothirium-1.8.9-port - Nothirium 1.8.9 port, **25.4K** downloads, requires
  RenderLib **[WEB]**.
- https://github.com/alextyhwang/ATW-Client/blob/main/docs/RENDER_OPTIMIZATION_PLAN.md - measured evidence:
  name/hover SNBT cache **473.064 -> 532.491** average FPS over eight runs; a **256-entry** cache retained
  only **105-108** entries with **1,296,464 hits / 7 misses**; terrain VAO cache **~547 FPS ON vs 566 OFF**
  in one session; OptiFine RenderRegions multi-draw observed but no qualified benefit **[WEB]**.

---

## 2. Vanilla frame-path numbers, from bytecode

Static call-site counts per method, from `javap -c`. These are call sites, not dynamic counts.

| obf method | mapped name / role | `GlStateManager` | raw `GL11` | `new` sites |
|---|---|---:|---:|---:|
| `bfk.a(IFJ)` | `renderWorldPass` | **47** | - | 1 |
| `bfk.a(FJ)` | `updateCameraAndRender` | **11** | - | 5 |
| `bfk.b(FJ)` | `renderWorld` | **6** | - | - |
| `bfr.a(FI)` | `renderSky` | **46** | **9** | - |
| `bfr.a(Lpk;DLbia;IZ)` | `setupTerrain` | - | - | **7** |
| `bfr.a(Ladf;DILpk;)` | `renderBlockLayer` | - | - | **1** per layer |
| `bfr.a(Ladf;)` | `renderBlockLayer` single-list | 1 | **7** | - |
| `bfr.a(Lpk;Lbia;F)` | `renderEntities` | **11** | - | 1 |
| `bjl.a(Lpk;DDDFF)` | `RendererLivingEntity.doRender` | **13** | - | 1 |
| `bjl.a(Lpr;FZ)` | render layers (boolean form) | **8** | **30** | - |
| `bjl.f()` | render layers (tail) | **8** | **29** | - |
| `bjl.e()` | layer/tick helper | **6** | - | - |
| `bct.a(F)` | `ModelRenderer.render` | **13** | - | - |
| `bbj.a(Lpk;FFFFFF)` | `ModelBiped.render` | **9** | - | - |
| `bht.b(FFFLbhn;)` | `RenderChunk.rebuildChunk` | - | - | **4** |
| `bho.a(bfd;Ibht;)` | chunk upload / display list | 2 | 2 | - |

Summed `GlStateManager` call sites in the parsed method bodies: `bfk` **184**, `bfr` **136**, `bfn`
**109** across 18 first-person item methods, `bjl` **75**, `ave` **47**, `bct` **25**, `biu` **12**, `bec`
**9**, `bbj` **9**, `bht` **8** **[LOCAL: javap]**. Raw `GL11` sites: `bjl` **60**, `bfr` **25**, `ave`
**18**, `bfk` **10** **[LOCAL: javap]**.

---

## 3. Per-frame allocation math

### 3.1 `ViewFrustum.updateChunkPositions` allocates one `BlockPos` per render chunk

`bga.a(double,double)` loops `d x c x e` where `d = e = (2 * renderDistanceChunks + 1)` and `c = 16`, and
executes `new cj(x, y, z)` **before** comparing it with the chunk's current position
**[LOCAL: `bga.java:45-65`]**. Counts:

| render distance | render chunks | `BlockPos` allocations per call |
|---:|---:|---:|
| 8 | **4,624** | **4,624** |
| 12 | **10,000** | **10,000** |
| 16 | **17,424** | **17,424** |

`setupTerrain` calls it whenever position/rotation changed or the camera moved more than 4 blocks
(`dx*dx+dy*dy+dz*dz > 16.0`) **[LOCAL: `bfr` setupTerrain]**, which while moving is every frame
**[INFERRED]**. Fix: compare the three ints from `RenderChunk.j()` directly, or keep one mutable `BlockPos`;
zero visual risk.

### 3.2 `setupTerrain` BFS: per-node set copy

The BFS creates one `RenderGlobal$ContainerLocalRenderInformation` per visited node, and each child does
`child.c.addAll(parent.c); child.c.add(face)` **[LOCAL: `bfr` setupTerrain]**. `c` is a `Set<EnumFacing>`.
At render distance 8 the worst case is 4,624 nodes; each node copies its ancestor path. `EnumFacing` has 6
values **[LOCAL]**, so the whole set fits in a 6-bit mask. Replace with `byte visited`, allocated once per
node from a pool; also reuse the `LinkedList` queue and the `ArrayList` visible list instead of
`Lists.newLinkedList()` / `Lists.newArrayList()` / `Sets.newLinkedHashSet()` per call
**[LOCAL: 7 `new` sites in `setupTerrain`]**.

### 3.3 Chunk rebuild: 64-96 KB of region cache per section

`RegionRenderCache` allocates `int[8000]` and `alz[8000]` per rebuilt 16^3 section
**[LOCAL: `bff.java:10-17`]**:

- ints: 8,000 x 4 = **32,000 B**
- object refs: 8,000 x 4 = **32,000 B** (compressed oops) or 8,000 x 8 = **64,000 B** (no compressed oops)
- total: **64,000 B** to **96,000 B** per rebuild

The rebuild queue holds up to **100** entries plus builders/uploaders **[LOCAL: `bho.java:22`]**, so the
arrays in flight are **6.4 MB to 9.6 MB** at 100 queued **[INFERRED multiplication]**. Pool these arrays per
builder thread.

The index formula is `x * 400 + z * 20 + y` over an **18 x 18 x 18 = 5,832** block neighbourhood
(min -1, max +16 around the section) **[LOCAL: `bff.e(cj)`, `bht.b(...)`]**. An `18^3` index
(`(x*18 + z)*18 + y`) needs **5,832** slots instead of 8,000, saving **2,168 slots** = **27.1%** of both
arrays (**17,344 B** per rebuild compressed, **26,016 B** uncompressed) **[INFERRED arithmetic]**. Verify the
coordinate range before changing the stride; the current 20 stride leaves indices 7,158-7,999 unreachable
under the 18^3 range **[INFERRED from the formula]**.

`RenderChunk.rebuildChunk` has **4 `new` sites** of its own (`bff`, `bhw` (light/heights?), `HashSet`,
`boolean[4]`) and then allocates two more `HashSet`s plus copies for the tile-entity diff
**[LOCAL: `bht.java:78-160`]**. Reuse all of them per worker.

### 3.4 Chunk draw submission: 3 state calls per chunk layer

In display-list mode, `RenderList.renderChunkLayer` does, per render chunk in the list:
`GlStateManager.pushMatrix()`, a translate, `GL11.glCallList(...)`, `GlStateManager.popMatrix()`, then one
`GlStateManager` call after the loop **[LOCAL: `bft.java:7-20`]**. That is **3 state calls + 1 draw** per
visible chunk layer, **12 state calls + 4 draws per visible chunk per frame** across the four layers
(solid, cutout, cutout-mipped, translucent) **[INFERRED]**. Upper bound if every layer were non-empty:

| render distance | chunks | max layer draws |
|---:|---:|---:|
| 8 | 4,624 | **18,496** |
| 16 | 17,424 | **69,696** |

Only visible, non-empty layers draw, so the real number is lower **[INFERRED]**. The fix is one matrix per
chunk plus `glMultiDrawArrays`/indirect per layer, not a push/translate/pop around every single draw.

Translucent sorting is capped at **15** chunks per frame when the camera moved more than one block
**[LOCAL: `bfr.renderBlockLayer`, `count++ < 15`]**. That cap is a hot-path constant worth preserving when
the draw path is batched.

---

## 4. Entity and model state churn

- `ModelRenderer.render(float)` is **13 `GlStateManager` calls** per part. It compiles one display list on
  first use (`GL11.glNewList(..., 4864)` / `glEndList`) and then replays it with `glCallList`
  **[LOCAL: `bct.java:87-207`, javap]**.
- `ModelBiped.render` calls **7 parts** (head, body, two arms, two legs, hat/overlay) and is **9 state calls**
  itself: **9 + 7 x 13 = 100** state calls per biped render **[LOCAL: `bbj.java:22-48,85-186`; INFERRED sum]**.
- `RendererLivingEntity.doRender` is **13** state calls; `e()` is **6**; the two layer methods are
  **8 state + 30 raw GL** and **8 state + 29 raw GL** **[LOCAL: javap]**. A player with armor and a held item
  invokes several layers, so the raw-GL count per player is in the dozens before the model itself
  **[INFERRED: layer count depends on equipment]**.
- `ItemRenderer` first-person cluster: **109 state calls across 18 methods**, heaviest single methods **16**
  and **14** **[LOCAL: javap]**. `renderWorldPass` alone has **47** state calls **[LOCAL: javap]**.

These are exactly the calls a batching transformer can collapse: model parts share one matrix stack and one
texture in most cases, and layers re-set state that the previous layer just set.

---

## 5. Our implementation status

- `OjbsHelper.java`: HUD FBO throttle **50 ms** (line 241), text display-list cache **512 entries / 4 MiB**,
  200-tick TTL, 50-tick trim (lines 605-608), width cache (line 594) **[LOCAL]**.
- `crates/ojbs-hud/src/hud_cache.rs`: bounded raster cache **64 entries / 2 MiB**
  (`DEFAULT_MAX_ENTRIES`, `DEFAULT_MAX_BYTES`) keyed by content and style revisions **[LOCAL]**.
- Immediate-mode geometry remains: **31 `glBegin` blocks** total - `OjbsWorld` 18, `OjbsHelper` 11, `Hooks` 2 -
  plus **1** `glNewList`/`glCallList` pair and **33** `glGet*` occurrences **[LOCAL: regex counts]**. Each
  filled rect is its own begin/end pair, so HUD panels still pay per-quad state setup.
- No chunk, entity or tile-entity culling transformer exists in this tree **[LOCAL: 46 performance table; 84;
  86]**.

---

## 6. What the 1.8.9 ecosystem does

### 6.1 RenderLib (ARR - technique only)

- Cached AABB per entity/tile entity: copy the real AABB, **grow 0.5**, then offset by the partial-tick
  remainder `-(pos - lastTickPos) * (1 - partialTicks)`; optional per-entity growth list
  **[LOCAL: `MixinEntity.java`]**.
- The cache is refreshed once at the **head of `EntityRenderer.renderWorld(FJ)`** for every loaded entity
  that has a renderer and is in a loaded chunk, and for every tile entity in a loaded chunk
  **[LOCAL: `MixinEntityRenderer.java`]**.
- Renderer lookup is cached on the entity and read through a `@Redirect` on
  `RenderManager.getEntityRenderObject` in `shouldRender`, `doRenderEntity` and the LagGoggles path
  **[LOCAL: `MixinRenderManager.java`]**.
- This is the smallest useful transformer: no new threads, no visual change, removes two map lookups plus
  AABB work per entity per frame.

### 6.2 EntityCulling (ARR - technique only)

- One daemon **"Culling Thread"**, looping every **10 ms** of budget (`sleepTime = 10 - elapsed`)
  **[LOCAL: `CullingThread.java:107-190`]**.
- Two modes:
  - **OpenGL occlusion** (`openglBasedCulling`, default true, needs GL 4.4 per the config text): one
    instanced draw of a 14-index cube for up to **65,536** boxes (`MAX_OBJ_COUNT = 1 << 16`), a **28-byte**
    record (offset 3f, size 3f, object id i), an SSBO for results, and a one-frame delayed read
    **[LOCAL: `CullingInstance.java:30-193`]**.
  - **Ray tracing fallback**: cache size default **12**, documented as
    `RAM bytes = 1063 * (2x+1)^3` -> **16,609,375 B** at 12, **5,222,519 B** at 8, **38,201,031 B** at 16
    **[LOCAL: config comment; INFERRED arithmetic]**. Trace threshold **1.0**, distance limit
    `(renderDistance * 16 + 16) * 1.0` **[LOCAL: config defaults]**.
- Guard list: players, bosses (dragon/wither), named entities, the view entity, end crystals, oversized
  entities (**16** blocks default for entities and tile entities), blacklist entries, entities without a
  renderer, unloaded chunks, and OptiFine shadow culling with a separate shadow instance
  **[LOCAL: `CullingThread.java:210-389`]**.

### 6.3 simpleculling (no licence file - read only)

- Casts **8 rays** from the camera to the corners of the (moved and grown) hitbox, offset by **+/-0.1**;
  starts with `camDist = 4` and shortens it to the nearest block hit; skips a ray if the camera is inside
  the contracted box (`contract 0.005`) **[LOCAL: `MainCullingHandler.java`, `EntityCullingHandler.java`]**.
- Schedules one task per entity with delay `min(200, distance * 2)` ms on a pool sized
  `availableProcessors` **[LOCAL: `EntityCullingHandler.java:30-44`]**.
- **Race to avoid copying:** the worker calls `mc.theWorld.rayTraceBlocks(...)` and reads
  `mc.theWorld.getBlockState(...)` off the render thread **[LOCAL: same files]**. Correct design: snapshot
  the camera, world reference/version and target AABBs on the main thread, never touch the live world from
  the worker, and cap the pool at `min(4, cores - 1)`.

### 6.4 Others

- **Radium/SodiumForge**: full terrain replacement; 50 -> 105 FPS at RD 7 in its README **[WEB]**.
- **Argentum**: Celeritas meshing, instanced entities and block entities, baked items, faster font, entity
  and particle occlusion; 57.9K downloads, "2-5x" user reports, ARR **[WEB]**.
- **Graphite**: Vulkan 1.3 renderer for 1.8.9 Ornithe, 1.1K downloads, Polyform Shield; the public source
  link is currently dead **[WEB/LOCAL negative]**.
- **Rose Glasses**: MIT, far-chunk visual cache, default 32 chunks beyond render distance, disk cache on,
  explicitly not LOD **[WEB]**. Interesting for later, not a hot-path fix.
- **ATW-Client measured evidence**: name cache 473.064 -> 532.491 FPS; 1,296,464 hits / 7 misses in a
  256-entry cache; VAO cache 547 ON vs 566 OFF - the last one is evidence **against** chasing a terrain VAO
  cache **[WEB]**.

---

## 7. Comparison with the parity matrices and the gap register

| doc | row | what it says | this pass |
|---|---|---|---|
| 46 | performance | every row `none` except OptiFine agent compatibility `partial`; HUD caching, entity distance, Turbo block entities, per-mesh VBO, VAO pool, lazy chunks, render regions, chunk-update merge, particles, dynamic FPS all open **[LOCAL: 46]** | unchanged; the allocation and state-churn fixes add three more concrete rows |
| 81 | module matrix | 121 registry rows, **23** implemented HUD rows, **16 of 102** Lunar modules have a HUD draw path **[LOCAL: 81]** | not a module change; HUD geometry batching is a performance layer under the same rows |
| 82 | HUD editor parity | "Quad batching" is still open in section 6.2; D11 occlusion cache keyed only on time; D31 FBO failure is permanent **[LOCAL: 82]** | our 31 `glBegin` blocks and one display-list pair are the same finding, now counted exactly |
| 84 | superiority register | performance row "Partial - HUD FBO only; no chunk/entity/tile culling transformers"; HUD caching row claims "no font/measure cache" **[LOCAL: 84]** | culling gap is real; the "no font/measure cache" HUD row is **stale** - the helper has 512-entry/4 MiB text display lists and a width cache, and the Rust HUD has a 64-entry/2 MiB raster cache |
| 85 | launcher parity | launcher-side matrix **[LOCAL: 85]** | not touched; no launcher change in this pass |
| 86 | public feature parity | "Boosted frames, often 2x" -> PARTIAL, HUD FBO and render work but no chunk/entity/tile culling transformers **[LOCAL: 86]** | unchanged; confirms the culling gap is the public-performance gap |

---

## 8. What to steal / implement next - ranked top 5

Effort: **S** < 1 day, **M** 1-3 days, **L** 1-2 weeks **[INFERRED]**.

| rank | move | steal from | effort | why / first step |
|---:|---|---|---|---|
| 1 | **Stop allocating `BlockPos` in `ViewFrustum.updateChunkPositions`** | vanilla `bga` itself | **S** | 4,624 allocations per camera-moving frame at RD8, 17,424 at RD16. Compare `RenderChunk.j()` ints directly. Zero visual risk. |
| 2 | **Replace the BFS `Set<EnumFacing>` with a 6-bit mask and pool the BFS objects** | vanilla `bfr.setupTerrain` | **S/M** | Removes one `HashSet` per visited chunk plus `addAll` of the ancestor path; also reuse the queue and visible list (`7 new` sites). |
| 3 | **Entity + tile-entity occlusion culling with main-thread snapshots** | RenderLib AABB/renderer caches; EntityCulling GL query path (65,536 boxes, 28 B, 14-index cube) or simpleculling 8-ray fan | **M** | The one missing transformer named by 46/84/86. Start with RenderLib-style caches + a single bounded culling thread; keep player/boss/named/glowing/oversized entities, gate OptiFine shadow pass, never read the live world off-thread. |
| 4 | **Pool `RegionRenderCache` arrays and shrink the index to 18^3** | vanilla `bff` | **M** | 64-96 KB per rebuilt section, 6.4-9.6 MB in flight at queue 100; 27.1% of both arrays is outside the 18^3 neighbourhood. Pool per worker, assert bounds, keep the same block/light semantics. |
| 5 | **Batch chunk-layer submission into multi-draw** | vanilla `bft` + Radium range draws | **L** | Currently 3 state calls + 1 draw per visible chunk layer; at RD8 the upper bound is 18,496 draws. Own one matrix upload per chunk, group by layer/texture, use `glMultiDrawArrays`/indirect with the existing translucent sort cap of 15. |

Also worth doing after these: HUD quad batching (82 section 6.2, our 31 `glBegin` blocks) and font/geometry
multi-draw; ATW's measured result says do **not** spend time on a terrain VAO cache first.

---

## 9. Failure modes, licensing, negative findings

- **Thread safety:** 1.8.9 world and render lists are not thread-safe. Snapshot on the main thread; workers read immutable copies only. simpleculling's live-world reads are the anti-pattern.
- **GL state restore:** occlusion passes change depth, cull, colour mask and shader state. Save/restore exactly, including on exception. EntityCulling's `setupRenderState`/`clearRenderState` pair is the reference.
- **OptiFine:** shader shadow passes need a second culling instance or a gate; upstream disables entity culling when shaders are active.
- **Frustum BFS:** `updateChunkPositions` uses modulo wrap-around. An int-compare patch must preserve the wrap (`% d`, negative adjustment), not just compare raw coordinates.
- **Region index:** verify the actual min/max of `RegionRenderCache` access before changing 20 -> 18; add an assert in debug.
- **Multi-draw:** translucent ordering, per-chunk matrix and display-list fallback must stay; keep the original path behind a flag.
- **Licensing:** RenderLib and EntityCulling are **ARR**, Argentum is **ARR**, Radium is **LGPL-3.0**, PolyPatcher is **CC BY-NC-SA 4.0**, Graphite is **Polyform Shield**, simpleculling has **no licence**. Read for technique; reimplement; do not paste.
- **Negative:** `https://github.com/SonaGG/Graphite` is not publicly reachable right now; no source was read for Graphite.
- **No benchmark was run this pass.** Every FPS consequence above is `[INFERRED]` until the probe is run.

---

## 10. One-line reference

Vanilla 1.8.9 = 4,624 chunks at RD8, one `BlockPos` per chunk per moving frame, 3 state calls per chunk layer,
13 state calls per model part, 8,000-slot region caches; the ecosystem fix = RenderLib caches + one GPU
occlusion pass (65,536 boxes, 28 B records) + a bounded culling thread.

---

## 11. Ten-line summary

1. Vanilla 1.8.9 uses 2 chunk builders, 5 batchers, a 100-entry rebuild queue and 4 layer buffers per section.
2. `ViewFrustum.updateChunkPositions` allocates one `BlockPos` per render chunk: 4,624 at RD8, 17,424 at RD16.
3. `setupTerrain` allocates per BFS node and copies the ancestor `Set<EnumFacing>` into every child; 6 bits suffice.
4. `RegionRenderCache` allocates 8,000 ints + 8,000 refs = 64-96 KB per rebuilt section; the 18^3 space needs only 5,832.
5. Display-list chunk submission costs 3 `GlStateManager` calls + 1 draw per chunk layer; RD8 upper bound is 18,496 draws.
6. A biped model costs 100 state calls (9 + 7 x 13), `doRender` 13, `e()` 6, and each layer 8 state + ~30 raw GL calls.
7. Our helper has 31 immediate-mode `glBegin` blocks, 1 display-list pair and the HUD/text caches; the geometry batcher is still missing.
8. The 1.8.9 ecosystem answers with RenderLib AABB/renderer caches, a 65,536-box GPU occlusion pass and a 10 ms culling thread.
9. 46/84/86 still correctly report no chunk/entity/tile culling transformer; 84's "no font/measure cache" HUD row is stale.
10. Top moves: remove `BlockPos` allocation (S), bitmask BFS (S/M), entity culling (M), region-cache pooling (M), multi-draw terrain (L).
