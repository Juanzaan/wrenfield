# 77 - Minecraft 1.8.9 hot render and tick sites

Date: 2026-12-18. Worker: RE subagent. Goal: the exact hottest 1.8.9 render-loop and tick methods, with call graphs, cost drivers, available locals and a first-pass hook design for native acceleration. No benchmark was run; every runtime number below is `[INFERRED]` and every static number is `[LOCAL]`.

**Sources.**
- Vanilla 1.8.9: `%APPDATA%\.minecraft\versions\1.8.9\1.8.9.jar` (2,507 classes), decompiled with Vineflower into scratch `%TEMP%\swarm\hotsites`.
- OptiFine: `%USERPROFILE%\.lunarclient\offline\multiver\OptiFine_v1_8.jar`. It ships xdelta patches, not patched classes; only the patch-file inventory is directly readable.
- Lunar: `%TEMP%\lunar-re` (OneClient mod jar) plus the prior dossiers `research/19`, `25`, `26`, `59`, `70`.
- Mappings: `research/mcp/1.8.9/joined.srg` (obf -> SRG) joined with MCP stable_22 `methods.csv` / `fields.csv` via `research/mcp/resolve.ps1`.
- `javap` (JDK 21.0.12.1) for descriptors, LocalVariableTable slot maps and static instruction counts.

**Tags.** `[LOCAL]` = read from an artifact on this machine (decompiled code, bytecode, mapping files, patch inventory). `[DOC]` = only stated in a prior research note. `[INFERRED]` = reasoned consequence (runtime cost, call frequency), not directly measured.

**Instruction counts** are static bytecode instruction counts from `javap -c`, not executed instructions. They are useful for comparing method complexity and for sizing JVMTI instrumentation cost, not as a profile.

---

## 0. Where the time goes, in one paragraph

The 1.8.9 frame is a single-threaded Java renderer with two chunk-builder threads. Per frame the main thread walks the visible `RenderChunk` list three times (setup terrain, four block-layer submissions, entity + block-entity passes) and issues one GL draw per non-empty chunk layer. The two expensive CPU regions are chunk rebuild (16x16x16 block scan, per-face model tessellation and AO/light lookup, on the builder threads) and the per-frame entity/model pass (renderer lookup, pose math, per-part GL state and display lists). `[LOCAL]` structure; `[INFERRED]` cost shares.

The most valuable native targets are the ones with a coarse boundary and a large inner loop: a whole section mesh, a whole visible-chunk set, a whole collision query, a whole light BFS. Per-block or per-vertex crossings are not worth it.

---

## 1. Frame path and call graph

`[LOCAL]` from the decompiled classes and the method tables in §2.

```
Minecraft.runGameLoop                      ave.av()V                         423 ins
├─ Timer.updateTimer                       nt.a()V
├─ Minecraft.runTick                       ave.s()V
│  ├─ World.updateEntities (client)         adm / bdb.doTick                      per-entity tick
│  │  └─ Entity.onUpdate                   pk.t_()V -> pk.K()V                 218 ins/entity
│  │     └─ Entity.moveEntity -> World.getCollidingBoundingBoxes
│  │        adm.a(Lpk;Laug;)Ljava/util/List;                                    186 ins/entity-move
│  │        └─ AxisAlignedBB.calculateX/Y/ZOffset  aug.a/b/c(Laug;D)D          73 ins each
│  ├─ EntityRenderer.updateCameraAndRender  bfk.a(FJ)V                          387 ins
│  │  ├─ EntityRenderer.renderWorld        bfk.b(FJ)V
│  │  │  └─ EntityRenderer.renderWorldPass bfk.a(IFJ)V    x2 (pass 0, 1)         551 ins
│  │  │     ├─ RenderGlobal.setupTerrain   bfr.a(Lpk;DLbia;IZ)V                  627 ins
│  │  │     │  └─ ViewFrustum.updateChunkPositions  bga.a(DD)V                   86 ins
│  │  │     ├─ RenderGlobal.updateChunks   bfr.a(J)V                             46 ins
│  │  │     │  └─ ChunkRenderDispatcher.updateChunkLater  bho.a(Lbht;)Z
│  │  │     ├─ RenderGlobal.renderBlockLayer  bfr.a(Ladf;DILpk;)I   x4         175 ins
│  │  │     │  └─ RenderList.renderChunkLayer  bft.a(Ladf;)V                     35 ins
│  │  │     │     └─ RenderChunk display list / VertexBuffer.drawArrays
│  │  │     ├─ RenderGlobal.renderEntities bfr.a(Lpk;Lbia;F)V                   623 ins
│  │  │     │  ├─ RenderManager.renderEntity  biu.a(Lpk;DDDFFZ)Z  xN          131 ins
│  │  │     │  │  └─ RendererLivingEntity.doRender  bjl.a(Lpr;DDDFF)V          272 ins
│  │  │     │  │     ├─ ModelBiped.setRotationAngles  bbj.a(FFFFFFLpk;)V       604 ins
│  │  │     │  │     ├─ ModelRenderer.render  bct.a(F)V  x7+                  213 ins
│  │  │     │  │     └─ LayerHeldItem / LayerArmor -> ItemRenderer
│  │  │     │  └─ TileEntityRendererDispatcher.renderTileEntity  bhc.a(...)
│  │  │     └─ ItemRenderer.renderItemInFirstPerson  bfn.a(F)V                 145 ins
│  │  ├─ GuiIngame.renderGameOverlay        avo.a(F)V
│  │  └─ EntityRenderer.renderHand         bfk.b(FI)V
│  └─ Minecraft.runTick sound/timer/output
└─ Display.update + Display.sync

Chunk builder threads (2, daemon)           bhp.run
└─ ChunkRenderDispatcher task
   └─ RenderChunk.rebuildChunk              bht.b(FFFLbhn;)V                    254 ins
      ├─ RegionRenderCache ctor             bff.<init>  (8000 int + 8000 refs)
      ├─ for 4096 block positions           cj.b(pos, pos+15)
      │  ├─ RegionRenderCache.getBlockState bff.p(Lcj;)Lalz;                     22 ins
      │  └─ BlockRendererDispatcher.renderBlock  bgd.a(Lalz;Lcj;Ladq;Lbfd;)Z     65 ins
      │     └─ BlockModelRenderer.renderModel  bgf.a(...)Z / bgf.b(...)Z          59/83 ins
      │        ├─ renderModelAmbientOcclusionQuads   bgf.a(...List;[F;BitSet;b)  314 ins
      │        ├─ fillQuadBounds                    bgf.a(Afh;[ILcq;[F;BitSet)   415 ins
      │        └─ RegionRenderCache.getCombinedLight bff.b(Lcj;I)I               24 ins
      └─ upload display list / VBO           bho.a(Lbfd;Lbht;) / bho.a(Lbfd;Lbmt;)
```

---

## 2. Frame-path method cards

### 2.1 `ave` = `Minecraft` - `runGameLoop` `()V`

