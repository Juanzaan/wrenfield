# 70 - Lunar performance optimizations, from readable source

Date: 2026-12-18. Worker: RE subagent. Goal: the exact list of performance work Lunar ships on 1.8.9, read out of source rather than jar strings, with a Rust-side opportunity for each and a delta against this repo.

**Sources.** `REV` = `%TEMP%\swarm\web\Lunar-Client-Reversal` (readable deobfuscated tree, MCP 1.8.9 + Lunar). `OURS` = this repo. Prior notes cited where a fact is jar-only: 25, 26, 36, 59. Fastutil/JOML/Caffeine usages are read from source. No benchmark was run.

**Tags.** `[LOCAL]` = read from an artifact on this machine. `[INFERRED]` = reasoned consequence, attribution or effect not directly proven. `[DOC]` = only known from a prior research note (class was not readable here). Paths are relative to `REV` unless prefixed `OURS/`.

**Attribution rule.** Classes under `com/moonsworth/...` and mixins are Lunar's. `net/minecraft/...` files are MCP 1.8.9 with Lunar patches; where a patch cannot be diffed against pristine MCP in this environment the claim is marked `[INFERRED]`.

---

## 0. Where the performance code lives

| Cluster | Path | What it is |
|---|---|---|
| Render core | `src/main/java/com/moonsworth/lunar/client/render/` | pipeline, turbo batching, shader keys, textures, JIT cache, particles |
| Math | `src/main/java/com/moonsworth/lunar/client/util/math/` | `FastMath`, rectangles, line math |
| Vanilla renderer | `src/main/java/net/minecraft/client/renderer/` | patched `RenderGlobal`, `EntityRenderer`, `RegionRenderCache`, `FontRenderer`, chunk pipeline |
| Legacy mixins | `src/reference/java/com/moonsworth/lunar/legacy/mixin/` | the actual injections: font cache, lighting, chunk, particles, render manager, OptiFine |
| Turbo engine | `src/reference/java/com/moonsworth/lunar/client/render/turbo/` | entity/block-entity batching, path search, section cache |
| Settings | `src/reference/java/com/moonsworth/lunar/client/config/PerformanceSettings.java` | every user-facing performance option and default |
| OptiFine bridge | `src/reference/java/com/moonsworth/lunar/v1_8/optifine/wrapper/` | reads/writes OptiFine config fields |

`PerformanceSettings` is the catalogue: 20 options, each wired to a subsystem. Its defaults are the effective Lunar defaults when the user has not overridden `performance.json`.

---

## 1. Render optimizations

### R1. String-level text cache built from GL display lists

- **Source:** `src/reference/java/com/moonsworth/lunar/legacy/mixin/FontRendererCacheMixin.java` (`@Mixin(FontRenderer.class)`), with `src/reference/java/com/moonsworth/lunar/client/render/font/TextRenderCache.java`, `CachedTextMesh.java`, `TextRenderPass.java`.
- **Method:** `renderStringAtPos(String, boolean, int)` overwrites the vanilla loop. Cache is consulted first:

```java
CachedTextMesh var4 = this.cache.method1(var1, var3, var2);
if (var4 != null) {
   var4.method3(this.currentTick);
   ...
   var4.method1();          // replay cached display lists
   this.posX = this.posX + var4.getWidth();
} else {
   ... // rebuild, one glNewList per texture batch
   int var3 = GL11.glGenLists(1);
   this.renderPasses.add(new TextRenderPass(var3, (ResourceLocationBridge)this.locationFontTexture));
   GL11.glNewList(var3, 4864); // GL_COMPILE
   wr.begin(7, DefaultVertexFormats.POSITION_TEX_COLOR);
   ...
   var4 = new CachedTextMesh(this.renderPasses, this.posX - this.startPosX, this.currentTick, var5);
   this.cache.put(new TextRenderCache.Data(var1, var3, var2), var4);
}
```

- **Constants:** cache key is `(text, color, shadow)` (`TextRenderCache.CacheKey.equals`); entries live **200 ticks** (`byte var1 = 10; long var2 = this.currentTick - 20 * var1;` in `tick()`), trimmed every **50 ticks**; cache map is `Object2ObjectOpenHashMap` (fastutil). `TextRenderPass` stores one display-list id plus the texture to bind before `glCallList`.
- **Why it wins:** repeated HUD/chat/scoreboard strings cost one `glCallList` per texture pass instead of re-tessellating every glyph.
- **Rust-side opportunity:** our HUD text is drawn by the Rust canvas, so a glyph raster cache + string layout cache belongs in Rust, not Java. `[LOCAL]` `OURS/crates/ojbs-hud/src/canvas.rs` `draw_text` calls `self.font.rasterize(ch, px)` for every glyph every frame; a `(char, px)` raster cache and a `(text, px, color)` layout cache would remove that. For in-game Java text, the helper keeps the display-list approach.

### R2. HUD framebuffer cache (20 Hz redraw, per-frame blit)

- **Source:** `src/reference/java/com/moonsworth/lunar/client/config/PerformanceSettings.java` field `field11`; mechanism documented in `research/36-lunar-batching-hud-caching-re.md` (jar-only classes `zukxqbcgtkwgft`, `tzrytpbucmgzuy`, `geafdzmxnvnvhk`).
- **Setting/excerpt:** `OptionFactory.method7("hudCaching").OOOIROIIOCOOHICRIRHHHRROHHHHIO(true)`; lang `"hudCachingDescription": "Caches the HUD to 20 frames per second ... Requires Fast Render to be OFF."`
- **Mechanism `[DOC]`:** HUD drawn into one FBO at display resolution, hard **50 ms** floor between redraws, dirty flag from an identity set of draw owners, then a single fullscreen blit per frame; blend state `SRC_ALPHA, ONE_MINUS_SRC_ALPHA`; ortho `(0, w, h, 0, 1000, 3000)` + `translate(0,0,-2000)`.
- **Our repo:** `[LOCAL]` `OURS/java/ojbs-helper/src/OjbsHelper.java` already implements it: `HUD_CACHE_THROTTLE_MILLIS = 50L` (line 215), `hudCacheDirty`, `hudFbo`, `hudFboSupported`, EXT FBO setup at lines 2636-2710, `setHudCacheEnabled/isHudCacheActive`.
- **Rust-side opportunity:** the Rust HUD is a software canvas into a layered window, so the equivalent is dirty-rectangle repaint plus a glyph/string cache (R1); we can beat the FBO approach because there is no GL round trip at all. Keep the Java FBO cache for the helper's in-game HUD.

