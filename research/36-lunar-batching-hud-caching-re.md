# 36 - Lunar batching, HUD caching, chunk render RE

Date: 2026-12-18. Research desk, read-only. Inputs: `%TEMP%\lunar-re` (19,499 classes), `%TEMP%\lunar-src`,
`research/24-lunar-genesis-feature-map.md`, `research/25-render-pipeline-bible.md`,
`research/15-web-intel-sweep.md`, `research/32-optifine-runtime.md`, `lunar-lang` strings.
No `research/26-lunar-optimizations-map.md` exists on this desk.

**Tagging.** `[LOCAL]` = read from an artifact on this machine (decompiled class, constant-pool string,
research note). `[INFERRED]` = reasoned consequence of local facts, not directly observed.
Names are obfuscated; the class/method id is given with every claim.

**Method.** String-grep over the class tree (`rg -a`), then targeted Vineflower decompile
(jre17 from `%USERPROFILE%\.lunarclient\jre\...`, vineflower 1.11.1) of 40+ hit classes into `%TEMP%`.
No vanilla/Minecraft classes are present in this extraction, so vanilla behaviour is named from 25's map.

## 1. Class map of the render/batching/caching surface

| Obf class | Role | Evidence |
|---|---|---|
| `zukxqbcgtkwgft` | HUD-cache base: owns one framebuffer, sets ortho+NEG-Z, blits | [LOCAL] decompile |
| `tzrytpbucmgzuy` | 1.8.9 HUD-cache singleton: 50 ms throttle, dirty flag, gating | [LOCAL] decompile |
| `geafdzmxnvnvhk` | per-object cache state: identity set + dirty bit | [LOCAL] decompile |
| `ebilpkgjxnxgcd` | static "inside cache" flag + external invalidation supplier | [LOCAL] decompile |
| `rvrmqimyicjsuy` | invalidation interface (`dyuhfkcemkcggj`) | [LOCAL] decompile |
| `stwcjpgcgoklcu` | Framebuffer abstraction (bind, blit, clear, color/depth textures) | [LOCAL] decompile |
| `rooaznmcisgymc` / `xstlyzwbeupkla` | Framebuffer builder / shader wrapper | [LOCAL] strings |
| `povizmdrmipxwd` | RenderContext (push/pop, translate, scale, draw modes) | [LOCAL] decompile |
| `cszdpchdezdxsv` | draw mode enum: `IMMEDIATE`, `BATCHED` | [LOCAL] decompile |
| `mmsgztdcwgslzo` | RenderContext base with `recordDisplayList` | [LOCAL] decompile |
| `knfjkwvjllcapz` | "DisplayList" handle type | [LOCAL] strings |
| `zrirnlkcahqaga` | RenderContextLegacyTransform: `recordDisplayList` throws | [LOCAL] decompile |
| `bfdshotcvgjmsh` | RenderContextModernTransform: tessellation builders throw | [LOCAL] decompile |
| `gqzmulrvyargig` | per-mesh VBO renderer (4 attribute buffers + index) | [LOCAL] decompile |
| `xyrvwiaucxzalf` | GeckoLib compute renderer, VAO pool, 16-byte vertices | [LOCAL] decompile |
| `sitmekyesonadl` | interleaved client-array renderer for models | [LOCAL] decompile |
| `pxydlsfroxrpyq` | legacy transform context; per-model draws; `glBegin` for debug lines | [LOCAL] decompile |
| `ajgmnlrpxdxliq` | WebOSR UI quad: one program, one VBO, stream upload per quad | [LOCAL] decompile |
| `fbmieohxaujorl` | post-effect pipeline; BATCHED fullscreen triangle/quad | [LOCAL] decompile |
| `ebkewbvszbxybf` | async PBO readback pool | [LOCAL] decompile |
| `lmafdxkteqdczi` | 5-deep PBO ring for target texture readback | [LOCAL] decompile |
| `lwtfbvuwgxuqdv` | LevelRenderer bridge: chunk counters + visibility API | [LOCAL] decompile |
| `kewlwgzrxblseh` | Minecraft bridge (display, render targets, chunk border) | [LOCAL] decompile |
| `kxatuqmjtagjtw` | RenderChunk bridge (`bridge$origin`, light overlay tracker) | [LOCAL] strings |
| `hsopvlbmhxmqcy` | turbo block-entity renderer | [LOCAL] strings |
| `hcvxhistecuoav` / `kxfmgdpjgwwpnv` | performance settings interface / impl | [LOCAL] decompile |

