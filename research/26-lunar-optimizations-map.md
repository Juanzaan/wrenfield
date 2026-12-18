# 26 - Lunar 1.8.9 performance-optimization map

Date: 2026-12-18. Research desk, read-only. Goal: enumerate the performance work Lunar actually ships on 1.8.9, with class/config evidence, so the same client shape can match or beat it. No Lunar-vs-ours benchmark was run; "expected win" below is a target/where-to-measure statement, not a measurement.

**Tags.** `[LOCAL]` = read from an artifact on this machine (class strings/bytecode, genesis manifest, lang JSON, install config). `[DOC]` = stated in a research note or public support doc. `[INFERRED]` = reasoned consequence, not directly observed.

**Path abbreviations.**
- `PERF` = `lunar.jar!/com/moonsworth/lunar/client/fezrnkshcocqyz/ptqluowbnpxkso/witpntmnmvjldu/kxfmgdpjgwwpnv.class` (the performance/turbo settings registry; 24 options).
- `LANG` = `lunar-lang.jar!/lang/lunar/en_US.json` (user-facing `settings.*` keys).
- `GENESIS/` = `research/17/lunar-harvest/jar/META-INF/lunar/genesis/`.
- `OPT/` = `legacy-0.1.0-SNAPSHOT-all-nomappings.jar!/com/moonsworth/lunar/iklktcvqdgbqwx/zkdqhrpdztszwd/dtcnylxgzduyhe/` (legacy optimization mixins).
- `OF/` = `legacy-0.1.0-SNAPSHOT-all-nomappings.jar!/com/moonsworth/lunar/snxoqzqcogmtbh/rfkeavjgxzubyf/gaihpkbkjlrzrc/` (OptiFine-compat mixins).
- Mixin configs are `legacy-...jar!/mixins.lunar_*.json`.

**Install state.** `settings/game/Default/mods.json` lists HUD/module settings only (no optimization mods); `performance.json` is `{"version":44,"coreVersion":4}`, i.e. no user overrides. The defaults in the table are therefore the effective ones for this profile. `[LOCAL]`

## 1. Master table

