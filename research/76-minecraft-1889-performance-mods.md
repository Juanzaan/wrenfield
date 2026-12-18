# 76 - Minecraft 1.8.9 performance mods: open-source technique harvest

Date: 2026-12-18. Worker: web/RE research subagent. Goal: find every open-source
1.8.9 performance improvement worth stealing, read the ones with source, and map each
technique onto our stack (JVMTI Rust agent + Java helper + Mixin-parity transformer).
Scratch: `%TEMP%\swarm\perfmods\`. Only this file was created.

**Tags.** `[LOCAL]` = read from an artifact on this machine (cloned source, this repo, or a
measured result already in the repo). `[WEB]` = found on the web/GitHub listing, not
verified in source here. `[INFERRED]` = reasoned consequence, not directly observed.
No in-game benchmark was run by this worker.

**Method.** GitHub/Modrinth/CurseForge search, then shallow clone of every repo with
public source into scratch, then branch checkout for 1.8.9 lines (`1.8.9`, `1.8`,
`legacy/1.8.9`). Source was read only; nothing was executed. License files were read from
each clone where present.

---

## 0. Headline

- 35 named artifacts surveyed; 22 repos cloned and read, 6 more are closed-source and
  described from their published behaviour only.
- The 1.8.9 ecosystem is real but fragmented: Sodium-class renderers exist as **Carbon**
  (Legacy Fabric), **Radium** (Legacy Fabric), **SaltLib** and the 1.8.9 **Nothirium**
  port; the Forge side is carried by **PolyPatcher/Patcher**, **Phosphor Legacy Forge**,
  **FoamFix**, **BetterFPS** and **EntityCulling**.
- Biggest transferable wins for us, in order: **FontRenderer string display-list cache**,
  **HUD FBO cache correctness/per-element caching**, **async voxel occlusion culling**,
  **Rust chunk-mesh build + per-pass VBO**, **section render cache**, **translucent sort
  off-thread**, **chunk-graph BFS culling**, and **BlockState/property memory packing**.
- The lighting rewrite (Phosphor) is architecturally excellent but our own native-bench
  says Rust light loses at the median (`0.72x` [LOCAL]). Do it as a Java transformer, not
  a JNI kernel, unless we move it off-thread.
- Nothing here is a special lane. Licenses are noted; ARR code is read for technique and
  reimplemented, never pasted.

---

## 1. Inventory

### 1.1 Forge 1.8.9

| Mod | Repo | License | What it optimizes | Key classes/methods | Measured claim |
|---|---|---|---|---|---|
| **BetterFPS** | https://github.com/Guichaguri/BetterFps (branch `1.8`) | LGPL-2.1 | Trig LUTs, fog, beacon tick, hopper tick, TNT cap, chunk tick radius, model-box culling | `math.RivensFullMath/RivensHalfMath/TaylorMath`, `clones.tileentity.BeaconLogic.update`, `HopperLogic.update`, `clones.client.EntityRenderLogic.setupFog`, `ModelBoxLogic.render`, `BetterFps.MAX_TNT_TICKS`, `isTickable` | No published FPS number. Math algorithms are unit-tested against `Math`; community reports are mixed and some say it lowers FPS [WEB] |
| **FoamFix** | https://github.com/asiekierka/FoamFix (branch `1.8.9`) | GPL-3.0 with classpath exception | Memory: BlockState property tables, model/quad dedup, `BlockPos` getters, registry bitsets, LaunchWrapper resource cache | `common.PropertyValueMapper`, `common.FoamyBlockState`, `client.Deduplicator`, `client.DeduplicatingStorageTrove`, `coremod.BlockPosPatch`, `FoamFixConfig` | Config text claims ~48 MB from dynamic registry scaling; dedup reports bytes via `FoamFixShared.ramSaved`; no public FPS number |
| **Phosphor Legacy Forge** | https://github.com/HowardZHY/Phosphor-Legacy-Forge (branch `1.8.9-Forge`) | GPL-3.0 | Lighting engine rewrite | `mod.world.lighting.LightingEngine`, `PooledLongQueue`, `WorldChunkSlice`, `LightingHooks`, `mixins.common.MixinChunk` | README has a benchmark image, no text number; claims "significant" CPU savings |
| **EntityCulling** | https://github.com/tr7zw/EntityCulling | tr7zw Protective License | Async line-of-sight culling of entities and block entities | `versionless.occlusionculling.OcclusionCullingInstance.isAABBVisible`, `CullTask.run`, `FastBrickedCache` | "Drastically improve frame rate depending on entity count"; no number |
| **PolyPatcher** (Patcher fork) | https://github.com/Polyfrost/PolyPatcher | CC BY-NC-SA 4.0 (LGPL portions) | HUD FBO, font display lists, particle/entity culling, VisGraph scan limit, model batch draw, compact sine LUT, memory leaks, tile-entity distance | `screen.render.caching.HUDCaching`, `hooks.FontRendererHook`, `util.world.render.culling.EntityCulling`, `mixins.performance.VisGraphMixin_LimitScan`, `ModelRendererMixin_BatchDrawing`, `MathHelperMixin_CompactLUT`, `ChunkMixin_Optimization` | No published number |
| **AI Improvements** | https://github.com/BuiltBrokenModding/AI-Improvements (branch `1.8.9`) | No license file in branch (ARR by default) | Mob AI look helper, `atan2` LUT | `ai.FixedEntityLookHelper.onUpdateLook`, `FastTrig.atan2` | No number |
| **Velox Caelo** | https://github.com/lineargraph/veloxcaelo | No license file (ARR by default) | Caches OptiFine CIT computation per `ItemStack` | `optifine.OptifineCustomItemCache`, `OptifineRegexCache` | No number; "especially noticeable with SkyBlock resource packs" [WEB] |
| **Stackie** | https://github.com/Lunatrius/Stackie | MIT | Merges dropped items and XP orbs to reduce entity count | `handler.StackingHandler.stackItems/stackExperience`, `StackingHandlerTick.tick` | Stacks items to 2048, XP to 1024 points |
| **FPS Reducer** | Closed source (CurseForge 280294) | ARR | Caps FPS when unfocused/idle, suppresses audio | n/a | Behaviour documented; no number |
| **Squidless** | https://github.com/hilburn/Squidless | Custom (CurseForge) | Stops squid spawning where they instantly despawn | `SquidHandler.squidSpawn`, `squidSpawnPack` | No number |
| **FastCraft** | Closed source; deobf project https://codeberg.org/quat/fastcraft-deobfuscation | ARR | Broad client/server chunk/light/gen optimizations | n/a | Author claims broad FPS/TPS/lag-spike wins; no reproducible number |
| **Chunk-Pregenerator** | Issue tracker https://github.com/TinyModularThings/Chunk-Pregenerator-Issue-Tracker | ARR | Pre-generates chunks asynchronously, retrogen, profiling | n/a | No number; closed source |
| **OptiFine** | https://optifine.net | ARR | Fast Render, Render Regions, Smart Animations, chunk loading modes, math | `Config.isFastRender`, `ofRenderRegions`, `SmartAnimations` | No verifiable number in this pass |

### 1.2 Legacy Fabric / Ornithe 1.8.9

| Mod | Repo | License | What it optimizes | Key classes/methods | Measured claim |
|---|---|---|---|---|---|
| **Carbon** (Sodium fork) | https://github.com/ChlorineMC/Carbon-Mod | LGPL-3.0 | Full chunk renderer, buffer arenas, graph culling, vertex formats, multidraw | `ChunkBuilder`, `ChunkGraphCuller.computeVisible`, `GlBufferArena`, `ChunkRenderList`, `HFPModelVertexType` | No number in the cloned README; upstream Sodium claims large FPS gains [WEB] |
| **Radium** (Sodium fork) | https://github.com/VexorMC/sodium | LGPL-3.0 [WEB] | Same family as Carbon | Not cloned (repo fetch failed) | No number |
| **SaltLib** | https://github.com/DeexCoding/SaltLib | zlib-style custom (`LICENSE.txt`) | Sodium-like chunk render path, buffer renderer | `Mixin.ChunkBuilderMixin`, `CustomBufferRenderer.InternalDraw`, `Mixin.ListedChunkRenderManagerMixin` | Author: "seems like only 10% with modern devices", more on Intel iGPU |
| **Nothirium 1.8.9 port** | https://github.com/my-life-is-bad/Nothirium-1.8.9-port | All Rights Reserved (port) | Chunk renderer: per-pass VBOs, section cache, threaded compile, translucent sort | `SectionRenderCache`, `RenderChunkTaskSortTranslucent`, `ChunkRendererDynamicVbo`, `RenderChunkDispatcher` | "Significantly improves chunk rendering performance" [WEB] |
| **Phosphor Legacy** | https://github.com/Grayray75/phosphor-legacy (branch `legacy/1.8.9`) | GPL-3.0 | Same lighting rewrite for Fabric 1.8.9 | `LightingEngine`, `PooledLongQueue`, `WorldChunkSlice` | Same as Forge port |
| **Legacy VanillaFix** | https://github.com/YetAnotherMcModder/Legacy-VanillaFix | MIT | Particle frustum culling, crash handling, dimension change | `particlecull.CullParticle.shouldRenderParticle`, `particlecull.mixins.ParticleManagerMixin`, `particlecull.mixins.WorldRendererMixin` | No number |
| **TotallyFine** | https://github.com/Coccocoahelper/TotallyFine | LGPL-3.0 | OptiFine-replacement details, particle culling | `utils.particleculling.ParticleCuller.shouldRender`, `mixin.particleculling.ParticleManagerMixin` | No number |
| **LegacyEnhance** | https://github.com/Hankung7183/LegacyEnhance | CC BY-NC-SA 4.0 | Patcher+Lithium+Krypton+EntityCulling port, batch model draw, display-name cache | `mixin.entityculling.*`, `mixin.krypton.*`, `utils.culling.tool.CullTask`, `mixin.batchdrawing.ModelPartMixin` | No number |
| **LegacyOptimize** | https://github.com/Coccocoahelper/LegacyOptimize | LGPL-3.0 | Lithium subset: data tracker lock, piston/redstone allocation, sine LUT, Direction | `mixin.lithium.entity.DataTrackerMixin`, `mixin.lithium.math.sine.MathHelperMixin`, `mixin.lithium.alloc.*` | No number |
| **legacy-krypton** | https://github.com/LooFifteen/legacy-krypton | LGPL-3.0 | Netty stack: native compression/encryption, varint decode, flush control | `network.ConfigurableAutoFlush`, `MinecraftCompressEncoder/Decoder`, `VarintByteDecoder`, `MinecraftCipherEncoder` | No number |
| **Mipmaplevel and Language Fix** | https://github.com/KingContaria/Mipmaplevel-and-Language-Fix | CC0 | Avoids a full resource reload for mipmap/language changes | `mixin.VideoOptionsScreenMixin`, `mixin.LanguageOptionsScreenMixin` | No number; "faster/instant" |
| **Alternate Current** | https://github.com/SpaceWalkerRS/alternate-current | MIT | Non-locational redstone dust updates | `alternate_current.core.*` | Server-side; no number |
| **Zirconium** | https://github.com/Eliotex/Zirconium | [WEB] no clone | Block-update handling / chunk save | n/a | "~50 times faster chunk saving in best cases" [WEB] |
| **BeniCaching** | https://github.com/beni2911/BeniCaching | Custom (NOASSERTION) | HUD FBO cache, 1-20 updates/s | `io.github.moulberry.hudcaching.HUDCaching.renderCachedHud` | No number |

### 1.3 Named but not transferable as 1.8.9 code

| Mod | Why it is here | Verdict |
|---|---|---|
| **Clumps** (https://github.com/jaredlll08/Clumps, MIT) | XP-orb merging; no 1.8.9 build (earliest 1.10.2) | Technique transfers; code does not |
| **FerriteCore** (https://github.com/malte0811/FerriteCore, MIT) | Memory dedup; no 1.8.9 build (1.16+) | Techniques transfer to 1.8.9 structures |
| **Lithium** (https://github.com/CaffeineMC/lithium, LGPL-3.0) | Game-logic optimizations; no 1.8.9 build | LegacyOptimize/PolyPatcher port pieces; use the mixin inventory as a checklist |
| **ModernFix** (https://github.com/embeddedt/ModernFix) | Bugfix/perf; 1.16+ only | Launch/memory ideas only; not a 1.8.9 port |
| **NotFine** (https://github.com/jss2a98aj/NotFine) | OptiFine alternative, 1.7.10 | 1.8.9 equivalent is TotallyFine |
| **FUS** | Searched as "FUS / Fully Updated Skia"; no 1.8.9 artifact found | Treat as unknown; font work is covered by PolyPatcher/EnhancedFontRenderer |
| **Celeritas / LegacySodium** | Celeritas is a Sodium fork; `refactorinqq/LegacySodium` is a Fabric example template, not a port | Only Carbon/SaltLib/Radium are real 1.8.9 Sodium-class code |

---

## 2. Technique dossiers

### 2.1 Chunk render pipeline (Sodium/Carbon, Nothirium, SaltLib)

**Algorithm.** Replace the vanilla `RenderGlobal` + per-chunk display lists with:

1. **Section snapshot** - clone a 16³ section (plus neighbours) into a cache so worker threads
   never touch live world data (`ClonedChunkSectionCache`).
2. **Async mesh build** - worker threads turn block states into compact vertices per render
   pass, with a bounded job queue.
3. **Upload** - main thread uploads finished meshes into large shared VBO arenas using
   sub-allocation, not one buffer per chunk.
4. **Visibility** - a BFS over a chunk graph with per-node face-visibility bits replaces the
   per-chunk frustum test.
5. **Draw** - iterate a flat render list and submit per pass; with multidraw, one call per pass.

**Excerpts [LOCAL].**

`Carbon/.../compile/ChunkBuilder.java` bounds the worker queue:

```java
private static final int TASK_QUEUE_LIMIT_PER_WORKER = 2;