### R3. Lazy chunk loading (budgeted chunk rebuild submissions)

- **Source:** `src/reference/java/com/moonsworth/lunar/legacy/mixin/RenderGlobalMixin3.java`; values from `PerformanceSettings.Type`.
- **Methods:** `lunar$beginLazyChunkLoading$v1_8`, `lunar$onUpdateRenderers$v1_8`, field `lunar$chunksToWait`.

```java
int var5 = var4.get();                 // PerformanceSettings.Type.getAmount()
if (var5 != 1) {
   if (this.lunar$chunksToWait <= 0) this.lunar$chunksToWait = var5;
   else { this.lunar$chunksToWait--; var3.cancel(); }   // skip this rebuild
}
```

- **Constants:** `NORMAL("offVanilla",1)`, `HIGHEST("highest",2)`, `HIGH("high",5)`, `MEDIUM("medium",10)` **(default)**, `LOW("low",15)`, `EXTREME_LOW("lowest",30)` ticks between chunk builds; `lunar$beginLazyChunkLoading` also collapses to 1 under `FlawlessFrames`.
- **Rust-side opportunity:** this is the world renderer's rebuild loop. A Rust agent only participates through bytecode transforms; per-chunk JNI calls would cost more than they save. Keep it Java in the helper.

### R4. Duplicate chunk-update merge

- **Source:** `[DOC]` `research/26-lunar-optimizations-map.md` §1 #5 (jar class `OPT/.../gyedhzcqogzood`, methods `lunar$mergeChunkUpdates`, `lunar$spareUpdates`). No readable source in `REV`.
- **Why it wins:** a set of dirty `RenderChunk`s keyed by identity so N block changes in one chunk produce one rebuild.

### R5. Sky render-distance override and VBO-path fix

- **Source:** `RenderGlobalMixin3.java`, methods `lunar$distanceOverride`, `lunar$fixVBO`.

```java
@Redirect(... target = "Lnet/minecraft/client/renderer/RenderGlobal;renderDistance:I" ...)
private int lunar$distanceOverride(RenderGlobal var1) { return 256; }   // sky dome fixed at 256

@Redirect(... target = "...RenderGlobal;vboEnabled:Z" ...)
private boolean lunar$fixVBO(RenderGlobal var1) { return false; }       // force the display-list sky path
```

- **Rust-side opportunity:** none; Java world renderer.

### R6. Flawless-frames mode (bypass rebuild/upload budgets for deterministic frames)

- **Source:** `RenderGlobalMixin3.lunar$rewindFlawlessChunk` (`FlawlessFrames.get() ? var1.updateChunkNow(var2) : ...`), `ChunkRenderDispatcherMixin.lunar$rewindFlawlessFrames` (`return flag4 ? Long.MAX_VALUE : number1;` for the upload time budget), `src/main/java/com/moonsworth/lunar/ichor/util/FlawlessFrames.java` (static boolean + consumer list).
- **Why:** replay export/screenshots need every chunk rebuilt before capture. Not an FPS optimization; it removes throttles on purpose.

### R7. Entity render distance

- **Source:** `PerformanceSettings.java`, `method2(BridgeExtension)` and `method3(BridgeExtension, double, double, double)`.

```java
double var2 = ThreadModuleDump63.method3().bridge$getRenderViewEntity().method13(var1);
float var4 = ((Integer)this.field12.get()).intValue();
return !(var2 > var4 * var4);        // squared distance, no sqrt
```

- **Constants:** `entities` default **48**, range **16..256**; players and `Bridge6_10` entities bypass the check.
- **Rust-side opportunity:** entity iteration is Java. If the agent ever receives the entity list, a Rust SoA index (positions, squared distances, sort) could cull faster; crossing cost is the blocker today.

### R8. Tile-entity distance with a cached position->distance map

- **Source:** `PerformanceSettings.java`, `method4(HitcolorExtension, Bridge3_23)`, `method6(EventClientTick)`, fields `field23` (`ConcurrentHashMap<HitcolorExtension, Double>`), `field24`.

```java
Double var4 = this.field23.computeIfAbsent(var1, var0 -> {
   Vector3iBridge var1x = var0.bridge$getBlockPos();
   return ThreadModuleDump63.method3().bridge$getRenderViewEntity().method15(x, y, z);
});
return !(var4 > var5 * var5);       // tileEntities default 48, 16..256
// method6: if (this.field24 > 15) { this.field23.clear(); this.field24 = 0; } this.field24++;
```

- **Why:** each block entity is distance-tested once per 16 ticks instead of once per frame.

### R9. Player renderer cache (skip class->renderer map lookup)

- **Source:** `src/reference/java/com/moonsworth/lunar/legacy/mixin/RenderManagerFreelookMixin.java`, `lunar$getEntityClassRenderObject$v1_8`.