| # | Optimization (mod id) | What it changes technically | Evidence | Default | Ours |
|---|---|---|---|---|---|
| 1 | Fast Render (`optifine`) | OptiFine's chunk render path. Lunar reads/writes `Config.isFastRender`; HUD caching, entity glow, color saturation and shaders all gate on it. | [LOCAL] `legacy.jar!/com/moonsworth/lunar/legacy/xawybcuojpivxb/xhlffrwfacamww/xamwhlglxnoobs/ofcdimkkqmvagy.class` (`Config.isFastRender`); `.../ui/osr/fsfekafjmddjkw/pcysfyjgodzmpn.class` logs "OptiFine Fast Render enabled/disabled"; [DOC] `research/15-web-intel-sweep.md` §4.2 | OptiFine-controlled; not captured | none |
| 2 | Render Regions (`optifine`) | OptiFine region-based chunk visibility. Lunar mirrors `GameSettings.Options.RENDER_REGIONS` and reacts to changes. | [LOCAL] `OF/khduiqqddvvctw` (`RENDER_REGIONS$optifine$v1_8`, `ofRenderRegions$optifine$v1_8`); `PERF` default `true`; `GENESIS/lunar_ext-optifine.json` platform `optifine` | ON | none |
| 3 | Smart Animations (`optifine`) | OptiFine skips animation updates for sprites that are not visible. Lunar marks GUI and particle sprites through `net/optifine/SmartAnimations`. | [LOCAL] `OF/joetbipbmbmsey/khlokopnsoqqpc`, `OF/joetbipbmbmsey/vlucfvvyjfedmv` (targets `TextureAtlasSprite.getAnimationIndex$optifine$v1_8`) | OptiFine-controlled; not captured | none |
| 4 | Lazy Chunk Loading (`lunar-feature-optimizations`) | Limits chunk rebuild submissions. Redirects `RenderGlobal.updateRenderers`, merges `chunksToUpdate`, limits `ChunkRenderDispatcher.updateChunkLater`. | [LOCAL] `OPT/zajfznxyajjlfy/cfntxkalyyxind/ufgbyfxoayfxnf`, `.../mjmtigyfaipxnu`, `OF/scuaeydnfkebcu`; `PERF` default `MEDIUM`; `LANG` documents 2/5/10/15/30 ticks | MEDIUM (10 ticks) | planned (ROADMAP chunk tweaks) |
| 5 | Chunk update merge (`lunar-feature-optimizations`) | Merges duplicate dirty `RenderChunk`s before rebuild (`lunar$mergeChunkUpdates`, `lunar$spareUpdates`). | [LOCAL] `OPT/zajfznxyajjlfy/cfntxkalyyxind/gyedhzcqogzood` | on when module active | planned |
| 6 | VBO / flawless-chunk fix (`lunar-ext-optifine`) | Re-checks `RenderChunk.isChunkRegionEmpty$optifine()`, overrides render distance for sky, fixes the VBO enable path. | [LOCAL] `OF/scuaeydnfkebcu` (`lunar$fixVBO`, `lunar$rewindFlawlessChunk`, `renderDistance$optifine$v1_8`) | on when module active | planned |
| 7 | Cancel `System.gc` on world load (`lunar-feature-optimizations`) | Wraps `Minecraft.loadWorld` to suppress an explicit full GC. | [LOCAL] `OPT/zajfznxyajjlfy/vdxpdwrysclyhe` (`lunar$cancelSystemGC`) | on when module active | none |
| 8 | Player renderer cache (`lunar-feature-optimizations`) | Caches `RenderManager.getEntityRenderObject` for players instead of repeating map/class lookup. | [LOCAL] `OPT/zajfznxyajjlfy/cfntxkalyyxind/onoihrvcoshsjz/qvvvxevvhazomm` | on when module active | none |
| 9 | Entity Distance (`lunar-feature-optimizations`) | Entity render radius; lower values hide distant entities. | [LOCAL] `PERF` `entities` default `48`, range `16..256`; `LANG settings.entities` | 48 | none |
| 10 | Fast Entity State (`lunar-feature-optimizations`) | Reduces per-entity processor load by keeping entity state rather than recomputing it. Exact cached fields not recovered. | [LOCAL] `PERF` `fastEntityState` default `true`; `LANG settings.fastEntityStateDescription`; [INFERRED] state cache | ON | none |
| 11 | Turbo Boost (`lunar-feature-optimizations` / TurboEngine) | Master switch for Lunar's rendering and memory optimizations. Its children are stored under the `turboBoost` JSON object; TurboEngine also budgets group rebuilds, transparency resorts and resort checks per frame. | [LOCAL] `PERF` default `true`; `lunar.jar!/.../dlwbwfliduawss/ajnzyaicsofwmr.class`; `.../jlkohsdiqsrhla/cbcnzmylycpbcy.class` (`TurboEngine`, `TurboEntities`, `TurboBlockEntities`); `fyqbehzsjtummo` (`Group Rebuilds`, `Transparency Resorts`, `Transparency Resort Checks`) | ON | none |
| 12 | Turbo Entities | Batches/caches entity rendering; has a minimum turbo distance and a rebuild rate. | [LOCAL] `PERF` `turboEntityMode` default `true`, `turboEntityRate` default `2`, range `2..20`; `.../jlkohsdiqsrhla/iykcrwnistoosb/vwryidppgsrpid/vtdayxlyublvvt.class` (`bridge$isTurbo`, `bridge$entitiesForRendering`, `bridge$minimumTurboDistance`) | ON, rate 2 | none |
| 13 | Turbo Block Entities | Keeps block entities in a section-keyed sorted map and batches their render; has a rebuild rate. | [LOCAL] `PERF` `turboBlockEntityMode` default `true`, `turboBlockEntityRate` default `2`, range `2..20`; `.../jlkohsdiqsrhla/iykcrwnistoosb/pdcmbspquepcml/hsopvlbmhxmqcy.class` (`Long2ObjectSortedMap<Set<BlockPos>>`, `bridge$canTurbo`) | ON, rate 2 | none |
| 14 | Turbo Block Entity Far | Removes the block-entity distance cap; quality option with a performance cost. | [LOCAL] `PERF` `turboBlockEntityFar` has no default-arg call in `<init>`; `LANG settings.turboBlockEntityFarDescription` | OFF [INFERRED] | none |
| 15 | Turbo GL sub-options | `fastShaders`, `indirectMultiDraw`, `betterPipelining`, `decoupledPresent`, `fastBufferUploads`, `memorySavings`, `fastNametags`. An explicit `false` child normalizes the master `turboBoost` to false. | [LOCAL] `.../dlwbwfliduawss/ajnzyaicsofwmr.<clinit>` key array and `emwtluhtgjqbzs` | inherit Turbo Boost; false collapses master | planned (GL hooks) |
| 16 | Tile Entity Distance | Block-entity render radius; skip beyond it. | [LOCAL] `PERF` `tileEntities` default `48`, range `16..256`; `OPT/jvaaditvrpgwul/nmfxfvixybieon`; `LANG settings.tileEntities` | 48 | none |
| 17 | Particle Physics | Toggles particle collision checks. | [LOCAL] `PERF` `particlePhysics` has no default-arg call; default `false`; `OPT/rpobxcjmbcstyd/zamfvmijjfjpxq` modifies `Particle.canCollide` | OFF | none |
| 18 | Particle dead-scan limit | Bounds dead-particle scanning and removes dead particles before render. | [LOCAL] `OPT/rpobxcjmbcstyd/zpbbxkgcnwznfm` (`lunar$DEAD_PARTICLE_SCAN_LIMIT`, `lunar$removeDeadParticles`) | on when module active | none |
| 19 | Sign text cache | Caches split/formatted sign text and its measured width. | [LOCAL] `OPT/jvaaditvrpgwul/txpljmutagiswc`, `OPT/yktohmqqhdwwlv/wldyrawqjjyytu` | on when module active | none |
| 20 | TextFormatting fast path | Overwrites `TextFormatting` with Lunar's faster formatting implementation. | [LOCAL] `OPT/pgnvmsaysdlfhu/qnwxuvletoiqmt` (`@Overwrite` on `TextFormatting`) | on when module active | none |
| 21 | Armor texture cache | Caches armor layer `ResourceLocation`s per armor item/render index. | [LOCAL] `OPT/xpdtsalthcykcd/jdaeiagqqewodg/eldfedqgrisauq/ijvqdumkngptpc/cpdyxijbmooiuk` | on when module active | none |
| 22 | World chunk/light calculation | Caches player chunk coordinates and the active chunk set; optimizes `Chunk.checkLight`. | [LOCAL] `OPT/apzcspnqkaoqry/kpgmetwuidyyao`, `OPT/apzcspnqkaoqry/cqaoplrjoodgvw/udattrkohhocpj` | on when module active | none |
| 23 | ModelBakery item baking | Avoids redundant item-model bakes and texture-map work. The OptiFine variant overwrites `CustomItemProperties`. | [LOCAL] `OPT/zajfznxyajjlfy/cfntxkalyyxind/ockseoxjyclqxc/qsiedlmsuiblvb/sahfgknjtsacup`; `OPT/exlqgjrzvcksym` | on when module active | none |
| 24 | HUD Caching (`lunar-feature-hud-caching`) | Renders the HUD into a framebuffer and reuses it at 20 FPS. Hooks `GuiIngame.renderGameOverlay`, blend state, chat, framebuffer replacement. | [LOCAL] `PERF` `hudCaching` default `true`; `LANG settings.hudCachingDescription` ("20 frames per second"); `legacy.jar!/mixins.lunar_feature-hud-caching_legacy.json`; `.../gpqyjjdfkpmmoe/rejipztozetghy` | ON | none |
| 25 | Unfocused FPS limit (`lunar-feature-dynamic-fps`) | Caps FPS when the window is unfocused. | [LOCAL] `PERF` `shouldLimitUnfocusedFps` default `true`, `limitFps` default `30`, range `15..300`; `legacy.jar!/mixins.lunar_feature-dynamic-fps_legacy.json` (`uoraszxscwjdzq`, `mnokvftiehidhr`) | ON, 30 | none |
| 26 | Menu FPS limit (`lunar-feature-dynamic-fps`) | Caps Lunar menus and cosmetic previews. | [LOCAL] `PERF` `limitMenuFps` default `false`, `menuFpsLimit` default `120`, range `30..500` | OFF; 120 when on | none |
| 27 | Faster Pack Loading | Reduces resource-pack load time. | [LOCAL] `PERF` default `true`; `LANG settings.fasterPackLoadingDescription` | ON | none |
| 28 | Terrain Atlas Min LOD | Minimum LOD used when sampling the terrain atlas. | [LOCAL] `PERF` `terrainAtlasMinLod` default `0.0`, range `0..4` | 0.0 | none |
| 29 | Web UI samples | Supersampling for the web UI. | [LOCAL] `PERF` `webUiSamples` default `OFF`; enum `OFF/X2/X4/X8` | OFF | none |
| 30 | Preview anti-aliasing | Supersamples cosmetic/player previews in menus; costs GPU. | [LOCAL] `PERF` default `true`; `LANG settings.previewAntiAliasingDescription` | ON (cost) | none |
| 31 | No GL error context | Disables OpenGL error checking when the context is created. | [LOCAL] `PERF` default `true`; `lunar.jar!/.../util/mcsculikxcyrqw.class` | ON | none |
| 32 | Retina resolution | Disables retina resolution on macOS. | [LOCAL] `PERF` default `false`; `mcsculikxcyrqw`; `LANG settings.disableRetinaResolutionDescription` | OFF (retina stays) | none |
| 33 | F3 allocation-tracker fix | Fixes allocation-tracker overhead/behaviour. | [LOCAL] `PERF` default `true` | ON | none |
| 34 | GL Batching (`lunar-feature-gl-batching`) | Modern GL batch renderer. No legacy manifest exists. | [LOCAL] `GENESIS/lunar_feature-gl-batching.json` versions start `v1_16_1`; `research/24-lunar-genesis-feature-map.md` §6 | n/a on 1.8.9 | none |
| 35 | Shader resource provider (`lunar-lib-shaders`) | Injects Lunar's custom resource provider into OptiFine's `Shader`. | [LOCAL] `legacy.jar!/mixins.lunar_lib-shaders_legacy.json`; target `net/minecraft/client/shader/Shader`; `lunar$injectCustomResourceProvider` | on when shaders active | none |
| 36 | Fast Math (`optifine`) | OptiFine arithmetic fast path; changes accuracy and speed, not GL state. Lunar bundles OptiFine but no Lunar-side toggle was found. | [DOC] `research/15-web-intel-sweep.md` §4.2; OptiFine changelog records a Fast Math accuracy fix | OptiFine-controlled; not captured | none |