public int getSchedulingBudget() {
    return Math.max(0, (this.limitThreads * TASK_QUEUE_LIMIT_PER_WORKER) - this.buildQueue.size());
}
```

`Carbon/.../gl/arena/GlBufferArena.java` is a best-fit sub-allocator over one big VBO:

```java
private GlBufferSegment allocReuse(int len) {
    GlBufferSegment bestSegment = null;
    for (GlBufferSegment segment : this.freeRegions) {
        if (segment.getLength() < len) continue;
        if (bestSegment == null || bestSegment.getLength() > segment.getLength())
            bestSegment = segment;
    }
    ...
}
```

`Carbon/.../format/hfp/HFPModelVertexType.java` compresses a chunk vertex to 20 bytes:

```java
GlVertexFormat.builder(ChunkMeshAttribute.class, 20)
    .addElement(POSITION, 0,  UNSIGNED_SHORT, 3, false)
    .addElement(COLOR,    8,  UNSIGNED_BYTE,  4, true)
    .addElement(TEXTURE,  12, UNSIGNED_SHORT, 2, false)
    .addElement(LIGHT,    16, UNSIGNED_SHORT, 2, true)
```

`Carbon/.../cull/graph/ChunkGraphCuller.computeVisible` walks only nodes whose face
bitmask says a neighbour is reachable:

```java
for (EnumFacing dir : DirectionUtil.ALL_DIRECTIONS) {
    if (useOcclusionCulling && (cullData & (1 << dir.ordinal())) == 0) continue;
    ChunkGraphNode adj = node.getConnectedNode(dir);
    if (adj != null && this.isWithinRenderDistance(adj))
        this.bfsEnqueue(node, adj, dir.getOpposite(), cullData);
}
```

`Nothirium/.../SectionRenderCache.java` pools neighbour-aware caches instead of allocating
per block lookup:

```java
private static final ArrayCache<IBlockState> BLOCK = new ArrayCache<>(18 * 18 * 18, IBlockState[]::new, null);
private static final IntArrayCache LIGHT = new IntArrayCache(18 * 18 * 18, -1);
private static final ArrayCache<BiomeGenBase> BIOME = new ArrayCache<>(48 * 48, BiomeGenBase[]::new, null);
```

`Nothirium/.../RenderChunkDispatcher.java` uses `availableProcessors() - 2` ForkJoin workers.
`Nothirium/.../opengl/DynamicVBO.java` is a sectorized persistent-mapped VBO with
`glNamedBufferSubData`/`glBufferSubData` uploads and per-segment free lists.

`Nothirium/.../RenderChunkTaskSortTranslucent.java` sorts translucent vertices off-thread:

```java
VertexSortUtil.sortVertexData(vertexData, vboPart.getCount(),
    DefaultVertexFormats.BLOCK.getNextOffset(), 4,
    renderChunk.getX() - camera.xCoord, ...);