```java
Click4 var4 = var3.lunar$getCache();
if (var1 instanceof AbstractClientPlayer var5) {
   String var7 = var5.getSkinType();
   if (var7 == null) var6.method2(this.playerRenderer);
   else if (!var7.equals(var6.skinType)) { var6.skinType = var7; ... }   // invalidate on skin type
   var2.setReturnValue((Render)var6.method1());
}
```

- **Why:** avoids `getEntityClassRenderObject(Class)` and `skinMap` lookups for every player every frame.
- **Rust-side opportunity:** no; renderer registry is Java.

### R10. Client lighting fast path

- **Source:** `src/reference/java/com/moonsworth/lunar/legacy/mixin/ChunkLightingMixin.java` (`@Mixin(Chunk.class)`), methods `lunar$recheckGaps$lightingMod`, `lunar$checkSkylightNeighborHeight`, `lunar$updateSkylightNeighborHeight`, `lunar$enqueueRelightChecks`, `lunar$skipLightUpdates`, `lunar$setBlockState$lightCheck1/2`.

```java
@Inject(method = "checkSkylightNeighborHeight", at = @At("HEAD"), cancellable = true)
private void lunar$checkSkylightNeighborHeight(int x, int y, int z, CallbackInfo cb) {
   if (this.world.isRemote && Ref.method4().method40().method56().method13()) cb.cancel();
}
// setBlockState: return flag1 || this.world.isRemote && <lighting mod on>;
// relightBlock: skip when the lighting mod is on
```

- **Why:** skips client-side skylight recalculation and relight queues when the "lighting" feature is enabled. Server light data is authoritative in multiplayer.
- **Rust-side opportunity:** if we ever replace the Java light engine, Rust with a flat 16³ section array (SoA) and off-thread propagation would be a major win. Today: Java helper only.

### R11. Per-section block-state and combined-light cache

- **Source:** `src/main/java/net/minecraft/client/renderer/RegionRenderCache.java`; guard in `src/main/java/com/moonsworth/lunar/client/mixin/RegionRenderCacheMixin.java`.

```java
int i = 8000;
this.combinedLights = new int[8000];
Arrays.fill(this.combinedLights, -1);
this.blockStates = new IBlockState[8000];
...
public int getCombinedLight(BlockPos pos, int lightValue) {
   int i = this.getPositionIndex(pos); int j = this.combinedLights[i];
   if (j == -1) { j = super.getCombinedLight(pos, lightValue); this.combinedLights[i] = j; }
   return j;
}
```

- **Attribution:** the `combinedLights` memo is `[INFERRED]` Lunar-side (vanilla 1.8.9 `RegionRenderCache` caches block states; the light memo appears in this patched tree). The AIOOB guard is clearly Lunar: `if (this.blockStates.length <= number3 || number3 < 0) callbackinforeturnable2.setReturnValue(DEFAULT_STATE);`
- **Rust-side opportunity:** if we take chunk meshing, a Rust section cache with `[u16 block_state; u8 sky; u8 block]` SoA and padded 18³ neighborhood is a direct beat.

### R12. Turbo entity / block-entity batching

- **Source:** `src/reference/java/com/moonsworth/lunar/client/render/turbo/TurboEntityManager.java` (544 lines), `TurboSectionCache.java`, `TurboBatchCollector.java`, `RenderGroup.java`, `RenderGroupRegistry.java`, `TransparencyLayerMap.java`; settings in `PerformanceSettings`.
- **Visibility test** (`TurboSectionCache.method4`):

```java
if (var2.method2() - var3 <= 20) return false;          // 20-tick grace after last change
int var4 = var2.bridge$canTurbo();
float var5 = var2.bridge$minimumTurboDistance();
if (var5 > 0.0F && var2.method13(camera) <= var5) return false;
... // water/fog checks, then
if (!var2.bridge$shouldRender(camX, camY, camZ)) { ... return false; }
```

- **Batch flush** (`TurboBatchCollector.method7`): per collected `RenderLayer`, pushes the pose, multiplies the model-view, then submits one grouped draw per layer through `PathSearchContext.method5(...)`; pops the pose after the flush.
- **State grouping** (`RenderGroup.method3`): tracks the previous layer per transparency mode and counts pair transitions `merge(Pair.of(prev, current), 1, Integer::sum)`; `RenderGroupRegistry` keeps layers in `LinkedHashSet` per `TransparencyMode` so same-state draws are contiguous.
- **Constants:** `turboEntityMode` default true, `turboEntityRate` default **2** (range 2..20), `turboBlockEntityMode` true, `turboBlockEntityRate` 2 (2..20), `turboBlockEntityFar` off.
- **Rust-side opportunity:** batching/sorting is exactly Rust's shape (SoA arrays of layer keys and distances, `sort_unstable_by_key`, SIMD matrix transforms). If the agent owns vertex production later, Rust should build and sort batches and hand Java a handful of big buffers; Java keeps only GL submission.

### R13. Transparency/state sorting

- **Source:** `RenderGroup`, `TransparencyLayerMap extends EnumMap<TransparencyMode, Object2IntMap<Pair<RenderLayerBridge, RenderLayerBridge>>>`, `RenderGroupRegistry.method3()`.
- **Why:** minimizes GL state changes by grouping render layers per transparency mode and learning which layer transitions actually occur (the pair histogram).

### R14. Staged render submission (opaque/translucent queues)

- **Source:** `src/reference/java/com/moonsworth/lunar/client/render/pipeline/RenderSubmissionManager.java`; `RenderStage` enum.

```java
private RenderStage field1 = RenderStage.POST_RENDER;
public void method3(RenderStage stage) {
   ... if (stage == RenderStage.RENDERING_OPAQUE) method4();
   else if (stage == RenderStage.RENDERING_TRANSLUCENT) method5();
   else if (stage == RenderStage.COLLECTING) { field2.clear(); field3.clear(); }
}
```