- **Obf/MCP:** `ave.av()` -> `func_71411_J` -> `runGameLoop` `[LOCAL]`.
- **Static shape:** 423 bytecode ins, 43 branches, 77 call sites `[LOCAL]`.
- **What it does:** drains scheduled tasks, runs N ticks (`this.Y.b`), calls `EntityRenderer.updateCameraAndRender(partialTicks, nanoTime)` (line 725), then post-render work, FPS string bookkeeping and `Display.sync` when the FPS limit is below max `[LOCAL]`.
- **Cost drivers:** the whole tick + render budget; it is the frame boundary, not itself a hot body. Its value is that all per-frame state is on one stack: `this.h` world, `this.o` EntityRenderer, `this.g` RenderGlobal, `this.j` EffectRenderer, `this.Y` Timer `[LOCAL]`.
- **Locals:** slot 0 `this`; frame locals are long `☃` start time and the tick counters `[LOCAL LVT]`.
- **Hook:** JVMTI breakpoint at entry and before `Display.update` (offset of line 752) gives a frame bracket for instrumenting every callee; read `Timer` fields (`elapsedPartialTicks`, `elapsedTicks`) and `Minecraft.debugFPS`. Good anchor for a frame-level profiler, not an optimisation.
- **Rust:** not a target. Off-thread: no (owns GL thread).

### 2.2 `bfk` = `EntityRenderer` - `updateCameraAndRender` `(FJ)V`

- **Obf/MCP:** `bfk.a(FJ)` -> `func_181560_a` -> `updateCameraAndRender` `[LOCAL]`.
- **Static shape:** 387 ins, 28 branches, 65 calls `[LOCAL]`.
- **What it does:** mouse deltas, GUI input, then `renderWorld(partialTicks, nanoTime)` (line 830) and `GuiIngame.renderGameOverlay` (line 848), then screen rendering. Also computes the frame time budget `Math.max(1e9/fps/4 - elapsed, 0)` at lines 828-830 `[LOCAL]`.
- **Cost drivers:** one call per frame; the expensive part is everything it calls. The FPS limiter arithmetic is trivial.
- **Locals:** `(FJ)V`: slot 0 `this`, 1 float partialTicks, 2-3 long nanoTime; no long-lived objects `[LOCAL LVT would show; read from code]`.
- **Hook:** breakpoint entry/exit, read `Minecraft.fpsLimit` (`this.h.t.g`), system time before/after; useful to attribute frame time between world and GUI. `[INFERRED]` gui cost matters in modded HUDs, not vanilla.
- **Rust:** no. Off-thread: no.

### 2.3 `bfk` = `EntityRenderer` - `renderWorldPass` `(IFJ)V`

- **Obf/MCP:** `bfk.a(IFJ)` -> `func_175068_a` -> `renderWorldPass` `[LOCAL]`.
- **Static shape:** 551 ins, 17 branches, 134 calls `[LOCAL]` - the highest call-site count in the frame.
- **What it does:** clears, sets the camera, builds a `Frustum` (`bic`), then in order: sky, terrain setup (`bfr.a(pk,D,bia,I,Z)` line 1002), `RenderGlobal.updateChunks` (line 1005), four `renderBlockLayer` calls (lines 1012-1085), `renderEntities` (line 1026), destroy-progress overlay, particles (`bec`), weather, hand (`bfn`), and the two passes for anaglyph (pass 0/1) `[LOCAL]`.
- **Cost drivers:** the sum of all callees; it is invoked twice per frame when anaglyph is on, otherwise once with pass 2 `[LOCAL]`.
- **Locals:** `(IFJ)V`: slot 0 `this`, 1 int pass, 2 float partialTicks, 3-4 long finishTime; object locals from line 177: slot 8 `bia` frustum, slot 9 `pk` view entity, slots 10-15 doubles camera interpolation, slot 16 `wn` player for the outline `[LOCAL LVT]`.
- **Hook:** breakpoint at entry/exit with `Profiler` sections already present ("terrain_setup", "terrain", "entities", "hand") - the cheapest accurate attribution on the main thread. Read `this.ae` frame counter and the `Profiler` timings at exit.
- **Rust:** no. Off-thread: no.

### 2.4 `bfr` = `RenderGlobal` - `setupTerrain` `(Lpk;DLbia;IZ)V`

- **Obf/MCP:** `bfr.a(Lpk;DLbia;IZ)V` -> `func_174970_a` -> `setupTerrain` `[LOCAL]`.
- **Static shape:** 627 ins, 60 branches, 80 call sites `[LOCAL]`.
- **What it does:** camera delta, `ViewFrustum.updateChunkPositions`, then a BFS over render chunks when the camera moved or visibility changed: seed from the chunk containing the camera, expand six neighbours while each chunk passes `bia.a(AABB)` (frustum) and `VisGraph` connectivity, collecting `RenderGlobal$ContainerLocalRenderInformation` entries. Afterwards it walks the visible list, dispatches dirty chunks to `ChunkRenderDispatcher.updateChunkLater` (bounded by a time budget) or queues them in `this.l`, and rebuilds `this.l` as a `LinkedHashSet` every call `[LOCAL]`.
- **Cost drivers:** `[LOCAL]` the BFS allocates a `LinkedList`, one `ContainerLocalRenderInformation` per visited chunk, and **copies the visited-direction set into every child** (`c.addAll(parent.c)` at lines 644-645) - allocation and O(path length) copying per node. `[INFERRED]` at render distance 8 the chunk grid is 17x17x16 = 4,624 render chunks; a full BFS touches up to that many nodes with six edge tests each. It runs only when `this.ac` is true (camera moved/rotated or chunk visibility changed), i.e. almost every frame while moving.
- **Locals:** `(Lpk;DLbia;IZ)V`: slot 0 `this`, 1 `pk` view entity, 2-3 `D` camera X, 4 `bia` frustum, 5 `I` pass, 6 `Z` hasForcedFrustum `[LOCAL LVT]`.
- **Hook:** breakpoint at entry reads entity, camera and frustum; at exit read `this.m` (visible list), `this.l` (pending update set), `this.ac` (dirty flag), `this.o` (ViewFrustum) and `this.N` (ChunkRenderDispatcher). To measure BFS size, breakpoint at the `Queue.poll` call site or count `this.m.size()`.
- **Rust:** plausible. The input is small (chunk AABBs, six frustum planes, a visgraph bitmask), the output is an ordered list of chunk indices. A Rust "visible set" routine called once per frame from a transform at the BFS would replace thousands of Java AABB tests and set copies. Effort M.
- **Off-thread:** partially - the visibility set can be computed on a worker from a camera snapshot; Java still has to consume the list.

### 2.5 `bfr` = `RenderGlobal` - `renderEntities` `(Lpk;Lbia;F)V`