taskDispatcher.runOnRenderThread(() -> { ... glBufferSubData ... });
```

**Why it wins.** One big VBO plus sub-allocation removes driver buffer churn; compact
vertices cut bandwidth; BFS culling removes whole sections before draw; sorting translucency
on a worker removes a main-thread hiccup.

**Lane.** Mesh build `(b)` Rust kernel (our `mesh` kernel already wins at one section:
1.25x at 8 sections [LOCAL]); section cache `(b)`; translucent sort `(b)`; BFS cull `(b)` or
`(c)`; VBO arena and draw submission stay Java `(a)` because GL is on the main thread.

### 2.2 Lighting engine (Phosphor)

**Algorithm.** Vanilla 1.8.9 propagates light with recursive/queue work that re-visits the
same block many times. Phosphor encodes a position in one `long`, keeps separate queues for
brightening and darkening at each light level, de-duplicates scheduling, processes from
light 15 down to 0, and defers all work until the region is queried.

**Excerpts [LOCAL].**

`LightingEngine.java` layout:

```java
//Layout of longs: [padding(4)] [y(8)] [x(26)] [z(26)]
private final PooledLongQueue[] queuedLightUpdates = new PooledLongQueue[EnumSkyBlock.values().length];
private final PooledLongQueue[] queuedDarkenings = new PooledLongQueue[MAX_LIGHT + 1];
private final PooledLongQueue[] queuedBrightenings = new PooledLongQueue[MAX_LIGHT + 1];
```

Propagation is staged: first collect initial brightenings/darkenings, then walk levels
15→0 processing darkening and brightening for that level:

```java
for (int curLight = MAX_LIGHT; curLight >= 0; --curLight) {
    this.queueIt = this.queuedDarkenings[curLight].iterator();
    while (this.nextItem()) { ... }
    this.queueIt = this.queuedBrightenings[curLight].iterator();
    while (this.nextItem()) { ... }
}
```

`PooledLongQueue.java` pools 1024-long segments (4096 cached) so the millions of queued
updates do not churn the GC:

```java
private static final int CACHED_QUEUE_SEGMENTS_COUNT = 1 << 12; // 4096
private static final int QUEUE_SEGMENT_SIZE = 1 << 10;          // 1024
```

`WorldChunkSlice.java` caches a 5x5 chunk neighbourhood so neighbour lookups do not hit the
chunk provider per block.

**Why it wins.** Fewer duplicate visits, no allocation per update, cache-friendly neighbour
reads, and work batched per tick instead of scattered through block updates.

**Lane.** `(a)` Java transformer first. Our `light` kernel measured **0.72x** through JNI at
8 volumes [LOCAL native-bench], so moving it native is a loss. `(c)` only if we later own an
off-thread light engine with a flat section array; then the algorithm (not the JNI call)
is the win.

### 2.3 Culling: entities, block entities, particles, chunk visibility

#### 2.3.1 Async voxel occlusion (EntityCulling)

**Algorithm.** For each entity AABB, ray-march a DDA grid from camera to the box's visible
corners. A 3-state cache (unknown / visible / hidden) per block position skips repeated
work. Runs on a worker thread; results are published as a boolean per entity. If any ray
reaches the target without hitting an opaque full cube, the entity is visible.

**Excerpt [LOCAL]** `OcclusionCullingInstance.stepRay`:

```java
for (; n > 1; n--) {
    int cVal = cache.getCacheValue(cameraPos, currentX, currentY, currentZ);
    if (cVal == 2 && !allowWallClipping) { ... return false; }
    if (cVal == 0) {
        if (!provider.prepareChunk(chunkX, chunkY, chunkZ)) return true;
        if (provider.isOpaqueFullCube(currentX, currentY, currentZ)) {
            if (!allowWallClipping) { cache.setLastHidden(); ... return false; }
        } else { allowWallClipping = false; cache.setLastVisible(); }
    }
    // advance along the axis with the smallest t_next
}
```

`FastBrickedCache` stores 2 bits per block in 8³ tiles, indexed by shifts:

```java
int tileIdx = (x >> 3) | ((y >> 3) << tileYShift) | ((z >> 3) << tileZShift);
int localIdx = (x & 7) | ((y & 7) << 3) | ((z & 7) << 6);
int idx = (tileIdx << 9) | localIdx;
```

**Lane.** `(c)` off-thread Rust is the natural home: a Rust worker owns the ray marching and
cache, reads chunk sections through a JNI snapshot, and writes one byte per entity back.
Pure `(b)` per-AABB JNI calls would cross too often; `(a)` Java is the fallback.

#### 2.3.2 GL occlusion queries (PolyPatcher)

**Algorithm.** Draw each entity's bounding box into the depth buffer with a `GL_SAMPLES_PASSED`
(or `GL_ANY_SAMPLES_PASSED`) query, then skip the real render when the sample count is zero.
Queries are spread over frames (`cullingInterval` 50/25/10 ms) so the result never stalls.

**Excerpt [LOCAL]** `EntityCulling.checkEntity`:

```java
int mode = SUPPORT_NEW_GL ? GL33.GL_ANY_SAMPLES_PASSED : GL15.GL_SAMPLES_PASSED;
GL15.glBeginQuery(mode, query.nextQuery);
drawSelectionBoundingBox(entity.getEntityBoundingBox()...);
GL15.glEndQuery(mode);
```

**Lane.** `(a)` Java transformer (GL calls must stay on the render thread). Keep the voxel
method for entities behind walls; GL queries are a different cost profile.

#### 2.3.3 VisGraph scan limit (PolyPatcher)

**Algorithm.** During chunk visibility computation, the flood fill can explore thousands of
inner blocks. Once the visible-face set has more than one entry, stop scanning; the answer
cannot get smaller.

**Excerpt [LOCAL]** `VisGraphMixin_LimitScan`:

```java
if (this.patcher$limitScan && set.size() > 1) {
    cir.setReturnValue(set);
}
```

**Lane.** `(a)` Java transformer. Small, safe, measurable in chunk-build time.

#### 2.3.4 Particle frustum culling (VanillaFix / TotallyFine / PolyPatcher)

**Algorithm.** Before rendering a particle, test its AABB against the camera frustum. The
1.8.9 particle loop otherwise builds vertex data for every live particle.

**Excerpt [LOCAL]** `Legacy-VanillaFix/.../CullParticle.java`:

```java
CameraView camera = ((ICameraView) MinecraftClient.getInstance().worldRenderer).getCamera();
if (camera != null) return camera.isBoxInFrustum(instance.getBoundingBox());
return false;
```

PolyPatcher goes further: it caches the cull result on the particle (`EntityFXExt` cull
state) when the particle ticks, so the render pass only reads a float.

**Lane.** `(a)` Java transformer. If particles are ever batched, `(b)` a Rust batch test over
flat AABBs is worthwhile; per-particle JNI is not.

#### 2.3.5 Tile-entity / entity distance

PolyPatcher `TileEntityMixin_RenderDistance` and Lunar's `tileEntities`/`entities` radius
(48 default) skip render work beyond a squared distance. Already known (research 26 #9/#16,
70 R7/R8). **Lane:** `(a)`.

### 2.4 Memory and allocation

#### 2.4.1 BlockState property packing (FoamFix)

**Algorithm.** Vanilla 1.8.9 stores each state's property combination as an `ImmutableMap`
and keeps a `Map<Map<IProperty,Comparable>, StateImplementation>` for `withProperty`.
FoamFix assigns each property a bit offset sized to its value count, so a state is one
`int`, and `withProperty` becomes mask/shift/or plus an array index.

**Excerpt [LOCAL]** `PropertyValueMapper.java`:

```java
public int generateValue(IBlockState state) {
    int bitPos = 0, value = 0;
    for (Entry e : entryList) {
        value |= e.get(state.getValue(e.property)) << bitPos;
        bitPos += e.bits;
    }
    stateMap[value] = state;
    return value;
}