- **Stages:** `COLLECTING -> RENDERING_OPAQUE -> RENDERING_TRANSLUCENT -> POST_RENDER`. Draws are recorded during collection and executed in one pass per stage, so pipelines cannot interleave state mid-collection.
- **Rust-side opportunity:** a Rust command buffer (enum commands in a `Vec`) is a natural fit; Java helper would replay.

### R15. Particle spawn batching, style jitter, and per-particle events

- **Source:** `src/reference/java/com/moonsworth/lunar/legacy/mixin/EffectRendererParticleChangerMixin.java` and `EffectRendererMixin2.java`.
- **Spawn:**

```java
ParticleStyle style = ...method7(particleType);
int count = style.getParticleCount(ThreadLocalRandom.current());
if (count == 0) return;                       // style can suppress the particle
if (count == 1) { operation.call(...); return; }
for (int i = 0; i < count; i++) { ... jitter positions ... addEffect(created); }
```

- **Render hook:** `EventRenderParticle` is constructed per particle (`LunarEventBus.method29().method12(EventRenderParticle.class, () -> new EventRenderParticle(...))`) and can cancel the draw. This is a feature hook, but it is per-particle work: a cost we should not copy blindly.
- **Particle physics:** `PerformanceSettings.field14` `particlePhysics` default **false**; when off the jar mixin skips collision checks `[DOC]` 26 #17. Dead-particle scan limit `[DOC]` 26 #18.
- **Rust-side opportunity:** particle SoA (pos, vel, age, type) and a culled draw list in Rust would beat the per-object Java path; our agent does not own particles today.

### R16. Texture pipeline: JIT asset cache, persistent textures, opaque fix, animation strips

- **Source:** `src/main/java/com/moonsworth/lunar/client/render/jit/JitCacheSettings.java`, `JitPaths.java`, `JitAssetKey.java`; `client/render/texture/{AnimatedTexture,PersistentTextureImpl,OpaqueTextureFix,TextureProcessor}.java`; `src/reference/java/com/moonsworth/lunar/client/render/texture/{DownloadedImageCache,HeadTextureCache,GifTexture,ChromaTexture}.java`.
- **Constants:** `JitCacheSettings.method1()` returns `new JitCacheSettings(Duration.ofSeconds(5L), Duration.ofSeconds(30L), 536870912L)` -> two TTL tiers and a **512 MiB** cache budget. `JitPaths` uses domain `"lunar-jit"` for lazily generated textures.
- **Opaque fix:** `OpaqueTextureFix.method2` ORs `0xFF000000` into every pixel of a known-opaque block sprite whose alpha was `< 200`, so it can take the opaque upload/blend path.
- **Our repo:** `[LOCAL]` `OURS/crates/ojbs-render/src/texture.rs` parses `.mcmeta` (`frametime`, `width`, `height`) and slices animation strips; `atlas.rs` is a deterministic shelf-packed RGBA atlas (`DEFAULT_MAX_SIZE = 2048`, `DEFAULT_PADDING = 2`, half-texel UV inset).
- **Rust-side opportunity:** we already own this in Rust and can beat Lunar: SIMD alpha tests, mipmap generation, parallel decode (`rayon` when the workspace adds it), byte-budget LRU.

### R17. Shader key pipeline

- **Source:** `src/main/java/com/moonsworth/lunar/client/render/shader/{ShaderKey,ShaderKeyFactory,ShaderSource,ShaderResource,GlslBuiltin}.java`; OptiFine shader bridges under `com/moonsworth/lunar/bridge/optifine/` (`ShaderProgramBridge`, `ShaderBridge`, `ShaderManagerBridge`, `ShaderUniformsSetter`).
- **What it does:** keys shader programs by the state they were compiled for and caches the compiled resource, instead of recompiling per draw. This is the modern Lunar shader path layered over OptiFine's `ShaderGroup`.
- **Rust-side opportunity:** shader compilation/reflection is Java-side. Rust can own SPIR-V translation later; not in scope for 1.8.9 GL fixed-function.

### R18. Entity-outline second pass with a reused framebuffer

- **Source:** `RenderGlobalMixin2.java`, `lunar$customEntityRendering`, `bridge$makeEntityOutlineShader`, `bridge$renderEntityOutlineFramebuffer`.
- **What it does:** renders only glowing entities into an outline FBO (depth func `519`/`515`), then composites. Cost is bounded to frames with glowing entities (`lunar$entityOutlinesRendered`), and the framebuffer/shader are created once and resized only on dimension change.

### R19. Entity renderer chunk-loading constant

- **Source:** `src/main/java/com/moonsworth/lunar/legacy/mixin/EntityRendererFasterLoadingMixin.java`.

```java
@ModifyConstant(method = "loadAllVisibleChunks$v1_8", constant = @Constant(intValue = 100))
private int lunar$flawless$fasterLoading(int value) { return 1; }
```

- **Effect `[INFERRED]`:** replaces a per-frame cap of 100 with 1 in the visible-chunk loading loop, i.e. the loop's chunk batch is reduced. The exact loop semantics need a live MCP diff; the mixin name and constant are `[LOCAL]`.

### R20. World border

- **Source:** `src/main/java/net/minecraft/client/renderer/RenderGlobal.java:1679 renderWorldBorder` (vanilla shape), wrapper `src/main/java/com/moonsworth/lunar/legacy/wrapper/LegacyWorldBorder.java`.
- **Finding:** no Lunar fast path or cached border mesh was found in readable source; only the bridge wrapper. Vanilla rebuilds four border quads per frame. `[INFERRED]` this is a gap Lunar leaves open, and one we could beat with a cached border VBO.

### R21. Frustum / view-distance math

- **Source:** `RenderGlobalMixin.java` `bridge$isInViewDistance`, `bridge$isBlockVisible`; `FrustumMixin.java` (bridge only).