- **Obf/MCP:** `bfr.a(Lpk;Lbia;F)V` -> `func_180446_a` -> `renderEntities` `[LOCAL]`.
- **Static shape:** 623 ins, 66 branches, 106 call sites `[LOCAL]`.
- **What it does:** `[LOCAL]` in order: tile-entity pre-pass (`bhc.a.a`), entity outline framebuffer branch, then **for each visible render chunk** (`this.m`) it gets the `Chunk`, indexes `chunk.entitySections[blockPos.getY()>>4]`, iterates that section's entities, range-tests with `RenderManager.a(entity, frustum, dx, dy, dz)`, and calls `biu.a(entity, partialTicks)`; then a second pass over the same chunks for block entities via `bhc.a.a(tileEntity, partialTicks, -1)`; then pending tile entities (`this.n`); then destroyed-block icons; counters `S` rendered entities, `R` loaded entities, `T` block entities `[LOCAL]`.
- **Cost drivers:** `[INFERRED]` per-frame cost scales with visible entities (players, mobs, items) not with total loaded entities, because the section lists are pre-bucketed. Per entity: `RenderManager` range test + `getEntityRenderObject` map lookup + `doRender`. Per block entity: dispatcher map lookup + renderer. The per-frame allocation is small but the list-of-lists walk is branchy.
- **Locals:** slot 0 `this`, 1 `pk` view entity, 2 `Lbia` frustum, 3 `F` partialTicks; later slots 10 `pk` camera, 11-15 doubles interpolated camera, 17 `List<pk>` loaded entity list `[LOCAL LVT]`.
- **Hook:** entry gives camera/frustum; exit gives counters `this.S`, `this.R`, `this.T` (printed by `getDebugInfoEntities`: `E: S/R, B: T, I: R-T-S`) `[LOCAL]`. Breakpoint on `biu.a` per entity for per-entity timing; read `pk` type, position, `pk.l` world.
- **Rust:** not as a replacement (the body is GL dispatch). Plausible as a Rust helper that, given a SoA snapshot of entity positions/types and the camera, returns a sorted visible index list to replace the Java range test and ordering. Crossing cost is per entity; acceptable for hundreds, not thousands. Effort M.
- **Off-thread:** visibility list yes; GL no.

### 2.6 `bfr` = `RenderGlobal` - `renderBlockLayer` `(Ladf;DILpk;)I`

- **Obf/MCP:** `bfr.a(Ladf;DILpk;)I` -> `func_174977_a` -> `renderBlockLayer` `[LOCAL]`.
- **Static shape:** 175 ins, 19 branches, 23 calls `[LOCAL]`.
- **What it does:** for translucent layers it resorts nearby chunks (up to 15 per frame); then it iterates the visible list forward (opaque layers) or backward (translucent), checks `compiledChunk.hasLayer(layer)`, and calls `RenderList.renderChunkLayer` for each chunk `[LOCAL]`.
- **Cost drivers:** `[LOCAL]` one list pass per layer (4 layers), one `glCallList`/VBO draw per non-empty chunk. `[INFERRED]` draw calls per frame = sum over layers of non-empty visible chunks; at render distance 8 with ~4.6k render chunks and a typical frustum keeping a third, the order is hundreds to ~1.5k draw calls per frame, and the translucent layer adds a distance sort.
- **Locals:** slot 0 `this`, 1 `Ladf` layer, 2-3 `D` camera X, 4 `I` pass, 5 `pk` view entity; locals 6-10 doubles last sort position, 12 `I` drawn, 13 `Iterator`, 14 `ContainerLocalRenderInformation` `[LOCAL LVT]`.
- **Hook:** entry reads layer/pass; exit `I` return = chunks drawn for that layer (directly usable as a draw-call counter). Read `this.m` for the visible list.
- **Rust:** plausible only for ordering/visibility (produce the per-layer chunk index list in Rust); GL submission stays Java. Java patch (region-based visibility) is the better lane. Effort M.

### 2.7 `biu` = `RenderManager` - `renderEntity` `(Lpk;DDDFFZ)Z`