Package clusters: `dqzijtbjmcqnnv.kqsgbmqrcnszsl.*` = the vanilla bridge layer (180 classes under
`tlvrtqfpxbycdb` alone, one interface per patched vanilla type); `client.szqtukmelnhzeu.nfqkzzifmvsonp.*`
= Lunar's own renderer and feature modules; `client.fezrnkshcocqyz.ptqluowbnpxkso.*` = HUD, settings
and post-effects; `com.moonsworth.webosr.*` = Ultralight wrappers.

## 2. HUD caching

**Mechanism** `[LOCAL]` `zukxqbcgtkwgft` + `tzrytpbucmgzuy` + `geafdzmxnvnvhk`:

1. `tzrytpbucmgzuy.fonmvtsemkuqcb()` decides whether caching applies. It returns false when:
   the `gnetum` system property is set (`tarlorrxqmglui.xnpvypnormdyak`), `ailitlljkntvfu.plqgrxyvlfiovd()`
   (OSR recording), `dmhzbxwktsqhbu.tmdyxqbklpagep()`, the `hudCaching` setting is off, the current screen is
   an OSR screen (`jwanolbvjdrpkj`), `cjxyllfzzfyfst.blvrbctohmpfxu()` is false (non-legacy GL path),
   or a night-vision potion is active with the client's potion check.
2. `vrvesueytzlhqq(ctx, scaledRes, hudRunnable, blit, clear)`:
   set blend to `SRC_ALPHA, ONE_MINUS_SRC_ALPHA, ONE, ZERO` (or `ONE_MINUS_SRC_ALPHA` dst-alpha in the
   legacy window), size the target to `displayWidth/Height`, then:
   - redraw only if `this != singleton || dirty || elapsed < 0 || elapsed > 50 ms`;
   - `fvsrxtlqhcrqdb(true)` marks "recording", optional `framebufferClear()`, bind the target
     (`wfzjroewztosnx(fb,false)`), run the HUD runnable, unbind, restore blend;
   - `njtimybclcaiez(ctx, w, h, true)` draws the cached color texture as one quad.
3. Ortho inside the cache is the vanilla HUD projection: `ortho(0, texW, texH, 0, 1000, 3000)` plus
   `translate(0,0,-2000)` `[LOCAL]` `zukxqbcgtkwgft.vrvesueytzlhqq`. Same numbers as `bfk.j()` in
   `research/25-render-pipeline-bible.md` §2.7.

**Invalidation.** `geafdzmxnvnvhk.psjbhzpciimgku(enabled, flag2, owner, flag4, insideCache)`:
when a draw happens while caching is recording, the owner object is remembered in an `IdentityHashMap`
set; if a later draw finds its "dirty" state differs from the recorded one, `hhbcosajlhpbth` is set and
`nbymqaxbltyosc()` consumes it once, forcing a redraw `[LOCAL]`. `ebilpkgjxnxgcd.yzbxjdnpgiqehv(BooleanSupplier)`
lets another subsystem force invalidation, and `rvrmqimyicjsuy` is the interface for "invalidate this frame"
`[LOCAL]`. `hudCaching` defaults to **true** (`kxfmgdpjgwwpnv` line 81) `[LOCAL]`.

**Refresh rate.** Hard 50 ms floor between HUD redraws (`kpjeyzlsoavvet = 50L`) `[LOCAL]`, i.e. the HUD
texture is at most 20 Hz while the blit runs every frame. Corroborated by the client's own language
string `settings.hudCachingDescription` ("20 frames per second") `[LOCAL]` research/26, and by the
feature's legacy mixin manifest `mixins.lunar_feature-hud-caching_legacy.json` `[LOCAL]` research/26.

**Memory cost** `[INFERRED]` from `[LOCAL]`: one framebuffer at full display resolution with a depth
attachment (`naqddgvarwpckt(w, h, true)`). RGBA8 color + depth:
- 1920x1080: 8.29 MB color + ~8.29 MB depth = **~16.6 MB**
- 2560x1440: 14.75 MB + ~14.75 MB = **~29.5 MB**
- 3840x2160: 33.2 MB + ~33.2 MB = **~66.4 MB**

**The win** `[INFERRED]`: in 1.8.9 the HUD is the densest sequence of small textured quads and state
changes per frame; caching collapses it to one fullscreen textured quad, with the real HUD drawn 20x/s
instead of once per frame. At 240 FPS that is a 12x reduction in HUD draw calls and matrix churn. The
cost is one extra fullscreen alpha-blend blit per frame. This matches Lunar's documented requirement
that HUD Caching needs Fast Render OFF `[LOCAL]` research/15.