```java
int var3 = this.renderDistanceChunks - 3;
int var4 = Math.max(0, Math.abs(var2.x - var1.x) - 1);
int var5 = Math.max(0, Math.abs(var2.z - var1.z) - 1);
long var6 = Math.max(0, Math.max(var4, var5) - 1);
long var8 = Math.min(var4, var5);
long var10 = var8 * var8 + var6 * var6;
return var10 < (long)var3 * var3;      // integer ring test, no sqrt
```

- **Also:** `bridge$isBlockVisible` uses `Frustum.isBoxInFrustum` directly for 1x1 block boxes instead of allocating an `AxisAlignedBB`.
- **Rust-side opportunity:** if we do visibility in Rust, integer ring tests + SIMD plane tests are ideal. In Java, keep the allocation-free form.

---

## 2. Memory optimizations

| # | Item | Source / constant | Rust-side opportunity |
|---|---|---|---|
| M1 | JIT texture cache budget | `JitCacheSettings.method1()`: TTL **5 s** / **30 s**, max **536 870 912 B** (512 MiB) `[LOCAL]` | Rust LRU keyed by `(ResourceLocation, variant)` with byte accounting; we own texture decode |
| M2 | LRU caches | `ichor/util/LruCache.java` extends `LinkedHashMap`, `removeEldestEntry` at capacity; font cache trims every 50 ticks `[LOCAL]` | `lru` crate or hand-rolled slab; no GC pressure |
| M3 | Cached values view | `client/util/collection/CachedValuesMap.java`: caches `values()` as an unmodifiable list, invalidation on put/remove `[LOCAL]` | Rust iterators make this free |
| M4 | Primitive collections | fastutil across the tree: `Object2ObjectOpenHashMap` (text cache), `Int2ObjectOpenHashMap` (path nodes), `Object2IntOpenHashMap` (render groups), `Long2ObjectOpenHashMap` (ground path), `Long2ObjectAVLTreeMap` (block entities), `IntArrayList` (FPS samples) `[LOCAL]` | Rust `HashMap`/`BTreeMap`/`Vec` are already value-type; no boxing |
| M5 | Persistent pixel buffer pools | `replay/render/PersistentPixelBufferPool.java`: **5**-deep PBO ring (`ArrayBlockingQueue<>(5)`, GL fence sync), `QueuedFrameBufferPool` 5 in-flight, `FrameBufferPool` interface `[LOCAL]` | A Rust-side GPU readback pool is out of scope today; if we add one, use a fixed ring with `wgpu`-style fences |
| M6 | Texture residency accounting | `AsyncResourceManager`: budgets **33 554 432 B** (32 MiB) low quality, **268 435 456 B** (256 MiB) full quality, **64 MiB** staging buffer check, `WeakHashMap` per resource `[LOCAL]` | Rust `Arc` + weak refs + byte counters |
| M7 | Heap occupancy tuning | `PerformanceSettings`: when `memorySavings` is on it calls `HotSpotDiagnosticMXBean.setVMOption("MinHeapFreeRatio","30")` / `"MaxHeapFreeRatio","40"` (off: 40/70) `[LOCAL]` | Not Rust; launcher-side JVM flags could do the same without runtime MXBean calls |
| M18 | Integer cache | `net/minecraft/util/IntegerCache.java`: 65 535 boxed Integers `[LOCAL]` (vanilla 1.8.9) | Irrelevant in Rust |
| M9 | Section cache arrays | `RegionRenderCache`: 8 000 `int` lights + 8 000 state refs per builder `[LOCAL]` | Rust: 8 000 * (4+8) bytes; SoA and stack/pool allocation |
| M10 | Growable float arrays | `client/render/pipeline/FloatArrayBuilder.ensureCapacity`: doubles capacity, `System.arraycopy` `[LOCAL]` | Rust `Vec::reserve` already amortized |

---

## 3. CPU / math optimizations

### C1. `FastMath` table trig

- **Source:** `src/main/java/com/moonsworth/lunar/client/util/math/FastMath.java`.
- **Constants / code:**

```java
private static final int field1 = 8192;      // table entries
private static final int field2 = 16384;     // half-period index
private static final double[] field4 = new double[8192];
public static double sin(double v) { return method1(v - (Math.PI / 2)); }
public static double method1(double v) {
   int i = (int)(v / (Math.PI * 2) % 1.0 * 16384.0);
   if (i < 0) i += 16384;
   return i >= 8192 ? -field4[i - 8192] : field4[i];
}
static { for (int i = 0; i < 8192; i++) field4[i] = Math.cos(i / 8192.0F * Math.PI); }
```

- **Used at `[LOCAL]`:** minimap rotation (`MinimapMod.java:828-829`), waypoints (`Waypoints.java:506-509,545`), world-render ring math (`WorldRenderUtils.java:762,842-845`).
- **Rust-side opportunity:** Rust's `f32::sin` is already fast; for minimap/waypoint ring generation a `[f32; 8192]` table or `std::simd` is a one-evening win, and no shared mutable state is needed.

### C2. Vanilla trig table as the baseline

- `net/minecraft/util/MathHelper.java`: `SIN_TABLE[65536]`, `sin = SIN_TABLE[(int)(v * 10430.378F) & 65535]`, `cos` with `+16384.0F` `[LOCAL]`. Lunar did not replace it in the readable tree; its `FastMath` is for Lunar-side code. A Rust client should use one table for both.

### C3. Squared-distance everywhere

- `PerformanceSettings.method2/method3/method4`, `RenderGlobalMixin.bridge$isInViewDistance`, `TurboSectionCache.method4` all compare squared distances against squared radii. No `sqrt` in hot paths `[LOCAL]`.
- **Rust:** trivial, and SIMD-friendly with `f32x8` dot products.