public <T extends Comparable<T>, V extends T> IBlockState withProperty(int value, IProperty<T> property, V propertyValue) {
    int bitPos = entryPositionMap.get(property);
    ...
    value &= ~((e.bitSize - 1) << bitPos);
    value |= nv << bitPos;
    return stateMap[value];
}
```

**Lane.** `(a)` Java transformer (object layout is Java's).

#### 2.4.2 Model and quad deduplication (FoamFix, FerriteCore)

FoamFix walks the baked model graph and interns equal `ResourceLocation`, `TRSRTransformation`,
`ItemCameraTransforms`, `float[]`, `float[][]` and immutable collections using identity/equality
hash sets (`Deduplicator.deduplicateObject`, `DeduplicatingStorageTrove`). FerriteCore's
`summary.md` reports the same idea at scale on 1.16 packs: 100 MB captured `Optional`s,
~600 MB BlockState neighbour tables, ~170 MB property maps, 300-400 MB multipart predicates,
~300 MB `ModelResourceLocation` strings, ~200 MB multipart instances, ~200 MB blockstate
shape caches, ~150 MB baked-quad `int[]`, 10-15 MB `ThreadingDetector` [WEB]. Those numbers
are **not** 1.8.9 measurements; they are the shape of the win.

**Lane.** `(a)` Java transformer. Rust can hash candidate arrays, but the object graph lives
in Java; crossing per object would eat the win.

#### 2.4.3 BlockPos patch (FoamFix)

**Algorithm.** `BlockPos.MutableBlockPos` inherits `x/y/z` from `Vec3i` but 1.8.9 keeps
duplicated private fields and getters, which blocks inlining. FoamFix makes `Vec3i` fields
protected, deletes the mutable duplicates and rewrites field accesses to the superclass.

**Excerpt [LOCAL]** `BlockPosPatch.java`:

```java
mutableFieldSwaps.put("x", "x"); ...
mutableDeletedMethods.add("getX"); ...
mutableOwners.add("net/minecraft/util/math/BlockPos$MutableBlockPos");
...
mv.visitFieldInsn(opcode, "net/minecraft/util/math/Vec3i", dst, desc);
```

**Lane.** `(a)` Java transformer (our `MixinRule`/`MemberRule`/`MethodPatcher` can express
field-owner rewrites and method removal).

#### 2.4.4 Other allocation wins

- **DataTracker lock removal** (Lithium via LegacyOptimize): replace the `ReadWriteLock`
  with a no-op lock because 1.8.9 only touches the tracker on the main thread. Excerpt:
  `@Inject(method = "<init>", at = @At("RETURN")) this.lock = new NullReadWriteLock();` [LOCAL]
- **Enum values redirect** (Redirectionor): rewrite `Enum#values()` clones to static final
  arrays. Community report: 1-2 GB saved on a large pack [WEB].