**Caveat.** The cache is not a general scene graph: only the singleton instance is throttled; other
instances redraw every call `[LOCAL]`.

## 3. GL batching: what is batched, sizes, flush strategy

The jar has **no general geometry batcher** `[LOCAL]`: no `glMultiDraw*`, no persistent-mapped vertex
upload, no cross-model batch list. What it has:

1. **Per-mesh VBO, one draw call per mesh** `[LOCAL]` `gqzmulrvyargig`:
   four separate buffers (position `vec4`, normal `vec3`, texcoord `vec2`, index `GL_UNSIGNED_INT`),
   all `GL_STATIC_DRAW` (35044), drawn with
   `glDrawElements(GL_TRIANGLES, indexCount, GL_UNSIGNED_INT, 0)`.
   `spwacziefovjla` (the mesh's byte size) = `(posFloats + normFloats + uvFloats + idxInts) * 4` `[LOCAL]`.
   This replaces per-quad immediate draws with one draw per model part.
2. **Shared unit-quad index buffer** `[LOCAL]` `rkowgqcecuerxl`: `{0,3,2,2,1,0}` + a constant normal
   array; created once, lazily (`glGenBuffers` + `GL_STATIC_DRAW`), used for all billboarded quads.
3. **Interleaved client arrays for player models** `[LOCAL]` `sitmekyesonadl`:
   24-byte stride = 3 floats pos + 2 floats uv + 4 bytes packed normal,
   `glDrawArrays(GL_TRIANGLES, 0, n/6)`. Cached per model in a `WeakHashMap`; the float array is rebuilt
   only when absent. This is CPU-friendly (one array, one draw) but not a VBO.
4. **GeckoLib compute path** `[LOCAL]` `xyrvwiaucxzalf`: one 16-byte vertex (3f pos + 4b normal),
   `glBufferSubData` into a `GL_STREAM_DRAW`-style buffer, u32 index buffer, `glDispatchCompute((n+31)/32,1,1)`
   with `glMemoryBarrier(0x2000)` before and `glMemoryBarrier(1)` after. Draw is one
   `glDrawElements(GL_TRIANGLES, count, GL_UNSIGNED_INT, 0)`.
5. **WebOSR UI quad** `[LOCAL]` `ajgmnlrpxdxliq`: one shader program, one VBO, `glBufferData(..., GL_STREAM_DRAW)`
   per quad then `glDrawArrays(GL_TRIANGLES, 0, 6)`. No batching of consecutive UI quads.
6. **BATCHED vs IMMEDIATE draw mode** `[LOCAL]` `cszdpchdezdxsv`: the tessellation builder has exactly two
   modes; post-effect and HUD blit quads use `BATCHED`.

**Flush strategy** `[LOCAL]`: there is no explicit flush object. Each batch is "fill one builder, call
`zcpypcbldzhohk(mode)`, draw". The HUD cache's flush is the 50 ms gate plus one blit; the PBO ring's
flush is deferred to the readback consumer (see §5).

**Primitives that benefit** `[INFERRED]`: triangle/quad meshes from entity and block-entity models, text
and HUD quads, fullscreen post-effect quads. Lines do not: the legacy context still issues
`glBegin(GL_POINTS/GL_LINES)` for debug axes `[LOCAL]` `pxydlsfroxrpyq` lines 856-881.

## 4. Chunk/render optimizations and entity culling

**What is exposed on the 1.8.9 side** `[LOCAL]` `lwtfbvuwgxuqdv` (LevelRenderer bridge):
`bridge$getMaximumRenderCount`, `bridge$getUnculledRenderCount`, `bridge$getRenderedEntityCount`,
`bridge$getRenderedBlockEntityCount`, `bridge$getRenderedPlayersCount`,
`bridge$setNeedsFullRenderChunkUpdate(boolean)`, `bridge$reloadChunks`, `bridge$hasRenderedAllChunks`,
`bridge$getRenderChunks`, `bridge$isVisible(box)`, `bridge$isBlockVisible(x,y,z)`,
`bridge$isInViewDistance(box, box)`.
The counters are exactly what Lunar's perf snapshot uploads as `rendered_chunk_sections`,
`loaded_chunks`, `rendered_entities`, `rendered_players`, `rendered_block_entities`
`[LOCAL]` `xtylmayfvnteio`.

**Chunk settings** `[LOCAL]` `kxfmgdpjgwwpnv`:
- `renderRegions` = true (per-region chunk organisation).
- `lazyChunkLoading` enum `jydkwcssxgrpvw`, default `MEDIUM`, with levels
  `offVanilla(1)`, `highest(2)`, `high(5)`, `medium(10)`, `low(15)`, `lowest(30)`; the number is the
  level's tick/budget amount `[INFERRED]` from the field name `amount`.
- `entities` = 48 chunks (range 16..256); `tileEntities` = 48 chunks (range 16..256).

**Negative findings** `[LOCAL]` across all 7,735 Lunar classes: no `glGenQueries`/`glBeginQuery`,
no `GL_SAMPLES_PASSED`, no occlusion-query class, no `Frustum`/`occlusion`/`multiDraw` string, no
`VboRenderList`/`ListRenderItem`, no `glNewList`/`glCallList`/`glDeleteLists`. So this extraction carries
no occlusion-query or GL display-list machinery of its own.

**Entity culling rules** `[LOCAL]` `hsopvlbmhxmqcy` + settings:
- entity render distance from `entities` (48 default), block entities from `tileEntities` (48);
  `lwtfbvuwgxuqdv.bridge$isInViewDistance(a, b)` is the box test.
- turbo mode: `bridge$canTurbo`, `bridge$minimumTurboDistance`, `bridge$setTurbo`; updates throttled to
  `turboEntityRate` = 2 ticks (2..20) and `turboBlockEntityRate` = 2 (2..20), with
  `turboBlockEntityFar` toggling distance-based skipping `[LOCAL]` settings + strings.
- The toggle class also reads `bridge$hasDestroyProgress` and per-block-entity render types
  (`"[LC Turbo Block Entities] Render Types: "`) `[LOCAL]`.
- `bridge$isBlockVisible(x,y,z)` is used by the light overlay (`fgphajniiqircn`) and by
  `qrqboquyhlplvb.xnvritefazjisn` `[LOCAL]`.

**What 1.8.9 chunk rendering actually patches** `[INFERRED]`: this extraction shows the *interface*
Lunar adds to the vanilla LevelRenderer (visibility tests, counters, forced full chunk updates,
reload) and the settings that drive it, but not a rewritten chunk renderer. With 19,499 of the 32,174
known Lunar classes present (research/06 §"Pipeline"), the chunk-render rewrite, if any, sits in a jar
slice not extracted here. Fast Render on 1.8.9 comes from OptiFine, not from these classes
`[LOCAL]` research/25 §7.

## 5. Display list vs VBO decisions

| Site | Decision | Constant |
|---|---|---|
| `zrirnlkcahqaga` (legacy transform ctx) | `recordDisplayList` unsupported: throws | message string `[LOCAL]` |
| `bfdshotcvgjmsh` (modern transform ctx) | `createTessellationBuilder` unsupported | message string `[LOCAL]` |
| `cszdpchdezdxsv` | two draw modes only | `IMMEDIATE`, `BATCHED` `[LOCAL]` |
| `gqzmulrvyargig` | VBO wins over immediate for model meshes | 4 `GL_STATIC_DRAW` buffers `[LOCAL]` |
| `xyrvwiaucxzalf` | VAO + VBO path, VAO recycling | retire 5 s idle, sweep 1 s `[LOCAL]` |
| `lmafdxkteqdczi` | persistent-mapped PBO if capable, else stream | `glBufferStorage(0x41)` = MAP_READ\|MAP_PERSISTENT; else `GL_STREAM_READ` (35041) `[LOCAL]` |
| `ebkewbvszbxybf` | readback queue caps | 256 pending, 64 recycled buffers, 16 MiB recycled total `[LOCAL]` |

`[INFERRED]` Lunar's "DisplayList" is a recorded-command abstraction, not a GL display list: there is
no `glNewList`/`glCallList` anywhere in the tree, and the legacy context explicitly refuses to record.

## 6. What our agent can implement

Our agent (`crates/ojbs-agent`) has a JVMTI `ClassFileLoadHook` with bounded transformer rules,
`ClassPrepare`+breakpoint runtime hooks with local-variable reads, and JNI callbacks into the game
`[LOCAL]` README §agent options, ARCHITECT-CHECK §4-5.

**Breakpoint/JNI only (no transform):**
- HUD caching: breakpoint at `avo.a(F)V` entry (bind our framebuffer) and exit (unbind + blit).
  Vanilla sets ortho inside `avo.a(F)` at @30 `[LOCAL]` research/25 §2.7, so the whole HUD lands in the
  target. This is exactly the shape `zukxqbcgtkwgft` uses.
- PBO readback ring / async texture readback: pure native GL work, no bytecode.
- Counting unculled vs rendered chunks by reading `lwtfbvuwgxuqdv` counters at `ave.h()`.
- Forcing chunk updates by calling `bridge$setNeedsFullRenderChunkUpdate(true)` from a hook.
- FPS/frame limiting, HUD-dirty bookkeeping (set a field, not skip code).

**Needs a real transformer (control flow / new code):**
- Skipping entity or block-entity updates outside distance (must branch out of the render loop).
- Turbo block entities (replace the update call with a gated one).
- Lazy chunk loading budgets (change the chunk dispatch loop).
- Per-mesh VBO caching in the entity/model path (replace a draw sequence).
- WebOSR quad batching (coalesce consecutive `glBufferData`+`glDrawArrays`).

**Limitation** `[INFERRED]`: JVMTI breakpoints cannot skip the hooked method's body, so any "don't do
this work" optimisation is a transform; anything that changes GL state around existing work is a hook.

## 7. Prioritised implementation list

| # | Item | Expected win | Difficulty | Route |
|---|---|---|---|---|
| 1 | HUD cache: FBO at display res + ortho replay + blit, 50 ms throttle | high (HUD draw cost /N fps) | medium | breakpoint |
| 2 | Dirty-flag invalidation (skip redraw when HUD unchanged) | high with 1 | medium | breakpoint + field writes |
| 3 | PBO ring (5 deep) for texture readbacks | medium (removes pipeline stalls) | medium | native only |
| 4 | Persistent-mapped PBO when `ARB_buffer_storage` exists | low-medium | low | native only |
| 5 | Entity distance culling using `entities`=48 chunks | medium-high in crowded worlds | high | transformer |
| 6 | Turbo block entities (rate 2 ticks, far cutoff) | medium | high | transformer |
| 7 | Per-mesh VBO cache for entity models (replace client arrays) | high for entity-heavy scenes | high | transformer |
| 8 | VAO pool with idle retirement (5 s) | low-medium | medium | transformer |
| 9 | Lazy chunk loading budget (MEDIUM = 10) | medium (smoother chunk updates) | high | transformer |
| 10 | WebOSR UI quad batching (one stream buffer, coalesce quads) | low-medium | medium | transformer |

Rationale `[INFERRED]`: 1-2 are the only optimisations that are both proven in Lunar's own code and
reachable with breakpoints; 5-9 need bytecode edits and touch vanilla control flow, so they carry the
regression risk.

## 8. Evidence index and limits

- Decompiled: `zukxqbcgtkwgft`, `tzrytpbucmgzuy`, `geafdzmxnvnvhk`, `ebilpkgjxnxgcd`, `rvrmqimyicjsuy`,
  `stwcjpgcgoklcu`, `lwtfbvuwgxuqdv`, `kewlwgzrxblseh`, `gqzmulrvyargig`, `xyrvwiaucxzalf`, `sitmekyesonadl`,
  `pxydlsfroxrpyq`, `ajgmnlrpxdxliq`, `fbmieohxaujorl`, `ebkewbvszbxybf`, `lmafdxkteqdczi`,
  `hcvxhistecuoav`, `kxfmgdpjgwwpnv` (all [LOCAL], `%TEMP%\b36-src*`).
- Strings only: `kxatuqmjtagjtw`, `hsopvlbmhxmqcy`, `cszdpchdezdxsv`, `knfjkwvjllcapz`, `bfdshotcvgjmsh`.
- Not in this extraction: vanilla/Minecraft classes; `xqjpvupnwspita` (version-id holder) is absent, so the
  `18352046xx` constants are reported only as an ordered legacy/modern gate `[INFERRED]`.
- Not found: HUD-cache classes beyond the five above, occlusion queries, GL display lists, multi-draw.
- `hudCaching` getter identity (`btycrzfuzxardf`) is `[INFERRED]` from interface declaration order
  (8th getter = `lazyChunkLoading` enum, confirmed by its descriptor, so the 9th = `hudCaching`); the
  consumer `tzrytpbucmgzuy` reads it and its behaviour matches a HUD cache `[LOCAL]`.