### C4. Turbo visibility grace period

- `TurboSectionCache`: `if (entity.method2() - lastChange <= 20) return false;` -> an entity that just changed is not re-batched for **20 ticks**; plus a minimum turbo distance and a fog-distance reject `[LOCAL]`.
- **Why:** bounds rebuild churn; the rate cap (`turboEntityRate` 2..20) bounds it again.

### C5. Event-bus overhead

- **Source:** `src/main/java/com/moonsworth/lunar/client/event/` (`ClientEventBus` referenced from mixins via `ClientEventBus.method29().method12(Class, Supplier)`).
- **Design `[LOCAL]`:** event objects are created through a supplier, so allocation only happens when a listener for that class exists. In `EffectRendererParticleChangerMixin` the supplier still runs per particle when a listener is registered, which is per-object cost in a hot loop.
- **Rust-side opportunity:** our agent should dispatch by numeric event id into a static listener table (no per-object allocation, no map lookup per event). We can beat this in `OURS/crates/ojbs-agent`.

### C6. Small caches and fast paths (jar-only corroborated)

- `[DOC]` 26: `TextFormatting` fast path (`@Overwrite`), sign text cache, armor texture cache, player chunk/active chunk set cache, `System.gc` suppression on world load. These are `[DOC]` only; no readable source in `REV`.

### C7. Render caches in the UI pipeline

- `client/render/pipeline/RenderCache.java` holds `cachedWidth = -1`, `cachedState`, `cachedText`; `SkinRenderCache` adds `skinType`. Used by HUD elements to skip re-measuring text when the inputs are unchanged `[LOCAL]`.
- **Rust:** the HUD canvas can do the same with a `(text, px) -> width` memo.

---

## 4. Threading

| # | Mechanism | Source / evidence | Notes |
|---|---|---|---|
| T1 | Chunk build workers | `net/minecraft/client/renderer/chunk/ChunkRenderDispatcher.java`: **2** `ChunkRenderWorker` threads (`threadFactory` name `"Chunk Batcher %d"`, daemon), plus the main-thread `renderWorker`; `queueChunkUpdates` bounded at **100**; **5** free `RegionRenderCacheBuilder`s `[LOCAL]` | Bounded queues + daemon workers; uploads run on the main thread via `runChunkUploads` |
| T2 | Async resource pool | `client/util/concurrent/AsyncResource.java`: `Executors.newFixedThreadPool(n, "lunar-async-resource")`; n = **6** (>=16 CPUs), **4** (>=8), **3** (>4), **2** (<=4) `[LOCAL]` | Used for texture decode/upload prep |
| T3 | Async cache loader | `client/util/concurrent/AsyncCacheLoader.java` extends `Thread` (daemon), Caffeine caches, a `ConcurrentHashSet` of pending keys and an `ArrayDeque` of work, optional executor | Producer/consumer with a bounded map |
| T4 | Threaded present / pipelining | `PerformanceSettings` `decoupledPresent` ("Fast Present", default true), `betterPipelining` ("Better Pipelining", true, "Improves CPU-GPU concurrency"); `ThreadedPresentSupport` records capability `[LOCAL]` | Present thread decoupled from render thread |
| T5 | Async GPU readback | `PersistentPixelBufferPool`: PBO ring + `GlFenceSyncBridge` (`glFenceSync`/wait) so the CPU does not stall on `glGetTexImage` `[LOCAL]` | Replay/export only |
| T6 | Async texture loading | `bridge/AsyncTextureBridge.java`, `ThreadDownloadImageData` patches `[LOCAL]` names | Skin/cape downloads |
| T7 | Safe publication patterns | `RenderSubmissionManager` stage lists are only touched on the render thread; `TurboSectionCache` uses `WeakHashMap` (render thread); `AsyncResourceManager` tick-driven; `PerformanceSettings.field23` is a `ConcurrentHashMap`; `AsyncCacheLoader` methods are `synchronized` `[LOCAL]` | No lock-free trickery; publication is via thread confinement or concurrent maps |

**Rust-side opportunity:** the agent's native side should own any bulk parallelism (`std::thread`, scoped threads, `rayon` when added) for mesh building, sorting and texture decode, and keep JNI crossings coarse-grained: one call per batch, not per entity.

---

## 5. OptiFine interactions

Lunar bundles OptiFine and mirrors its config fields. Read from `src/reference/java/com/moonsworth/lunar/v1_8/optifine/wrapper/Wrapper22.java` and `.../client/driver/core/Fishing.java`.

### O1. Fast Render toggle (with AA conflict handling)

- `Wrapper22.setFastRender(boolean)` -> `Config.gameSettings.ofFastRender = var1;` `[LOCAL]`
- `Fishing.method12()` applies it deferred:

```java
if (var6.hasAntiAliasing() && var7 == 0) { var6.setAntialiasingLevel(0); ... }
else if (!var6.hasFastRender() && var7 > 0) { var6.setAntialiasingLevel(var7); ... }
if (var6.hasFastRender() && !field2) { var6.setFastRender(false); ... }
else if (!var6.hasFastRender() && field2) { var6.setFastRender(true); ... }
if (var5) var0.bridge$getGameRenderer().bridge$stopUseShader();
if (var4) { var6.updateFramebufferSize(); var0.bridge$recreateLoadingScreen(); }
if (var3) var6.updateLevelRenderer();
```

- **Meaning:** Fast Render forces AA off (and stops the shader); turning Fast Render off restores the saved AA level. After the change Lunar resizes framebuffers, recreates the loading screen and reloads the level renderer.

### O2. Render Regions