- **Obf/MCP:** `biu.a(Lpk;DDDFFZ)Z` -> `func_147939_a` -> `renderEntity` `[LOCAL]`.
- **Static shape:** 131 ins, 18 branches, 28 call sites `[LOCAL]`.
- **What it does:** looks up the `Render` for the entity class (`getEntityRenderObject`), calls `doRender`, then `doRender` post-pass (shadow), then the hitbox debug path when enabled `[LOCAL]`.
- **Cost drivers:** per visible entity per frame: a map lookup keyed by class, a `Render` virtual dispatch, exception-table setup. `[DOC]` Lunar explicitly caches this player-renderer lookup (`research/26` §1 #8, `research/70` R9).
- **Locals:** slot 0 `this`, 1 `pk` entity, 2-3/4-5/6-7 doubles pos, 8/9 floats yaw/pitch, 10 `Z` debug flag, 11 `biv` renderer `[LOCAL LVT]`.
- **Hook:** breakpoint entry reads entity + position; exit reads boolean return and slot 11 renderer class. Excellent hook for ESP/name-tag work too.
- **Rust:** no (virtual dispatch into GL renderers). Java patch: cache renderer per entity class/skin type. Effort S.

### 2.8 `bjl` = `RendererLivingEntity` - `doRender` `(Lpr;DDDFF)V`

- **Obf/MCP:** `bjl.a(Lpr;DDDFF)V` -> `func_76986_a` -> `doRender` `[LOCAL]`.
- **Static shape:** 272 ins, 16 branches, 38 call sites `[LOCAL]`.
- **What it does:** interpolates yaw/pitch, applies hurt/riding rotations, sets up lightmap, calls `ModelBase.render(entity, limbSwing, ...)`, renders the death/nametag passes and armor layers, restores GL state `[LOCAL]`.
- **Cost drivers:** per living entity per frame: matrix pushes, lightmap/color state changes, model render, one or more layers. `[INFERRED]` for a field of 50 players this is the dominant CPU cost of `renderEntities` after GL submission.
- **Locals:** slot 0 `this`, 1 `pr` entity, 2-7 doubles pos, 8/9 floats yaw/pitch, 10-12 floats interpolated rotations, 13 `pr` riding entity, 14-17 floats body/head yaw and pitch, 18 `Z` brightness flag `[LOCAL LVT]`.
- **Hook:** breakpoint entry reads entity + position; exit reads nothing useful. For counting, increment per class. Read `this.f` (ModelBase) for the model instance.
- **Rust:** no. Java patch: armor texture cache (`[DOC]` Lunar does this), name-tag distance culling. Effort S.

### 2.9 `bbj` = `ModelBiped` - `setRotationAngles` `(FFFFFFLpk;)V`

- **Obf/MCP:** `bbj.a(FFFFFFLpk;)V` -> `func_78087_a` -> `setRotationAngles` `[LOCAL]`.
- **Static shape:** 604 ins, 10 branches, 22 calls `[LOCAL]`; 7 `ModelRenderer` parts (`e..k`) `[LOCAL fields]`.
- **What it does:** pure trigonometry and branch logic that writes the pose fields of the 7 biped parts: limb swing, helmet/armor flag, held-item arm rotation, sneaking, riding, bow/aim states `[LOCAL]`.
- **Cost drivers:** per player/mob per frame, pure float math. `[INFERRED]` cheap per call but multiplied by layers: armor renders instantiate additional `ModelBiped` objects, so one player can run it 2-5 times per frame.
- **Locals:** slots 1-6 floats limbSwing, limbSwingAmount, ageInTicks, netHeadYaw, headPitch, scale; 7 `pk` entity `[LOCAL LVT]`.
- **Hook:** breakpoint entry reads all 6 floats + entity; exit reads the 7 `ModelRenderer` rotation fields. A redirect/transform could route to a Rust pose function returning a 7x6 float matrix.
- **Rust:** plausible: pure math, coarse call, small fixed output. But the output is immediately consumed by Java GL code, so the call overhead per entity per layer matters; only worth it if batched for many entities. Effort M.

### 2.10 `bct` = `ModelRenderer` - `render` `(F)V`

- **Obf/MCP:** `bct.a(F)V` -> `func_78785_a` -> `render` `[LOCAL]`.
- **Static shape:** 213 ins, 26 branches, 23 call sites `[LOCAL]`.
- **What it does:** applies translation/rotation/scale, then either calls the cached GL display list (`this.u`) or rebuilds it: one `glNewList`, one `Tessellator` quad per `bcr` face, `glEndList` `[LOCAL]`.
- **Cost drivers:** per part per model per frame: matrix math + GL state + `glCallList`. `[LOCAL]` the quad list is only rebuilt when `this.t` is false (dirty); steady state is display-list replay. So the instruction count overstates the steady-state cost; `[INFERRED]` the cost is GL call overhead and matrix pushes, not tessellation.
- **Locals:** slot 0 `this`, 1 float scale; slot 2 int loop index appears at offsets 176/282/361 `[LOCAL LVT]`. Fields: rotation `c..h`, `l` quad list, `u` display-list id, `t` compiled flag `[LOCAL fields]`.
- **Hook:** breakpoint entry reads `this` (part) + scale; exit reads `u` (display list id) and `t`. Redirect `glCallList` is the only useful native angle, and it is not.
- **Rust:** no - the body is GL. Off-thread: no.

### 2.11 `bfn` = `ItemRenderer` - item and hand rendering

- **Obf/MCP:** `bfn.a(F)V` -> `func_78440_a` -> `renderItemInFirstPerson`; `bfn.a(Lpr;Lzx;Lbgr$b;)V` -> `func_178099_a` -> `renderItem` `[LOCAL]`.
- **Static shape:** first-person 145 ins / 12 branches / 26 calls; world-item 39 ins / 6 branches / 11 calls `[LOCAL]`. The hand sub-paths are heavier: `a(bet,F,F,F)` 204 ins, `a(bet,F,F)` 122 ins, `f(F)` 173 ins `[LOCAL]`.
- **What it does:** first person renders the hand/held item with equip progress, swing, and item model; world items render through `ItemModelMesher` (`bgr`) into the baked model path `[LOCAL]`.
- **Cost drivers:** first-person once per frame; world items once per dropped item. `[INFERRED]` model lookup per item per frame is the avoidable part.
- **Locals:** `(F)V`: slot 0 `this`, 1 float partialTicks. `(Lpr;Lzx;Lbgr$b;)V`: slot 0 `this`, 1 `pr` entity, 2 `zx` stack, 3 `bgr$b` transform type `[LOCAL]`.
- **Hook:** breakpoint entry on both; read held stack (`zx.b()` item id, metadata) and transform type. Exit reads no state.
- **Rust:** no. Java patch: cache baked model per (item, metadata) instead of re-resolving. Effort S.

---

## 3. Chunk meshing

### 3.1 `bht` = `RenderChunk` - `rebuildChunk` `(FFFLbhn;)V`

- **Obf/MCP:** `bht.b(FFFLbhn;)V` -> `func_178581_b` -> `rebuildChunk` `[LOCAL]`.
- **Static shape:** 254 ins, 21 branches, 68 call sites `[LOCAL]`.
- **What it does:** `[LOCAL]` locks the chunk, builds a `RegionRenderCache` over `pos-1 .. pos+16`, iterates all 4096 block positions (`cj.b(pos, pos+15)`), fetches the state, tracks tile entities, and for every block with a render type calls `BlockRendererDispatcher.renderBlock(state, pos, regionCache, worldRenderer)`. Per render layer it checks whether the layer is dirty and uploads/tessellates.
- **Cost drivers:** `[LOCAL]` 4,096 block visits per rebuild, one `RegionRenderCache.getBlockState` each, one `renderBlock` per non-air block; `[LOCAL]` per-rebuild allocations: `RegionRenderCache` (8,000 ints + 8,000 refs), `VisGraph`, `HashSet` for tile entities, `boolean[4]`, per-layer `BufferBuilder` growth. `[INFERRED]` a full section with ~1,000 visible blocks does ~1,000 model dispatches and ~6,000 face tests; this is the single largest per-rebuild CPU body.
- **Locals:** slots 1-3 floats camera, 4 `CompiledChunk` (`bhn`), 5 `bhq` compiled chunk, 6 int pass, 7 `cj` position, 8 `cj` max position, 9 `adq` region cache, 10 `bhw` VisGraph, 11 `Set` tile entities, 12 `boolean[]` layerRendered, 13 `bgd` dispatcher, 14 `Iterator`, 15 `cj.a` cursor, 16 `alz` state, 17 `afh` block, 18 `akw` tile entity / `adf` layer, 19 `bhd` renderer / int, 20 `bfd` buffer `[LOCAL LVT]`.
- **Hook:** breakpoint at entry reads `this.f` position, `this.d` world, `this.e` RenderGlobal, `this.m` VBO array; at exit read `bhn` compiled layers and vertex counts (`bhn.a` / per-layer buffer counts). For a redirect, replace the 4096-block loop with a native section mesher, keeping Java for buffer upload.
- **Rust:** plausible and the highest-value target. Coarse boundary (one section in, per-layer vertex buffers out), big inner loop, cache-friendly SoA input. Needs a complete reimplementation of the block-model rules (see 3.2-3.4). Effort L.
- **Off-thread:** already off-thread: 2 daemon "Chunk Batcher" workers, queue capacity 100, 5 render builders `[LOCAL bho]`.

### 3.2 `bgd` = `BlockRendererDispatcher` - `renderBlock` `(Lalz;Lcj;Ladq;Lbfd;)Z`

- **Static shape:** 65 ins, 9 branches, 13 calls `[LOCAL]`.
- **What it does:** selects the block's render type (model, liquid, chest, ...), gets the baked model from the state, and calls `BlockModelRenderer.renderModel` or the fluid renderer `[LOCAL]`.
- **Cost drivers:** per non-air block per rebuild; the branch and model lookup are small, the callee is the weight.
- **Locals:** `(Lalz;Lcj;Ladq;Lbfd;)Z`: slot 1 state, 2 pos, 3 blockAccess, 4 buffer `[LOCAL LVT would show; from signature]`.
- **Hook:** entry per block is too frequent for JVMTI breakpoints (`[INFERRED]` 1000+ per section). Use it as a sampling point only, or fold into the native mesher.
- **Rust:** only as part of 3.1.

### 3.3 `bgf` = `BlockModelRenderer` - model tessellation

- **Obf/MCP:** `[LOCAL]`
  - `bgf.a(Ladq;Lboq;Lalz;Lcj;Lbfd;)Z` -> `renderModel` wrapper, 16 ins.
  - `bgf.a(Ladq;Lboq;Lalz;Lcj;Lbfd;Z)Z` -> `renderModel` with AO flag, 59 ins / 8 branches / 14 calls.
  - `bgf.b(Ladq;Lboq;Lafh;Lcj;Lbfd;Z)Z` -> `renderModelStandard`, 83 ins / 9 branches / 12 calls.
  - `bgf.a(Ladq;Lboq;Lafh;Lcj;Lbfd;Z)Z` -> `renderModelAmbientOcclusion`, 86 ins.
  - `bgf.a(Ladq;Lafh;Lcj;Lbfd;List;F[];BitSet;bgf$b)` -> `renderModelAmbientOcclusionQuads`, 314 ins / 57 calls.
  - `bgf.a(Lafh;int[];Lcq;float[];BitSet)` -> `fillQuadBounds`, 415 ins / 64 branches / 46 calls.
  - `bgf.a(Ladq;Lafh;Lcj;Lcq;IZLbfd;List;BitSet)` -> `renderModelStandardQuads`, 214 ins / 29 calls.
- **What it does:** for each of the six faces of a block, gets the quads from the baked model, culls them against neighbours, computes per-vertex AO/light (AO path) or flat brightness (standard path), and emits vertices into the `BufferBuilder` `[LOCAL]`.
- **Cost drivers:** `[LOCAL]` in the AO quad path each vertex does one `getBlockState(offset)` and one `getCombinedLight`, i.e. 4 state + 4 light lookups per quad, up to 24 of each per full block; `fillQuadBounds` recomputes min/max and the face-visibility `BitSet` per quad. `[INFERRED]` this is the arithmetic core of the rebuild, and it is polymorphic through `Block` and `BakedQuad` virtuals.
- **Locals (AO quads):** slot 1 blockAccess, 2 block, 3 pos, 4 buffer, 5 `List<BakedQuad>`, 6 `float[]` bounds, 7 `BitSet`, 8 `bgf$b` AO face `[LOCAL LVT]`.
- **Hook:** JVMTI at the per-block `renderModel` entry is too fine (thousands/section). Instrument at `rebuildChunk` granularity and aggregate; or use a transform redirect around the whole quad loop to a native routine.
- **Rust:** plausible only inside the section mesher. Fine-grained per-block native calls are not viable. Effort L (same as 3.1).

### 3.4 `bff` = `RegionRenderCache` - section neighbourhood cache

- **Obf/MCP:** `bff.p(Lcj;)Lalz;` -> `getBlockState`, 22 ins / 2 branches; `bff.b(Lcj;I)I` -> `getCombinedLight`, 24 ins / 2 branches `[LOCAL]`.
- **What it does:** `[LOCAL]` index = `(x-gx)*400 + (z-gz)*20 + (y-gy)` into an 8,000-entry `int[]` light cache and `IBlockState[]` state cache; miss falls through to the `ChunkCache` super class and writes the cache. This is the only block/light accessor used by the mesher.
- **Cost drivers:** called several times per block/face; the cached path is one index computation + array read, the miss path goes through `ChunkCache` and `Chunk.getBlockState`. `[INFERRED]` cache misses dominate on first touch of a neighbourhood, hits dominate afterwards.
- **Locals:** slot 0 `this`, 1 `cj` pos, 2 int index, 3 `alz` result `[LOCAL LVT]`.
- **Hook:** entry gives pos; exit gives state/combined light. Too frequent for JVMTI breakpoints; a redirect to a Rust cache is only meaningful if the mesher itself is native.
- **Rust:** plausible as part of the section mesher: padded 18x18x18 SoA block-state + light arrays, direct index. Effort M (inside the L effort).

### 3.5 `bho` = `ChunkRenderDispatcher` - dispatch and budgets

- **Obf/MCP:** `[LOCAL]`
  - `bho.a(Lbht;)Z` -> `updateChunkLater` - 35 ins, enqueues a rebuild.
  - `bho.b(Lbht;)Z` -> `updateChunkNow` - 25 ins, synchronous rebuild.
  - `bho.c(Lbht;)Z` -> `updateTransparencyLater` - 38 ins.
  - `bho.a(J)Z` -> `runChunkUploads` - 49 ins, time-budgeted upload loop.
  - `bho.b()V` -> `stopChunkUpdates` - 27 ins.
- **What it does:** `[LOCAL]` two daemon worker threads consume `bhn` compile tasks from an `ArrayBlockingQueue(100)`; display-list uploads are bounded by a nanoTime budget; five `bfg` render builders are recycled.
- **Cost drivers:** queue contention and upload time slicing; the budget is the source of chunk pop-in and frame variance. `[DOC]` Lunar's "Lazy Chunk Loading" mixin cancels submissions every N ticks (`research/70` R3), and "chunk update merge" dedupes dirty chunks (`research/26` #5).
- **Locals:** `updateChunkLater`: slot 0 dispatcher, 1 `bht` chunk. `runChunkUploads`: slot 0 dispatcher, 1 long deadline.
- **Hook:** breakpoint on `updateChunkLater` entry to count submissions per frame; on `runChunkUploads` exit to read remaining queue size (`this.d.size()`, `this.h.size()`, `this.e.size()` via `getDebugInfo`).
- **Rust:** not directly; this is the scheduler. Java patch lane.

### 3.6 OptiFine equivalents

- `[LOCAL]` OptiFine's patch set contains xdelta patches for exactly these classes: `bht` RenderChunk (16,198 B), `bgf` BlockModelRenderer (15,962 B), `bff` RegionRenderCache (3,389 B), `bho` ChunkRenderDispatcher (6,479 B), `bfr` RenderGlobal (63,743 B), `bfk` EntityRenderer (49,201 B), `bga` ViewFrustum (5,570 B), `bic` Frustum (1,054 B), `bft` RenderList (2,528 B), `bmt` VertexBuffer (2,046 B), `bfd` WorldRenderer (17,984 B), `biu` RenderManager (12,532 B), `bjl` RendererLivingEntity (14,928 B), `bct` ModelRenderer (8,856 B), `bfn` ItemRenderer (12,392 B).
- `[INFERRED]` from OptiFine's documented feature set and the prior local dossiers (`research/25`, `26`): VBO chunk rendering, fast render / region-based chunk visibility, smarter chunk update ordering, connected textures and multi-texture, better AO. The patched classes above are consistent with that but the xdelta payloads were not applied, so per-method OptiFine changes are not verified here.
- `[DOC]` Lunar's OptiFine integration reads `Config.isFastRender`, `Config.isRenderRegions` and patches `RenderChunk.isChunkRegionEmpty$optifine` (`research/26` §4, `research/70` R5).

### 3.7 Lunar equivalents

- `[DOC]` `research/59` count table: `bfr` RenderGlobal 15 mixins / 85 injects, `bfk` EntityRenderer 28 / 112, `bht` RenderChunk 2, `bff` RegionRenderCache 1, `bho` ChunkRenderDispatcher 1, `bic` Frustum 1, `bgf` BlockModelRenderer 2, `bhc` TileEntityRendererDispatcher 4.
- `[DOC]` `research/70`: lazy chunk loading (render submission throttle, default MEDIUM = 10 ticks), duplicate chunk-update merge, VBO/flawless-chunk fix, sky render-distance override, RegionRenderCache combined-light memo, Turbo entity/block-entity batching, lighting fast path.
- `[LOCAL]` `%TEMP%\lunar-re` itself contains no `net/minecraft` classes - Lunar's vanilla patches are applied at runtime from the legacy mixin jar, so the class bodies are not in this tree.

---

## 4. Lighting

`[LOCAL]` 1.8.9 has no method named `updateLightByType`. That is a 1.7/Forge-era name. The 1.8.9 light path is `World.checkLightFor` + `Chunk.relightBlock` / `generateSkylightMap` / `enqueueRelightChecks`, and `EnumSkyBlock` (`ads`) is just the two-value enum.

### 4.1 `adm` = `World` - `checkLightFor` `(Lads;Lcj;)Z`

- **Obf/MCP:** `adm.c(Lads;Lcj;)Z` -> `func_180500_c` -> `checkLightFor` `[LOCAL]`.
- **Static shape:** 567 ins, 29 branches, 49 calls `[LOCAL]`.
- **What it does:** `[LOCAL]` BFS light propagation over a `int[32768]` queue (`this.H`, packed 63-bit coordinates plus level), de-queueing positions, comparing stored vs computed light, clearing and re-propagating into neighbours, six directions per node, bounded by array capacity.
- **Cost drivers:** `[LOCAL]` queue array 32,768 entries; up to six neighbour visits per popped node; `getBlockState` + opacity per neighbour. `[INFERRED]` this runs on block changes, chunk load, and explosions, and is the main reason chunk loading and large updates stall.
- **Locals:** slot 0 `this`, 1 `ads` sky block type, 2 `cj` pos, 3-9 ints (old/new light, x/y/z), 10+ BFS loop ints, 15 `cj` cursor, 21 `cq[]` directions, 24 `cq` direction, 25-27 neighbour coords, 28 int bound `[LOCAL LVT]`.
- **Hook:** breakpoint entry reads enum + pos; exit reads boolean and the queue length reached. Count `this.H` occupancy at exit for a direct "light work" metric.
- **Rust:** plausible. Light propagation is a pure array BFS on section SoA data; a Rust engine could own the whole client light update off-thread and hand back changed sections. Effort L.
- **Off-thread:** plausible if the world write is fenced to the main thread; `[INFERRED]` chunk light propagation is already mostly local per section.

### 4.2 `amy` = `Chunk` - `relightBlock` `(III)V`

- **Obf/MCP:** `amy.d(III)V` -> `func_76615_h` -> `relightBlock` `[LOCAL]`.
- **Static shape:** 279 ins, 27 branches, 21 calls `[LOCAL]`.
- **What it does:** recomputes the height map and skylight column for one x/z after a block change, propagating down/up until the sky-light value stabilises, then notifies neighbouring chunks `[LOCAL]`.
- **Cost drivers:** per block change; worst case a full 256-block column. Called from `setBlockState` and the light engine `[INFERRED]`.
- **Locals:** slots 1-3 x/y/z; 4-5 ints old/new height; 6+ loop ints; 8 int opacity; 9 `amz` section; 11 iterator; 12 direction `[LOCAL LVT]`.
- **Hook:** entry reads coordinates; exit reads updated height map (`this.f[256]`). Too frequent for breakpoint in busy worlds; use sampling.
- **Rust:** plausible inside the light engine. Effort M.

### 4.3 `amy` = `Chunk` - `generateSkylightMap` `()V` and constructor

- **Obf/MCP:** `amy.b()V` -> `func_76603_b` -> `generateSkylightMap` `[LOCAL]`.
- **Constructor `[LOCAL]`:** `amy(adm, ans, int, int)` loops `16 x 16 x 256` = 65,536 positions per chunk load to populate section arrays.
- **What it does:** recomputes the skylight height map and propagation for the whole chunk after load `[LOCAL]`.
- **Cost drivers:** 65,536 block reads per chunk on the main thread during world load / chunk arrival `[LOCAL loop bound]`.
- **Hook:** entry/exit per chunk; count the loop with a breakpoint at the inner `getBlockState` call only in a staging world, not live.
- **Rust:** plausible: bulk SoA initialization. Effort M.

### 4.4 `adm` = `World` - `getCombinedLight` `(Lcj;I)I`

- **Obf/MCP:** `adm.b(Lcj;I)I` -> `func_175626_b` -> `getCombinedLight`, 23 ins `[LOCAL]`.
- **What it does:** queries sky and block light for a position, applies brightness table, packs `sky<<20 | block<<4` `[LOCAL]`.
- **Cost drivers:** per vertex in the mesher via `RegionRenderCache` (cached there), per entity per frame in the entity render path. `[INFERRED]` high call count, individually cheap.
- **Locals:** slot 0 `this`, 1 `cj`, 2 int lightValue `[LOCAL LVT]`.
- **Hook:** sampling only.
- **Rust:** only as part of a coarser cache/mesher.

---

## 5. Entity ticking and collision

### 5.1 `pk` = `Entity` - `onUpdate` `()V`

- **Obf/MCP:** `pk.t_()V` -> `func_70071_h_` -> `onUpdate`, which delegates to `pk.K()V` -> `func_70030_z` `[LOCAL]`.
- **Static shape:** `K()` 218 ins, 27 branches, 17 calls `[LOCAL]`.
- **What it does:** `[LOCAL]` base tick: portal handling, fire/lava damage, water movement, position history, bounding box, `moveEntity`, and child class overrides (living: AI, travel, collisions; player: input, sprint, jump).
- **Cost drivers:** per entity per tick, at 20 Hz. `[INFERRED]` with 300 loaded entities that is 6,000 invocations/s before AI and collision; in a busy world this competes with the render thread for CPU.
- **Locals:** slot 0 `this` only in `K()`; the server branch uses slots 1 `MinecraftServer`, 2 int dimension `[LOCAL LVT]`.
- **Hook:** breakpoint entry reads entity type, position, motion; exit reads updated `pk.s/t/u` and `pk.S()` bounding box. For a full tick profile, instrument `World.updateEntities` and aggregate by entity class.
- **Rust:** partially. Entity AI is entangled with the Java object graph and world callbacks; not a whole-method replacement. Pure helpers (AABB math, raycasts, list queries) are.
- **Off-thread:** no.

### 5.2 `adm` = `World` - `getCollidingBoundingBoxes` `(Lpk;Laug;)Ljava/util/List;`

- **Obf/MCP:** `adm.a(Lpk;Laug;)Ljava/util/List;` -> `func_72945_a` -> `getCollidingBoundingBoxes` `[LOCAL]`.
- **Static shape:** 186 ins, 24 branches, 33 calls `[LOCAL]`.
- **What it does:** `[LOCAL]` iterates the integer block range of the AABB (expanded by 1), calls `Block.addCollisionBoxesToList` for each position, then queries entities within the expanded AABB (`getEntitiesWithinAABBExcludingEntity`) and adds their bounding boxes. Allocates a `List` per call.
- **Cost drivers:** per entity move: block range volume (~2x3x2 for a player), block state fetch, AABB intersection per solid block; plus an entity list query. `[INFERRED]` this is one of the top CPU consumers in the tick path for a crowded world.
- **Locals:** slot 1 `pk` entity, 2 `aug` AABB; 3 returned `List`; 4-9 int bounds; 10 `ams` world border; 11-12 booleans; 13 `alz` state; 14 `cj.a` cursor; 15+ loop ints; 18 `aug` entity box `[LOCAL LVT]`.
- **Hook:** entry reads entity + AABB; exit reads returned list size. A breakpoint at the entity query call separates block vs entity cost.
- **Rust:** plausible. Input: AABB + entity id; output: list of AABBs. Requires a block-state snapshot or callback into Java for block collision shapes. If the mesher already holds section snapshots, a Rust broadphase + narrowphase is viable. Effort M.

### 5.3 `aug` = `AxisAlignedBB` - offset calculations

- **Obf/MCP:** `[LOCAL]` `aug.a(Laug;D)D` -> `calculateXOffset`, `aug.b(Laug;D)D` -> `calculateYOffset`, `aug.c(Laug;D)D` -> `calculateZOffset`; each 73 ins, 13 branches.
- **What it does:** clamps a movement delta against a list of colliding boxes, axis by axis `[LOCAL]`.
- **Cost drivers:** called 3x per entity move over the colliding list; pure double math and comparisons.
- **Locals:** slots 0 `this` box, 1 other box, 2 double delta `[LOCAL LVT]`.
- **Hook:** called from `moveEntity`; too fine for breakpoints in production, ideal for a redirect into a Rust swept-AABB routine.
- **Rust:** plausible as part of 5.2 (one native swept-AABB call replaces the list + three offsets). Effort M.

### 5.4 Entity list walks

- `[LOCAL]` `renderEntities` does **not** walk the global entity list for rendering; it walks the visible `RenderChunk` list and then each chunk's `entitySections[y>>4]` list (bfr lines 453-475). The global list is only read for the outline pass (`this.k.E()`).
- `[LOCAL]` `World.getCollidingBoundingBoxes` does query the global entity list per move (`getEntitiesWithinAABBExcludingEntity`).
- `[LOCAL]` `World.updateEntities` ticks the global entity list each tick.
- `[INFERRED]` therefore the entity-list walk that matters for FPS is the collision query and the tick loop, not the render loop; the render loop is chunk-section bucketed already.

---

## 6. Frustum culling

### 6.1 `bic` = `Frustum` - `isBoundingBoxInFrustum` `(Laug;)Z`

- **Obf/MCP:** `bic.a(Laug;)Z` -> `func_78546_a` -> `isBoundingBoxInFrustum` `[LOCAL]`.
- **Static shape:** 15 ins, 1 branch, 1 call `[LOCAL]`; it delegates to `bid.b(DDDDDD)Z` -> `ClippingHelper.isBoxInFrustum`, 96 ins / 20 branches `[LOCAL]`.
- **What it does:** tests an AABB against the six frustum planes, early-out per plane `[LOCAL ClippingHelper]`.
- **Cost drivers:** per render chunk per BFS edge, and per entity in `RenderManager.a` `[INFERRED]`. At 4.6k chunks and 6 directions the call count is tens of thousands per rebuild frame.
- **Locals:** slot 0 `this`, 1 `aug` box `[LOCAL LVT]`.
- **Hook:** entry reads box; exit boolean. Batch in a transform: replace the per-chunk loop in `setupTerrain` with one native call over an array of AABBs.
- **Rust:** plausible, excellent ratio: tiny input, tiny output, huge call count. Effort S/M.

### 6.2 `bga` = `ViewFrustum` - `updateChunkPositions` `(DD)V`

- **Obf/MCP:** `bga.a(DD)V` -> `func_178163_a` -> `updateChunkPositions` `[LOCAL]`.
- **Static shape:** 86 ins, 8 branches, 9 calls `[LOCAL]`.
- **What it does:** `[LOCAL]` triple loop over the entire render-chunk grid (`d * e * c` = 17x17x16 = 4,624 at render distance 8), allocates a `new BlockPos` per cell and compares it to the chunk's current position, repositioning when changed.
- **Cost drivers:** `[LOCAL]` 4,624 `BlockPos` allocations per camera chunk move, plus 4,624 equals checks. `[INFERRED]` at sprint speed with render distance 8 this is a per-frame garbage source.
- **Locals:** slots 0 `this`, 1-2 double camera x/z; loop locals 3+ ints `[LOCAL LVT]`.
- **Hook:** entry reads camera; exit reads how many chunks moved (not stored - count via breakpoint at `bht.a(cj)` calls). Good candidate for a Java patch that reuses `BlockPos` or compares ints.
- **Rust:** plausible as a small "reposition grid" routine returning an int array of moves. Effort S.

### 6.3 RenderGlobal culling

- `[LOCAL]` `setupTerrain` BFS: frustum test per neighbour plus `VisGraph` connectivity, only when the camera/render set is dirty.
- `[LOCAL]` `renderEntities`: `RenderManager.a(entity, frustum, dx, dy, dz)` range+frustum test per section entity.
- `[LOCAL]` `renderBlockLayer`: no frustum test; it consumes the already-culled `this.m` list.
- `[DOC]` OptiFine's "Fast Render"/"Render Regions" replace per-chunk visibility with region-level visibility (`research/25` §2.4; `research/26` §4). `[INFERRED]` the win is fewer frustum tests and a stabler draw order, not fewer draw calls.

---

## 7. Hook design summary

`[LOCAL]` symbols are exact; the `Data` column is what a JVMTI breakpoint can read from the frame or `this` at entry/exit.

| Site | Hook | Data at entry | Data at exit | Rust plausible |
|---|---|---|---|---|
| `ave.av()V` | breakpoint entry + before `Display.update` | `this.o` EntityRenderer, `this.g` RenderGlobal, Timer | frame time | no |
| `bfk.a(FJ)V` | breakpoint entry/exit | partialTicks, nanoTime | frame time | no |
| `bfk.a(IFJ)V` | breakpoint entry/exit; Profiler sections | pass, partialTicks; slot 8 frustum, 9 view entity | section timings | no |
| `bfr.a(Lpk;DLbia;IZ)V` | breakpoint entry/exit | slot 1 entity, 2-3 camX, 4 frustum, 5 pass | `this.m` visible list, `this.l` updates, `this.ac` | yes - visible set |
| `bfr.a(Lpk;Lbia;F)V` | breakpoint entry/exit | slot 1 entity, 2 frustum, 3 partialTicks | `this.S/R/T` counters | partial - sort/cull list |
| `bfr.a(Ladf;DILpk;)I` | breakpoint entry/exit | slot 1 layer, 2-3 camX, 4 pass | return drawn count | partial - order |
| `biu.a(Lpk;DDDFFZ)Z` | breakpoint entry | entity, pos, yaw, pitch; slot 11 renderer | return bool | no |
| `bjl.a(Lpr;DDDFF)V` | breakpoint entry | entity, pos, yaw, pitch | - | no |
| `bbj.a(FFFFFFLpk;)V` | breakpoint entry/exit | 6 pose floats + entity | 7 part rotation fields | yes - batched pose |
| `bct.a(F)V` | breakpoint entry | part, scale; fields `u` display list, `t` dirty | display list id | no |
| `bfn.a(F)V` / `bfn.a(Lpr;Lzx;Lbgr$b;)V` | breakpoint entry | partialTicks / entity, stack, transform | - | no |
| `bht.b(FFFLbhn;)V` | breakpoint entry/exit | slot 1-3 camera, 4 compile task; `this.f` pos, `this.d` world | compiled layers + vertex counts | yes - whole section |
| `bgd.a(Lalz;Lcj;Ladq;Lbfd;)Z` | sampling only | state, pos, cache, buffer | bool | only in mesher |
| `bgf.a(...)Z` | redirect around quad loop | model, state, pos, buffer, AO flag | bool | only in mesher |
| `bff.p(Lcj;)Lalz;` / `bff.b(Lcj;I)I` | redirect | pos | state / packed light | only in mesher |
| `adm.a(Lpk;Laug;)Ljava/util/List;` | breakpoint entry/exit | entity, AABB | returned list size | yes - whole query |
| `aug.a/b/c(Laug;D)D` | redirect | other box, delta | offset | yes - with 5.2 |
| `pk.K()V` | breakpoint entry/exit | entity (`this`) | pos, motion, AABB | partial - helpers |
| `adm.c(Lads;Lcj;)Z` | breakpoint entry/exit | sky type, pos | bool, queue length `this.H` | yes - light engine |
| `amy.d(III)V` | sampling | x, y, z | height map | yes - light engine |
| `bic.a(Laug;)Z` | redirect / batch | AABB | bool | yes - batch cull |
| `bga.a(DD)V` | breakpoint entry/exit | camera x/z | moves (count at `bht.a(cj)`) | yes - grid update |
| `bho.a(Lbht;)Z` | breakpoint entry | chunk | queue sizes | no - scheduler |

---

## 8. Ranked top 15 by expected win

Win scale: XL = likely the largest CPU reduction available, L = large, M = moderate, S = small. Effort: S = days, M = 1-2 weeks, L = multi-week. Lanes: **Java patch**, **Rust native**, **Off-thread**. Ranking weighs expected win against effort and how coarse the native boundary is.

| # | Site | Method | Win | Effort | Lane | Why it ranks here |
|---|---|---|---|---|---|---|
| 1 | `bht` RenderChunk | `rebuildChunk` `(FFFLbhn;)V` | XL | L | Rust native (section mesher) + existing off-thread | 4,096 block visits + per-face tessellation per rebuild; whole-section boundary is coarse and data-parallel. |
| 2 | `bgf` BlockModelRenderer | `renderModelAmbientOcclusionQuads` + `fillQuadBounds` + standard quads | XL | L | Rust native (inside #1) | The arithmetic core of #1: per-vertex state/light lookups and face culling; only viable as part of a native section mesher. |
| 3 | `bff` RegionRenderCache | `getBlockState` / `getCombinedLight` | L | M | Rust native (inside #1) | Padded SoA section cache is exactly Rust's shape; eliminates 8,000-entry Java arrays and virtual `ChunkCache` misses. |
| 4 | `bfr` RenderGlobal | `setupTerrain` `(Lpk;DLbia;IZ)V` | L | M | Java patch first, Rust visible-set second | BFS with per-node set copies and list rebuilds every camera move; the frustum test batch is trivially native. |
| 5 | `bfr` RenderGlobal | `renderEntities` `(Lpk;Lbia;F)V` | L | M | Java patch (+ Rust sort/cull helper) | Per-frame entity and block-entity walk; renderer lookup caching, distance culling and sorted visible list are proven wins (`[DOC]` Lunar). |
| 6 | `biu` RenderManager | `renderEntity` `(Lpk;DDDFFZ)Z` | M | S | Java patch | Class-to-renderer map lookup per entity per frame; cache it (`[DOC]` Lunar does). |
| 7 | `adm` World + `aug` + `pk` | `getCollidingBoundingBoxes` + `calculateX/Y/ZOffset` + `onUpdate` | L | M | Rust native query, Java tick shell | Per-entity-move block range scan + entity query + three swept-AABB passes; a whole-query native call is coarse enough. |
| 8 | `adm` World + `amy` Chunk | `checkLightFor` + `relightBlock` + `generateSkylightMap` | L | L | Rust native light engine, off-thread planned | 32,768-entry BFS queue, per-block relight, 65,536-position chunk init; owns chunk-load and explosion stalls. |
| 9 | `bjl` + `bbj` + `bct` | `doRender` + `setRotationAngles` + `ModelRenderer.render` | M | M | Java patch (armor cache, layer cull); Rust pose only if batched | Player-model stack: pose 604 ins, 7+ parts, extra armor model instances; display lists mean steady-state cost is GL/state, so native is limited. |
| 10 | `bln` RenderPlayer | `doRender` + armor layers + name tags | M | S | Java patch | Armor texture lookup per layer per player per frame; name-tag distance culling; `[DOC]` Lunar armor cache. |
| 11 | `bfn` ItemRenderer | `renderItemInFirstPerson` + `renderItem` | M | S | Java patch | Baked-model lookup per item per frame; hand path is 145 + 204 + 122 ins. Low risk, small win. |
| 12 | `bhc` TileEntityRendererDispatcher | `renderTileEntity` `(Lakw;DDDFI)V` | M | S | Java patch | Per block entity per frame with no distance cap in vanilla; distance cull + section batching (`[DOC]` Lunar Turbo Block Entities). |
| 13 | `bft`/`bmt`/`bfr` | `renderChunkLayer` + `drawArrays` + `renderBlockLayer` | M | M | Java patch (regions) or Rust ordering | Draw-submission overhead and state changes; region visibility removes per-chunk tests but not draws. |
| 14 | `bho` ChunkRenderDispatcher | `updateChunkLater` / `updateChunkNow` / `runChunkUploads` | M | S | Java patch | Submission throttle and duplicate merge improve 1% lows more than average FPS (`[DOC]` Lunar). |
| 15 | `bga` ViewFrustum | `updateChunkPositions` `(DD)V` | S/M | S | Java patch or Rust grid routine | 4,624 `BlockPos` allocations per camera chunk move; small but cheap to fix. |

**Not ranked, but keep as instrumentation anchors:** `ave.av` runGameLoop, `bfk.a(FJ)` updateCameraAndRender and `bfk.a(IFJ)` renderWorldPass. They are the correct places to bracket and attribute time (the `Profiler` sections are already there), not to optimise.

**Lane summary.**
- Rust native has a clear case at #1/#2/#3 (section mesher), #7 (collision query), #8 (light engine), and a narrow case at #4/#5 for visible-set computation.
- Java patch wins at #4-#6, #9-#14: renderer lookup caching, distance culling, armor/texture caches, chunk submission budget.
- Off-thread only makes sense for work with copy-on-write inputs and no GL: light propagation (#8), visible-set computation (#4), and the existing chunk builder (#1).