**Name mapping for the ticket's list.** `FAST_RENDER` = OptiFine Fast Render (#1). `RENDER_REGIONS` = #2. `SMART_ANIMATIONS` = OptiFine Smart Animations (#3). `CHUNK_CACHING` is not a current 1.8.9 id; the nearest current work is Lazy Chunk Loading + chunk-update merge (#4/#5). `ENTITY_CULLING` is not a current id; nearest is Entity Distance + Fast Entity State + the range cache (#9/#10). `GL_BATCHING` is modern-only (#34); on 1.8.9 the GL-level work is Turbo Boost's sub-options (#15). `[LOCAL]` no exact `CHUNK_CACHING`, `ENTITY_CULLING`, `GL_BATCHING` or `SMART_ANIMATIONS` keys exist in `LANG`; `lunar_feature-gl-batching.json` confirms the modern-only split. Bakesium is also modern-only (`research/24-lunar-genesis-feature-map.md` §6) and is not a 1.8.9 optimization.

## 2. Render-path groups

| Stage | Lunar work | Notes |
|---|---|---|
| Chunk build | Lazy Chunk Loading, chunk-update merge, VBO/flawless-chunk fix, ModelBakery item baking, cancel `System.gc` | [LOCAL] `OPT/ufgbyfxoayfxnf`, `mjmtigyfaipxnu`, `gyedhzcqogzood`, `OF/scuaeydnfkebcu`, `OPT/sahfgknjtsacup`, `OPT/vdxpdwrysclyhe` |
| Chunk draw | Fast Render, Render Regions, Turbo Block Entities, VBO fix | [LOCAL] `ofcdimkkqmvagy`, `OF/khduiqqddvvctw`, `hsopvlbmhxmqcy`, `OF/scuaeydnfkebcu` |
| Entity culling | Entity Distance, Fast Entity State, `Entity.isInRangeToRender3d` cache, Tile Entity Distance, player-renderer cache, Turbo Entities | [LOCAL] `PERF` `entities`/`tileEntities`/`fastEntityState`; `OPT/zrgocokcrueqkp`, `OPT/nmfxfvixybieon`, `OPT/qvvvxevvhazomm`, `vtdayxlyublvvt` |
| GL batching | Turbo GL sub-options, HUD framebuffer, modern GL Batching | [LOCAL] `ajnzyaicsofwmr`; `rejipztozetghy`; `lunar_feature-gl-batching.json` is `v1_16_1+` |
| HUD caching | HUD Caching, unfocused FPS limit, menu FPS limit | [LOCAL] `PERF` `hudCaching`, `limitFps`, `menuFpsLimit`; `mixins.lunar_feature-hud-caching_legacy.json`; `mixins.lunar_feature-dynamic-fps_legacy.json` |
| Shaders | Fast Shaders, shader resource provider, Fast Render conflict, external-shader counter | [LOCAL] `ajnzyaicsofwmr` (`fastShaders`); `mixins.lunar_lib-shaders_legacy.json`; `pcysfyjgodzmpn`; `xtylmayfvnteio.setUsingExternalShaders` |
| Animations | Smart Animations, Turbo entity/block-entity update rates, HUD 20 FPS cache | [LOCAL] `khlokopnsoqqpc`, `vlucfvvyjfedmv`; `PERF` turbo rates; `LANG settings.hudCachingDescription` |
| Textures | ModelBakery baking, Terrain Atlas Min LOD, Faster Pack Loading, armor texture cache, sign text cache, texture filtering | [LOCAL] `sahfgknjtsacup`, `PERF terrainAtlasMinLod`, `PERF fasterPackLoading`, `cpdyxijbmooiuk`, `txpljmutagiswc`, `PERF textureFiltering` in the perf snapshot |

## 3. Top 10 - how to match each in 1.8.9

**1. Fast Render / region chunk visibility.** `Hook:` ClassFileLoadHook on `bfr.a(pk,bia,F)` (setupTerrain) or the chunk iteration inside it - a breakpoint can read the frustum but cannot skip a chunk. `Cache:` 16x16 region AABBs, the six frustum planes, current camera region and a visible-region bitmask. `Expected win:` removes per-chunk frustum tests and draw submissions at high render distance; measure `bfr` time and rendered chunk count. [LOCAL evidence for the 1.8.9 target: `research/25-render-pipeline-bible.md` §2.4; INFERRED win]

**2. Render Regions.** `Hook:` ClassFileLoadHook on `bfr` plus the `bia`/`arg` frustum query; expose the same toggle and, when OptiFine is present, mirror `Config.isRenderRegions()`. `Cache:` region list, last camera position, per-region visibility. `Expected win:` same shape as Fast Render but user-controlled; biggest when looking across many regions. [LOCAL] `OF/khduiqqddvvctw`; [DOC] `research/15-web-intel-sweep.md` §4.2

**3. Lazy Chunk Loading.** `Hook:` ClassFileLoadHook on `bfr.a(J)` / `updateChunks` to cap `ChunkRenderDispatcher.updateChunkLater` calls per tick. `Cache:` dirty `RenderChunk` FIFO and the last budget tick. `Expected win:` lower frame-time variance and fewer VBO uploads; average FPS gain is modest, 1% low gain is the real target. [LOCAL] `OPT/ufgbyfxoayfxnf`, `OPT/mjmtigyfaipxnu`

**4. Chunk update merge.** `Hook:` transform the `RenderGlobal.chunksToUpdate` insertion path to a deduping identity set (or breakpoint at `updateChunks` entry and rebuild the set). `Cache:` a `Set<RenderChunk>` keyed by identity. `Expected win:` removes duplicate rebuilds when many block changes land in one chunk. [LOCAL] `OPT/gyedhzcqogzood`

**5. Turbo Boost / Turbo Entities + Block Entities.** `Hook:` ClassFileLoadHook on `biu.a(Entity,...)` and `bhc.a(TileEntity,...)` to route into cached buffers; a breakpoint at entry can capture state hash and tick but cannot skip the draw. `Cache:` per-entity state hash + baked vertex buffer/display list; section -> block-entity sorted map; last rebuild tick. `Expected win:` largest in entity-heavy scenes; the rate cap bounds rebuild cost. [LOCAL] `vtdayxlyublvvt`, `hsopvlbmhxmqcy`, `PERF` turbo defaults

**6. HUD Caching.** `Hook:` hybrid - breakpoint at `avo.a(F)` entry/exit to bind and blit the FBO, plus ClassFileLoadHook to early-return when the cache is valid. `Cache:` HUD FBO texture, HUD state hash, 20 FPS deadline. `Expected win:` removes repeated font/icon/GL-state churn; biggest with many HUD mods. Keep overlays at `ave.h()` outside the cache. [LOCAL] `rejipztozetghy`; [DOC] `research/25-render-pipeline-bible.md` §7

**7. Entity Distance / range cache.** `Hook:` ClassFileLoadHook on `pk.a(DDD)Z` (`isInRangeToRender3d`) to return a cached boolean; refresh once per tick at a breakpoint. `Cache:` entity identity -> (distance squared, configured radius, result). `Expected win:` fewer entity render setups; compounds with Turbo Entities. [LOCAL] `OPT/zrgocokcrueqkp`; `PERF entities`

**8. Tile Entity Distance.** `Hook:` ClassFileLoadHook on `bhc.a(TileEntity,...)` to early-return beyond the radius; cache the per-section distance. `Cache:` section -> nearest distance, last camera section. `Expected win:` fewer block-entity renders in large bases; the sorted turbo map already gives the section key. [LOCAL] `OPT/nmfxfvixybieon`; `hsopvlbmhxmqcy`

**9. Particle optimizations.** `Hook:` ClassFileLoadHook on the `bec` particle render loop to skip dead particles and cap the scan; transform `EntityFX.canCollide` to honour the setting. `Cache:` alive-particle lists per layer and a dead count. `Expected win:` CPU/GPU relief in particle-heavy fights. [LOCAL] `OPT/zpbbxkgcnwznfm`, `OPT/zamfvmijjfjpxq`

**10. Dynamic FPS / FPS limits.** `Hook:` breakpoint at the `ave.av` frame tail or the `Display.sync` call; read focus/menu state and call `Display.sync` with the configured limit. `Cache:` focus flag, menu flag, two limits. `Expected win:` power/thermals when unfocused or in menus; no in-world FPS gain. [LOCAL] `mixins.lunar_feature-dynamic-fps_legacy.json`; `PERF shouldLimitUnfocusedFps/limitFps/menuFpsLimit`

## 4. OptiFine- and shader-specific handling

- **Fast Render is OptiFine-owned, not a Lunar renderer.** Lunar reads `Config.isFastRender` and can toggle it based on active `GameTextures`; `pcysfyjgodzmpn` logs both enable and disable. [LOCAL] `ofcdimkkqmvagy`, `pcysfyjgodzmpn`
- **Render Regions requires OptiFine.** The `lunar_ext-optifine` manifest is `platform: optifine` for 1.7-1.12, and the mixin hooks `GameSettings.Options.RENDER_REGIONS` / `ofRenderRegions$optifine$v1_8`. [LOCAL] `GENESIS/lunar_ext-optifine.json`, `OF/khduiqqddvvctw`; [DOC] `research/15-web-intel-sweep.md` §4.2
- **Smart Animations is OptiFine's class.** Lunar's hooks target `net/optifine/SmartAnimations` and `TextureAtlasSprite.getAnimationIndex$optifine$v1_8`; without OptiFine they have nothing to mark. [LOCAL] `OF/joetbipbmbmsey/khlokopnsoqqpc`, `OF/joetbipbmbmsey/vlucfvvyjfedmv`
- **HUD Caching requires Fast Render OFF.** `LANG settings.hudCachingDescription` says so, and `settings.entityGlowDescription` says entity glow also requires Fast Render OFF. [LOCAL] `LANG`; [DOC] `research/15-web-intel-sweep.md` §4.2
- **Fast Render ON disables shaders on 1.7-1.12**, including Motion Blur, Menu Blur and Color Saturation. [DOC] `research/15-web-intel-sweep.md` §4.2 (Lunar support page)
- **Shader integration targets OptiFine's `Shader` class.** `lunar_lib-shaders` injects a custom resource provider; `lunar_event-render` also carries `theShaderGroup$v1_7` and a Fast Render capture framebuffer. [LOCAL] `mixins.lunar_lib-shaders_legacy.json`; `dqymtsncobdcsg` (`lunar$fastRenderCapture`, `lunar$getFastRenderCaptureTarget`)
- **OptiFine-only optimization mixin.** `lunar_feature-optimizations_legacy_optifine.json` adds exactly `exlqgjrzvcksym`, which overwrites `net/optifine/CustomItemProperties`; it ships only on the OptiFine platform. [LOCAL] mixin config + `OPT/exlqgjrzvcksym`
- **Some chunk paths branch on OptiFine.** `scuaeydnfkebcu` calls `RenderChunk.isChunkRegionEmpty$optifine()` and reads `RenderGlobal.renderDistance$optifine$v1_8`; tests for OF must be in the transform, not assumed. [LOCAL] `OF/scuaeydnfkebcu`

## 5. Open questions

- What are OptiFine's actual defaults for Fast Render, Render Regions and Smart Animations on this install? They are not persisted in the settings files we have, so the table marks them "OptiFine-controlled".
- What does `fastEntityState` cache? Only the lang description ("Reduces processor load from entities") and the boolean option are visible; the consumer class is not mapped.
- What do the Turbo GL sub-options do individually - `indirectMultiDraw`, `betterPipelining`, `decoupledPresent`, `fastBufferUploads`? The key list is local, but the GL call sites need a targeted decompile.
- Is `Render Regions` Lunar's own renderer or only a mirror of OptiFine's option? `lunar_ext-optifine` clearly mirrors it; no non-OF implementation was found in the legacy render configs.
- How does HUD Caching decide which layers dirty the cache, and does it always run at 20 FPS or only when the HUD is unchanged? The framebuffer and blend hooks are local; invalidation logic is not yet read.
- Were `CHUNK_CACHING`, `ENTITY_CULLING` and `SMART_ANIMATIONS` ever Lunar mod ids, or are they older/community names? Current `LANG` has no such keys; only Render Regions, HUD Caching and Lazy Chunk Loading appear as current labels.
- Does Fast Render's capture framebuffer change alpha/format in a way that would break our `ave.h()` HUD hook? Needs a runtime A/B.
- Do Turbo entity caches survive skin, nametag, potion and animation changes, or are they invalidated by state hash? The debug class exposes the counters but not the invalidation key.
- Other OptiFine performance options (Smooth FPS/World, Dynamic Updates, Load Far, Preloaded Chunks, Chunk Loading mode) are not mapped: no Lunar-side setting or integration was found in this harvest. `RecordPerfSnapshotRequest` tracks `chunkBuilder` and `textureFiltering`, so they may still affect the client indirectly.
- No benchmark was run. The expected wins above need an A/B on the same world, render distance and entity count before we claim parity or a beat.