- `PerformanceSettings.field3` `renderRegions` default **true**, range only shown on the OptiFine platform; on change it calls `Bridge.method5().ifPresent(cfg -> cfg.setRenderRegions(v))` and `updateLevelRenderer()` `[LOCAL]`.
- `Wrapper22.getRenderRegions()/setRenderRegions()` read/write `Config.gameSettings.ofRenderRegions` `[LOCAL]`.

### O3. Antialiasing level

- `Wrapper22.setAntialiasingLevel(int)` -> `Config.antialiasingLevel = var1;`; `getAntialiasingLevel()` reads it; Lunar sets it to 0 when Fast Render is on `[LOCAL]`.

### O4. Zoom

- `Wrapper22.isZooming()` -> `Config.zoomMode`; `setZooming(boolean)` writes it `[LOCAL]`. Lunar's zoom mod drives OptiFine's zoom flag rather than reimplementing FOV.

### O5. Shader stop/restore

- `Fishing.method12` calls `bridge$stopUseShader()` before enabling Fast Render, because OptiFine's Fast Render and shader pipeline conflict `[LOCAL]` code, `[INFERRED]` reason.

### O6. Replay/export Fast Render suppression

- `src/reference/java/com/moonsworth/lunar/replay/replaymod/mixin/DisableFastRenderMixin.java` and `DisableFastRenderV1_8Mixin.java`: save `wasFastRender`, `setFastRender(false)` before export, restore after `[LOCAL]`. Same in `RewindHandlers3Impl8` and `ExportTargetHandler`.

### O7. HUD Caching requires Fast Render OFF

- Lang string is explicit; `[DOC]` 26 §4. No code enforcement found in readable source beyond the UI condition `method2(() -> ...)` on the option `[LOCAL]` PerformanceSettings.

### O8. OptiFine-owned paths Lunar hooks

- Smart Animations (`net/optifine/SmartAnimations`), Custom Item Properties overwrite, shader resource provider `[DOC]` 26 #3/#23/#35; `[LOCAL]` bridge classes `ConnectedTexturesBridge`, `ShaderProgramBridge`, `CustomItemProperties` references in `REV` tree.
- `Wrapper22` also exposes `hasDynamicFov`, `hasSmoothBiomes`, `hasCustomColors`, `hasCustomSky`, `hasCustomFonts`, `hasCustomItems`, `hasShowCapes`, `hasConnectedTextures`, `hasNaturalTextures`, `hasTranslucentBlocksFancy`, `hasShaders` `[LOCAL]` - the integration surface.

### O9. Settings Lunar forces, summary

| OptiFine setting | Forced by Lunar? | Where |
|---|---|---|
| Fast Render | toggled with AA/shader state; also off during replay export | `Fishing.method12`, `DisableFastRender*` |
| Antialiasing | set to 0 when Fast Render on, restored after | `Fishing.method12` |
| Render Regions | mirrored from Lunar's `renderRegions` (default true) | `PerformanceSettings.method10` |
| Zoom | written by zoom feature | `Wrapper22.setZooming` |
| Shaders | stopped when Fast Render is enabled | `Fishing.method12` |
| Chunk updates / smooth FPS / mipmaps | not found in readable source | - |

---

## 6. PerformanceSettings - the full default table

From `src/reference/java/com/moonsworth/lunar/client/config/PerformanceSettings.java` `[LOCAL]`.

| Key | Default | Range / values | Subsystem |
|---|---|---|---|
| `renderRegions` | true | OptiFine only | OptiFine culling |
| `fastNametags` | true | - | Turbo nametags |
| `turboEntityMode` | true | - | entity batching |
| `turboEntityRate` | 2 | 2..20 | entity batching |
| `turboBlockEntityMode` | true | - | block-entity batching |
| `turboBlockEntityRate` | 2 | 2..20 | block-entity batching |
| `turboBlockEntityFar` | off | - | block-entity distance |
| `lazyChunkLoading` | MEDIUM (10 ticks) | 2/5/10/15/30/1 | chunk rebuild budget |
| `hudCaching` | true | - | HUD FBO |
| `entities` | 48 | 16..256 | entity distance |
| `tileEntities` | 48 | 16..256 | tile-entity distance |
| `particlePhysics` | false | - | particle collision |
| `shouldLimitUnfocusedFps` | true | - | FPS cap |
| `limitFps` | 30 | 15..300 | unfocused cap |
| `menuFpsLimit` | 120 | 30..500 | menu cap |
| `memorySavings` | true | - | heap MXBean tuning |
| `decoupledPresent` | true | - | threaded present |
| `betterPipelining` | true | - | CPU/GPU concurrency |
| `noErrorContext` | true | requires restart | GL error checking |
| `fasterPackLoading` | true | - | resource pack load |

`PerformanceSettings.method37()` disables turbo options when the Turbo Engine feature flag is off or a conflicting module is present. `renderRegions` is only shown when `Ref.hasModule("optifine")`; `lazyChunkLoading` is hidden when sodium is present.

---

## 7. Delta against our repo

`OURS` = `C:\Users\jpzan\Downloads\ojbs-lunarclient making`. We are a Rust JVMTI agent plus a Java 8 helper and a Rust HUD, not a full Minecraft renderer, so "miss" below means we do not have the subsystem at all unless noted.