- **`ResourceLocation` dedup** (PolyPatcher `ResourceLocation_Deduplicate`).
- **Registry availability bitsets** (FoamFix `dynamicRegistrySizeScaling`, ~48 MB claimed).
- **Model/multipart/quad dedup** (FerriteCore).

**Lane.** `(a)` for all; `(d)` for heap flags.

### 2.5 Ticking and scheduling

- **Beacon tick throttle** (BetterFPS): recompute beacon effects every 100 ticks and the
  beacon structure every 200, instead of every tick; client skips levels 2-4.
  Excerpt [LOCAL] `BeaconLogic.update`:
  ```java
  tickCount--;
  if (tickCount == 100) updateEffects(...);
  else if (tickCount <= 0) updateBeacon();
  ...
  tickCount = 200;
  ```
  Lane `(a)`.
- **Hopper tick** (BetterFPS): cache the inventory above and whether it is opaque for 120
  ticks; set a 2-tick transfer cooldown. Excerpt [LOCAL] `HopperLogic.update`:
  ```java
  this.setTransferCooldown(2); // Let the server breathe
  this.updateHopper();
  if (topBlockUpdate-- <= 0) { checkBlockOnTop(); topBlockUpdate = 120; }
  ```
  Lane `(a)`.
- **TNT cap** (BetterFPS): `MAX_TNT_TICKS = 100` per world tick.
- **Chunk tick radius** (BetterFPS): only tick the player's chunk (`dX == 0 && dY == 0`).
- **Sleeping block entities / hoppers / furnaces** (Lithium, via LegacyOptimize/LegacyEnhance):
  stop ticking a block entity that cannot change until something wakes it.
- **XP/item consolidation** (Clumps, Stackie): merge orbs and drops in a radius, then
  despawn the merged sources. Excerpt [LOCAL] `StackingHandler.stackItems`:
  ```java
  final int itemsIn = Math.min(maximumStackSize - itemStackL.getCount(), itemStackR.getCount());
  itemStackL.setCount(itemStackL.getCount() + itemsIn);
  itemStackR.setCount(itemStackR.getCount() - itemsIn);
  ```
  Lane `(a)` (server-side transform; client-side for visual stacking).

### 2.6 Math and micro-optimizations

- **Sine table** (BetterFPS `RivensFullMath`): 4096-entry float table with a 12-bit mask:
  ```java
  BF_sinFull[(int)(rad * BF_radToIndex) & BF_SIN_MASK]
  ```
  Taylor variants trade accuracy for multiplication. Lane `(a)`; in Rust, `f32::sin` is already fast, so only use a table for batch ring math.
- **CompactSineLUT** (Lithium, shipped in PolyPatcher and LegacyOptimize): shrink the
  65,536-entry vanilla table to a quarter-period table with index folding. Lane `(a)`.
- **`atan2` LUT** (AI Improvements `FastTrig`): 8-bit 2D table indexed by normalized
  quadrant coordinates. Lane `(a)`.
- **Squared distances and integer ring tests** (Lunar, Sodium, EntityCulling, Nothirium):
  no `sqrt` in hot paths. Lane `(a)` / `(b)` for Rust spatial code.

### 2.7 HUD, font and UI

#### 2.7.1 FontRenderer string display-list cache (PolyPatcher, Lunar)

**Algorithm.** Key a cache by `(text, colour, shadow)`. On a hit, bind the font texture and
replay one GL display list per texture pass. On a miss, tessellate the whole string inside
one `glBegin(GL_QUADS)` and compile it into a list. Bound the cache and delete evicted list
ids on the render thread.

**Excerpt [LOCAL]** `FontRendererHook`:

```java
final StringHash hash = new StringHash(text, red, green, blue, alpha, shadow);
final CachedString cachedString = PatcherConfig.cacheFontData ? this.enhancedFontRenderer.get(hash) : null;
if (cachedString != null) {
    GlStateManager.color(red, green, blue, alpha);
    GlStateManager.callList(cachedString.getListId());
    ...
}
...
GL11.glNewList(list, GL11.GL_COMPILE_AND_EXECUTE);
...
private void startDrawing() { if (!drawing) { drawing = true; GL11.glBegin(GL11.GL_QUADS); } }
```

`getStringWidth` uses a 5000-entry `HashMap<String,Integer>` that is cleared when full.
Lunar's version (research 70 R1) uses a 200-tick TTL, trims every 50 ticks, and a fastutil
map. **Lane:** `(a)` transformer; the Rust HUD gets the same idea as a glyph/string cache `(b)`.

#### 2.7.2 HUD framebuffer cache (PolyPatcher, BeniCaching, Lunar)

**Algorithm.** Render the HUD into an FBO, reuse it until dirty or a deadline, and blit it
as one textured quad. PolyPatcher composites with `GL_ONE, GL_ONE_MINUS_SRC_ALPHA` because
the FBO colour is already alpha-multiplied, captures vignette/helmet/portal/crosshair to draw
outside the cache, and restores the real bound framebuffer. BeniCaching makes the update rate
configurable 1-20/s.

**Excerpt [LOCAL]** `BeniCaching/HUDCaching.java`:

```java
GlStateManager.tryBlendFuncSeparate(GL11.GL_ONE, GL11.GL_ONE_MINUS_SRC_ALPHA, GL11.GL_ONE, GL11.GL_ONE_MINUS_SRC_ALPHA);
drawTexturedRect(0, 0, widthD, heightD, 0, 1, 1, 0, GL11.GL_NEAREST);
...
if ((framebuffer == null || dirty) && !Keyboard.isKeyDown(Keyboard.KEY_P)) { ... ingame.renderGameOverlay(partialTicks); ... }
```

**Lane.** Java helper (already exists in `OjbsHelper`) plus `(a)` for dirty flags. Already
covered in research 36/70/73; the remaining wins are correctness and per-element caches.

#### 2.7.3 Per-element measure cache and width memo

Already specified in research 73 §6.2. Lane `(a)`/helper.

#### 2.7.4 OptiFine CIT cache (Velox Caelo)

**Algorithm.** Cache `CustomItemProperties` per `(ItemStack identity, type)` with a
`WeakReference` key and a `ReferenceQueue`; clear on resource reload. Exact excerpt [LOCAL]:

```kotlin
class CacheKey(itemStack: ItemStack, val type: Int) {
    val hashCode = System.identityHashCode(itemStack) * 31 + type
    val ref = CacheKeyReference(this, itemStack)
}
```

**Lane.** `(a)` (needs OptiFine on the 1.8.9 side); `(d)` if we ever ship OptiFine options.

#### 2.7.5 Mipmap/language partial reload (MipmapFix)

Redirect the full `reloadResourcesConcurrently()` to re-apply only the baked model manager
for mipmap changes. **Lane:** `(a)`.

### 2.8 Networking (Krypton / legacy-krypton)

**Algorithm.** Replace vanilla Netty pieces with Velocity/Paper-proven ones: native zlib
compression and AES via `com.velocitypowered.natives`, a faster varint decoder, explicit
auto-flush control, and smarter packet splitting.

**Excerpts [LOCAL].** `LegacyEnhance/.../ClientConnectionMixin` swaps in native compression:

```java
VelocityCompressor compressor = Natives.compress.get().create(4);
MinecraftCompressEncoder encoder = new MinecraftCompressEncoder(compressionThreshold, compressor);
MinecraftCompressDecoder decoder = new MinecraftCompressDecoder(compressionThreshold, compressor);
channel.pipeline().addBefore("decoder", "decompress", decoder);
channel.pipeline().addBefore("encoder", "compress", encoder);
```

`legacy-krypton/.../VarintByteDecoder` and `VarIntUtil` decode varints from a `ByteBuf`
without allocating; `ConfigurableAutoFlush` lets the pipeline flush per tick instead of per
packet.

**Lane.** `(a)` pipeline transform + `(d)` JVM/Netty flags. **Not** `(b)` for compression:
our `deflate` kernel loses at the median (0.82x) [LOCAL]. Native compression is already C
zlib, so the win is the library, not our Rust.

### 2.9 World generation, pregen and spawn

- **Chunk-Pregenerator** (closed, ARR): async generation task list, configurable CPU budget,
  retrogen, profiling. The transferable idea is scheduling generation off the render thread
  with a bounded queue and progress callbacks. **Lane:** `(d)` launcher tool or `(c)` Rust
  off-thread coordinator; not `(a)` inside the client.
- **Zirconium** (Legacy Fabric, server): optimizes block-update handling on chunk save;
  reported ~50x faster in best cases [WEB]. **Lane:** `(a)` if we ever touch integrated
  server save.
- **Squidless**: deny squid spawns when no player is within 64 blocks and cap pack size at 2.
  Excerpt [LOCAL]:
  ```java
  if (event.world.getEntitiesWithinAABB(EntityPlayer.class, box.expand(64D, 64D, 64D)).size() == 0)
      event.setResult(Result.DENY);
  ...
  event.maxPackSize = 2;
  ```
  **Lane:** `(a)` server-side transform.

### 2.10 OptiFine alternatives

- **TotallyFine** (LGPL-3.0, Ornithe 1.8.9): particle culling, toggles for sky/clouds/stars/
  fog/vignette/text shadows/XP bar/hand item/armor/capes/ears/arms. Lane `(a)`.
- **NotFine** (1.7.10): extra video settings + leaf render modes; the ideas transfer but the
  code is a different version. Lane `(a)`.
- **Velox Caelo** (ARR): CIT cache. Lane `(a)`.
- **Argentum / Cera / Zirconium** (rdh/OneClient stack): Sodium-class renderer, OptiFine
  compatibility, chunk-save optimization. Only Zirconium was verified here [WEB].

---

## 3. Stack mapping

Lanes: **a** = Java mixin via our transformer; **b** = Rust native kernel via the agent
(JNI); **c** = off-thread Rust; **d** = launcher/JVM flags.