| Lunar optimization | Ours today | Gap | Can Rust beat it? |
|---|---|---|---|
| R1 text cache | Java helper: no text display-list cache; Rust canvas rasterizes every glyph (`canvas.rs:130`) | miss | **Yes** - glyph raster cache + string layout cache + dirty rects in Rust |
| R2 HUD FBO | `OjbsHelper.java` has a 50 ms FBO cache with dirty flag (lines 215, 2636-2710) | parity | **Yes** - our HUD is software; skip GL entirely, repaint dirty rects |
| R3 lazy chunk loading | none | miss | No - world renderer stays Java |
| R4 chunk update merge | none | miss | No |
| R5 sky distance/VBO fix | none | miss | No |
| R6 flawless frames | none | miss | No (capture mode) |
| R7 entity distance | none | miss | Maybe - Java-side check is cheap; Rust only if we own entity iteration |
| R8 tile-entity distance cache | none | miss | Maybe - same |
| R9 player renderer cache | none | miss | No |
| R10 lighting fast path | none | miss | Later - a Rust light engine is a big win but a big build |
| R11 section cache | none | miss | **Yes** if we take meshing: SoA section cache |
| R12 turbo batching | Java helper draws immediate mode (`OjbsWorld.java`); no batching | miss | **Yes** - SoA batch build + sort in Rust, GL submit in Java |
| R13 state sorting | none | miss | **Yes** - the sort itself is Rust-shaped |
| R14 staged submissions | none | miss | **Yes** - command buffer in Rust |
| R15 particle batching | none | miss | **Yes** - particle SoA + culling |
| R16 texture/JIT cache | `ojbs-render` atlas + mcmeta slicing; no JIT/LRU | partial | **Yes** - we own decode; add mipmaps, SIMD, byte LRU |
| R17 shader keys | none (fixed-function 1.8.9) | miss | No for 1.8.9 |
| R18 entity outlines | none | miss | No |
| R19 chunk loading constant | none | miss | No |
| R20 world border | none | miss | **Yes** - cached border VBO if we ever own world draw |
| R21 frustum/view distance | none (no AABB culling in `ojbs-agent`/`ojbs-hud`/`ojbs-render`; helper only disables GL cull for its own quads) | miss | **Yes** - SIMD plane tests if Rust does visibility |
| M1 JIT cache | none | miss | **Yes** |
| M2 LRU | none | miss | **Yes** |
| M3 cached values | none | miss | Yes (free) |
| M4 primitive collections | Rust std collections already value-typed; Java helper uses plain Java | n/a | n/a |
| M5 PBO pool | none | miss | Later |
| M6 residency budgets | none | miss | **Yes** |
| M7 heap ratio | none | miss | Launcher JVM flags |
| C1 fast trig | none | miss | **Yes** - SIMD/table |
| C3 squared distances | partial (`ojbs-render` geometry uses simple math; no culling) | miss | **Yes** |
| C4 turbo grace | none | miss | **Yes** if batching exists |
| C5 event bus | Rust agent uses JVMTI breakpoints and a Rust-side transform pipeline; no per-event heap objects in hot loops `[LOCAL]` | ahead | We already avoid the Java event-bus cost |
| C6 misc jar-only fast paths | none | miss | Mixed |
| T1 chunk workers | none | miss | No |
| T2 async texture pool | none (`ojbs-render` decode is synchronous) | miss | **Yes** - parallel decode |
| T3 async cache loader | none | miss | **Yes** |
| T4 threaded present | none | miss | No (Java GL) |
| T5 async readback | none | miss | Later |
| O1-O9 OptiFine | none (`OURS/crates/ojbs-launch` only ships OptiFine jar names, `launch.rs:647`) | miss | Rust can read/write `ofoptions.txt` without a Java round trip, but only the helper can apply live fields |

**What we already do well:** the agent is native Rust and can transform classes without a Java mod loader; the HUD is a Rust software renderer with its own window; texture decode and atlas packing are Rust; the Java helper's HUD FBO cache matches Lunar's.

**What we should not port:** per-particle event objects, per-entity `HashSet` churn, `EnumMap` of boxed pairs. Rust equivalents should be flat arrays and integer keys.

---

## 8. Prioritized top 10

Impact/effort are for our client, not Lunar. H/M/L impact; S/M/L effort.

| # | Optimization | Impact | Effort | Where | Why |
|---|---|---|---|---|---|
| 1 | Glyph raster + string layout cache in the Rust HUD | H | S | Rust agent | `canvas.rs` rasterizes every glyph every frame; a `(char, px)` cache removes almost all fontdue work |
| 2 | Dirty-rectangle HUD repaint (replace full-canvas redraw) | H | M | Rust agent | The HUD changes in small regions; software blending is the remaining cost |
| 3 | Texture decode parallelism + mipmap generation in `ojbs-render` | H | M | Rust agent | We own decode; `rayon`/scoped threads and SIMD are a direct win over Lunar's Java path |
| 4 | Byte-budget LRU for decoded textures | M | S | Rust agent | Mirrors Lunar's 512 MiB JIT cache with no GC |
| 5 | Fast trig + squared-distance helpers for HUD/waypoint ring math | M | S | Rust agent | Direct `FastMath` equivalent, SIMD-ready |
| 6 | SoA batch list + state sort for cosmetic/waypoint draws | H | M | Both | Rust builds/sorts, Java submits; beats Lunar's per-object `RenderGroup` |
| 7 | Command-buffer staged submissions (opaque/translucent) | M | M | Both | Removes mid-frame GL state thrash; Rust owns the buffer |
| 8 | Frustum/AABB culling for our own world-space overlays in Rust | M | S | Rust agent | No culling exists in our overlay path today |
| 9 | OptiFine config read/write from Rust (ofoptions.txt) + helper apply | L | S | Both | Lunar mirrors OptiFine fields; we can at least read and surface them |
| 10 | Light-engine fast path (client-side skip) via bytecode transform | M | M | Java helper | Lunar gates it behind a toggle; we can ship the same transform from `transformer.rs` |

**Read as:** 1-5 are pure Rust and can start today; 6-7 need the Java helper as the GL sink; 8-9 are small; 10 is the first world-renderer change and the riskiest.

**Assumption:** the HUD/overlay path is our performance battlefield. Lunar's chunk/turbo work only matters to us if we take over world rendering, which the current architecture does not do.