| Technique | Lane | Why | Kernel / measured support |
|---|---|---|---|
| FontRenderer string display-list cache | a | Bytecode rewrite of `renderStringAtPos`; GL lists stay in Java | Rust HUD glyph cache is separate (b) |
| HUD FBO cache + dirty + blend restore | helper/a | Already Java helper; correctness fix | n/a |
| Per-element measure/width cache | a/helper | Java-side object state | n/a |
| Async voxel occlusion culling | c | Long ray marches off the main thread; one byte result per entity | Rust ideal; no kernel yet |
| GL occlusion queries | a | Must issue GL on render thread | n/a |
| Particle frustum culling | a | Per-particle branch; JNI would cost more | Batch (b) only if particle SoA lands |
| Tile/entity render distance | a | Cheap Java branch | Already Lunar-known |
| VisGraph scan limit | a | One early return in a BFS | n/a |
| Chunk mesh build | b | Big pure loop over section data | `mesh` 1.25x at 8 sections [LOCAL] |
| Section render cache (18³) | b | Flat array gather, no objects | Rust shaped |
| Translucent vertex sort | b | Sort a large vertex buffer | Rust shaped; `transform` 3.7x [LOCAL] |
| Chunk-graph BFS culling | b/c | Graph traversal + plane tests | `frustum` only parity [LOCAL]; do it off-thread or in Rust for allocation-free |
| VBO arena / draw submission | a | GL on main thread | n/a |
| Light engine (Phosphor) | a | Native light loses at median | `light` 0.72x [LOCAL] |
| BlockState bit-packing | a | Java object layout | n/a |
| Model/quad dedup | a | Java object graph | n/a |
| BlockPos patch | a | Bytecode field-owner rewrite | n/a |
| DataTracker lock removal | a | Field replace | n/a |
| Enum values redirect | a | Bytecode rewrite across classes | n/a |
| Beacon/hopper tick throttle | a | Method replace | n/a |
| XP/item merging | a | Entity list transform | n/a |
| Krypton networking | a/d | Netty pipeline + JVM flags | `deflate` loses (0.82x) [LOCAL] |
| Mipmap partial reload | a | Redirect one call | n/a |
| CIT cache | a | Java map + weak refs | n/a |
| Squid spawn fix | a | Server spawn event | n/a |
| Chunk pregen | d/c | External tool or off-thread coordinator | n/a |

---

## 4. Cross-check against existing research

| Technique | Already in | Status | What this adds |
|---|---|---|---|
| HUD framebuffer cache | 36 §2, 70 R2, 73 | Known | PolyPatcher blend/restore and BeniCaching rate control |
| Font string cache | 70 R1, 73 §1.4 | Known | PolyPatcher width cache + one-begin string tessellation |
| Entity distance | 26 #9, 70 R7 | Known | Same |
| Tile-entity distance | 26 #16, 70 R8 | Known | PolyPatcher mixin |
| Lazy chunk loading | 26 #4, 70 R3 | Known | Same |
| Chunk update merge | 26 #5, 70 R4 | Known | Same |
| Render regions / Fast Render | 26 #1-2 | Known | OptiFine-owned; no OSS source |
| Lighting fast path | 26 #22, 70 R10/R11 | Partly | Phosphor's full algorithm and data structures |
| Turbo entity batching | 26 #11-13, 70 R12 | Known | Nothirium/Sodium per-pass VBO alternative |
| Particle dead-scan/physics | 26 #17-18 | Known | Frustum culling is a different win |
| FPS limits | 26 #25 | Known | FpsReducer behaviour |
| Fast trig | 70 C1, 73 | Known | BetterFPS/Rivens + CompactSineLUT + atan2 LUT |
| Squared distance | 70 C3 | Known | Same |
| Frustum ring test | 70 R21 | Known | Sodium graph BFS adds occlusion data |
| Chunk workers | 70 T1 | Known | Nothirium ForkJoin sizing and upload queue |
| PBO ring | 70 M5/T5 | Known | Same |
| PolyPatcher | 54 | Mentioned | Full performance mixin inventory |
| Sodium | 18 | Mentioned as reference | Carbon/SaltLib 1.8.9 source and concrete classes |
| Chunk section cache | 70 R11 | Partly | Nothirium 18³ pooled caches |
| Translucent sort | - | **New** | Off-thread vertex sort |
| Voxel occlusion culling | - | **New** | Full algorithm and cache layout |
| GL occlusion queries | - | **New** | PolyPatcher variant |
| VisGraph limit | - | **New** | One-line BFS cap |
| BlockState bit packing | - | **New** | FoamFix implementation |
| FerriteCore memory dedup | - | **New** | Full list with sizes |
| BetterFPS beacon/hopper | - | **New** | Tick throttling |
| DataTracker lock removal | - | **New** | Lithium port |
| CompactSineLUT | - | **New** | Lithium port |
| XP/item merging | - | **New** | Stackie/Clumps |
| Krypton networking | - | **New** | 1.8.9 port exists |
| CIT cache | - | **New** | Velox Caelo |
| Mipmap partial reload | - | **New** | MipmapFix |
| Squid spawn fix | - | **New** | Squidless |
| Enum redirect | - | **New** | Redirectionor |
| Zirconium block updates | - | **New** | Server chunk save |
| Chunk pregen | - | **New** | Closed behavior only |
| OptiFine alternatives | - | **New** | TotallyFine/NotFine/Velox |

---

## 5. Legality

- **Permissive (MIT/CC0/zlib):** Alternate Current, Stackie, Legacy-VanillaFix, MipmapFix,
  SaltLib, LegacySodium (template). Copying with attribution is clean; all are fine for a
  private build.
- **LGPL-3.0 / GPL-3.0:** Carbon, Phosphor, Phosphor Legacy, LegacyOptimize, TotallyFine,
  legacy-krypton, FoamFix (GPL-3 + classpath exception), BetterFPS (LGPL-2.1). For a private,
  non-distributed build there is no obligation. If we distribute, LGPL requires relinkable
  separation and GPL requires source. Prefer reimplementation over copying.
- **Non-commercial share-alike:** PolyPatcher, LegacyEnhance (CC BY-NC-SA 4.0). Private use
  is fine; distribution is restricted and share-alike. Read ideas, do not paste.
- **No-derivative / all rights reserved:** EntityCulling (protective license), Nothirium
  1.8.9 port (ARR), OptiFine, FastCraft, FPS Reducer, Chunk-Pregenerator, Squidless (custom),
  Velox Caelo and AI-Improvements (no license file = default ARR). **Do not copy code.**
  Reimplement the algorithm from observed behaviour or from the upstream permissive version
  (e.g. EntityCulling's algorithm originated in the older open code; treat the current file
  as reference only).
- **Practical rule for this repo:** private build, technique-level borrowing only; keep a
  per-file provenance note in the code when a technique comes from a specific mod. Never
  ship a copied GPL/ARR file inside `crates/` or `java/`.

---

## 6. Ranked master table

Impact/effort are for **our** client: impact H/M/L, effort S/M/L. Lane as in §3.

| # | Technique | Source | Impact | Effort | Lane |
|---:|---|---|:---:|:---:|:---:|
| 1 | FontRenderer string display-list + width cache | PolyPatcher, Lunar | H | M | a |
| 2 | HUD FBO correctness + per-element caches | PolyPatcher, BeniCaching, Lunar | H | M | a/helper |
| 3 | Async voxel occlusion culling | EntityCulling | H | M | c |
| 4 | Rust chunk mesh build | Nothirium, Carbon | H | L | b |
| 5 | Section render cache (18³ pooled) | Nothirium | M | M | b |
| 6 | Translucent vertex sort off-thread | Nothirium | M | S | b |
| 7 | Chunk-graph BFS culling | Carbon | H | M | b/c |
| 8 | Phosphor light engine | Phosphor | H | L | a |
| 9 | BlockState bit-packing + property map | FoamFix | M | M | a |
| 10 | Model/quad/MRL dedup | FoamFix, FerriteCore | M | M | a |
| 11 | Particle frustum culling | VanillaFix, TotallyFine, PolyPatcher | M | S | a |
| 12 | VisGraph scan limit | PolyPatcher | M | S | a |
| 13 | Tile/entity distance | Lunar, PolyPatcher | M | S | a |
| 14 | Beacon/hopper tick throttle | BetterFPS | L-M | S | a |
| 15 | XP/item merging | Stackie, Clumps | M | S | a |
| 16 | Krypton networking | legacy-krypton, LegacyEnhance | M | M | a/d |
| 17 | CompactSineLUT + fast trig | Lithium, BetterFPS, AI Improvements | L-M | S | a |
| 18 | DataTracker lock removal | Lithium/LegacyOptimize | L | S | a |
| 19 | Enum values redirect | Redirectionor | L-M | S-M | a |
| 20 | CIT cache | Velox Caelo | L | S | a |
| 21 | Mipmap partial reload | MipmapFix | L | S | a |
| 22 | FPS cap / idle reduction | FPS Reducer | L | S | d/a |
| 23 | Squid spawn fix | Squidless | L | S | a |
| 24 | Chunk pregenerator | Chunk-Pregenerator | M | L | d/c |
| 25 | GL occlusion queries | PolyPatcher | M | M | a |

---

## 7. Top 10

1. **FontRenderer display-list cache** - biggest repeat cost in every HUD/chat/sign frame;
   PolyPatcher and Lunar both ship it; bounded cache and resource-reload invalidation are
   the whole risk.
2. **HUD FBO correctness + per-element caches** - we already have the FBO; fix the blend
   (`ONE, ONE_MINUS_SRC_ALPHA`), restore the real framebuffer, drop the 12 `glGet*` per
   frame, cache widths and measured lines.
3. **Async voxel occlusion culling** - the one culling idea that removes whole entity and
   block-entity renders behind walls, and it is naturally a Rust worker.
4. **Rust chunk mesh build** - our mesh kernel already wins at one section; this is the
   largest CPU job in the world renderer.
5. **Section render cache** - pooled 18³ block/light arrays; removes per-block object
   chasing inside a mesh build.
6. **Translucent sort off-thread** - removes a main-thread spike on every rebuild.
7. **Chunk-graph BFS culling** - replaces per-chunk frustum tests with a face-aware walk;
   Rust can do it allocation-free.
8. **Phosphor light engine** - large algorithmic win, but implement as a Java transform
   because our native light kernel loses at the median.
9. **BlockState bit-packing + model dedup** - memory and cache locality; cheap to express
   as transformer rules.
10. **Particle frustum culling + VisGraph limit** - two small, safe transformer rules that
    remove obvious waste.

---

## 8. Evidence index and limits

**Cloned and read [LOCAL]** (`%TEMP%\swarm\perfmods\`): FoamFix (1.8.9), BetterFps (1.8),
Phosphor-Legacy-Forge (1.8.9-Forge), phosphor-legacy (legacy/1.8.9), EntityCulling (main,
versionless module), PolyPatcher (main), Nothirium (main), Carbon (master), SaltLib (1.8.9),
Legacy-VanillaFix (1.8.9), LegacyEnhance (main), LegacyOptimize (main), legacy-krypton
(main), TotallyFine (main), Velox Caelo (master), Stackie (master), BeniCaching (main),
MipmapFix (main), Alternate Current (main), Squidless (master), AI-Improvements (1.8.9),
LegacySodium (template only).

**Not cloned / closed source:** FPS Reducer, FastCraft, Chunk-Pregenerator, OptiFine,
NotFine, Radium, Celeritas, VanillaHUD, Zirconium, Argentum/Cera, FUS.

**Limits.**
- No in-game benchmark. All FPS claims are the mods' own or [INFERRED]; the only measured
  numbers quoted are from `tools/native-bench/RESULTS.md` [LOCAL].
- Several repos' default branches are not 1.8.9; I fetched the 1.8.9 branch where it exists
  (FoamFix, BetterFps, Phosphor, AI-Improvements) and read multiversion sources elsewhere.
- EntityCulling has no 1.8.9 source branch in the repo; the versionless occlusion code is
  what I read, and the 1.8.9 port's hooks are [WEB]/[INFERRED].
- Nothirium's 1.8.9 port is ARR; its code is quoted here as evidence of technique, not as
  something to copy.
- GitHub search API rate limits truncated some repo discovery; "FUS" and "Zirconium" were
  resolved by web search or left unresolved as noted.
- Licensing notes are engineering guidance, not legal advice.

---

Bench notes: 22 repos in scratch, 6 closed-source artifacts described from behaviour.
The three that matter tomorrow are the font cache, the occlusion worker and the Rust mesh
path - all three have a clear lane and a bounded first cut. absolute olliE.
