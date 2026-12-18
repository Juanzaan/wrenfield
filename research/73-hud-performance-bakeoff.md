# 73 - HUD performance bake-off: Lunar look vs OneClient engine

Date: 2026-12-18. Read-only research; one new file, this one. No `crates/`, `java/` or existing
`research/*.md` was modified.

**Sources [LOCAL]**
- Lunar HUD framework and readable source: `%TEMP%\swarm\web\Lunar-Client-Reversal`
  (snapshot of Lunar `2.22.35-2637`; installed product is `2.23.41`).
- `research/26-lunar-optimizations-map.md`, `research/27-lunar-hud-rendering-re.md`,
  `research/36-lunar-batching-hud-caching-re.md`, `research/56-lunar-hud-exact-port.md`,
  `research/70-lunar-performance-from-source.md`.
- OneClient / OneConfig / EvergreenHUD / PolyPatcher / Chatting clones under
  `%TEMP%\swarm\web` (blobless; files read with `git show HEAD:<path>`).
- OneClient 1.8.9 bundle manifests: `DataStorageV2`, `data/oneclient/bundles/.mrpacks/1.8.9-ornithe/`.
- Our current helper: `java/ojbs-helper/src/OjbsHelper.java` (3,631 lines at this read;
  another worker was editing it during the session, so line numbers are approximate and
  method names are the stable reference).

**Tags.** `[LOCAL]` = read from an artifact on this machine. `[INFERRED]` = reasoned from
bytecode, source or measured constants, not directly observed at runtime. No in-game
benchmark was run; every FPS/frame-time number below is an estimate with its basis named.

---

## 0. Executive summary

1. **Lunar's HUD engine is an old, effective shape:** one full-HUD framebuffer at display
   resolution, redrawn at 20 Hz, composited every frame with one blit, plus a per-element
   `RenderCache` and a font-level display-list cache. [LOCAL] research/36, /56, /70
2. **OneClient's 1.8.9 stack is a newer engine:** OneConfig retains each HUD's draw commands
   and replays them when state is unchanged, tracks dirtiness through Compose snapshot reads
   and revisions, updates each HUD at its own frequency, and skips hidden HUDs before layout.
   PolyPatcher adds a correct FBO composite plus a bounded font display-list and width cache.
   [LOCAL] `HudManager.kt`, `Hud.kt`, `HUDCaching.java`, `FontRendererHook.java`
3. **Our helper has Lunar's outer FBO but almost none of the inner caching:** global dirty
   boolean, no width cache, per-character `substring`, per-panel immediate-mode primitives,
   12 `glGet*` state queries every frame, and an incorrect blit blend. [LOCAL] `OjbsHelper.java`
4. **Keep Lunar's look and the full-HUD FBO. Add PolyPatcher's font/width caches, Lunar's
   per-element measure cache, and a solid-geometry batch.** Per-element FBOs are the wrong
   turn: nobody in this set uses them, and memory/N binds would cost more than they save.
5. **The single biggest text win is a FontRenderer string display-list cache.** Lunar and
   PolyPatcher both ship one; we have neither. It is an agent-transform job, not a helper-only
   job, so it is phase 3.

---

## 1. Lunar's HUD render and caching strategy, exactly

### 1.1 The outer cache

`zukxqbcgtkwgft` (HUD-cache base) + `tzrytpbucmgzuy` (1.8.9 singleton) + `geafdzmxnvnvhk`
(per-owner dirty state). [LOCAL] research/36 §2, research/56 §5.1

- **Resolution:** `displayWidth x displayHeight` (framebuffer pixels), not scaled GUI units.
- **Format:** RGBA8 colour plus a depth attachment (`naqddgvarwpckt(w, h, true)`).
- **Eligibility:** off when `-Dgnetum` is set, OSR recording, a Lunar/OSR screen is open,
  `hudCaching` setting is off, the GL path is non-legacy, or night vision is active with
  Lunar's potion check.
- **Redraw condition:** `this != singleton || dirty || elapsed < 0 || elapsed > 50 ms`.
  The 50 ms floor is `kpjeyzlsoavvet = 50L`; the lang string says "20 frames per second".
- **Draw:** blend `SRC_ALPHA, ONE_MINUS_SRC_ALPHA, ONE, ZERO`; bind target; run the HUD
  runnable; unbind; draw the colour texture as one quad.
- **Projection inside the cache:** vanilla HUD ortho `ortho(0, texW, texH, 0, 1000, 3000)`
  plus `translate(0, 0, -2000)`.
- **Memory:** ~16.6 MB at 1080p, ~29.5 MB at 1440p, ~66.4 MB at 4K with depth. [INFERRED]
  from the resolution and RGBA8+depth format.

### 1.2 Dirty tracking

`geafdzmxnvnvhk.psjbhzpciimgku(...)` remembers every draw owner in an `IdentityHashMap`
while the cache is recording. If an owner's dirty state differs on a later draw, a flag is
set and consumed once, forcing a redraw. `ebilpkgjxnxgcd.yzbxjdnpgiqehv(BooleanSupplier)`
lets another subsystem force invalidation; `rvrmqimyicjsuy` is the invalidation interface.
[LOCAL] research/36 §2

This is **coarse**: one dirty owner redraws the whole HUD, but it is also **safe**: the 50 ms
timeout redraws anyway, so a missed invalidation costs at most 50 ms of staleness.

### 1.3 Per-element work

- **Element transform:** push, `scale(s, s, 1)`, resolve anchor in unscaled GUI space,
  `x / s` offset, draw, pop. Whole element including text is matrix-scaled.
  [LOCAL] research/56 §1.2
- **Measure cache:** `RenderCache` holds `cachedWidth = -1`, `cachedState`,
  `cachedText`; HUD elements skip re-measuring when inputs are unchanged. [LOCAL] research/70
  R-C7, `client/render/pipeline/RenderCache.java`
- **Text:** Minecraft font, alpha floored at 4, optional shadow, per-element colour.
  Chroma draws **one character at a time**, advancing by each char's width, colour evaluated
  at `x + y`. [LOCAL] research/56 §1.6
- **Panels:** rounded rect = 3 flat rects + 4 quarter discs, each disc 4 triangle segments
  from a `cos/sin(k*PI/8)` table built once per JVM. Radius exactly 4.0 when enabled.
  [LOCAL] research/56 §1.5
- **Occlusion:** panel background/border clipped against screen edges and every other HUD
  element, with a 200 ms result cache and 50 ms sampling window. [LOCAL] research/56 §1.8
- **Allocations:** fastutil maps (`Object2ObjectOpenHashMap` for text cache), `RenderCache`
  objects, Adventure `Component` construction per text. [LOCAL] research/70 M4/C7

### 1.4 Font-level cache (the important inner win)

`FontRendererCacheMixin` overwrites `renderStringAtPos(String, boolean, int)`.
[LOCAL] research/70 R1

- **Cache key:** `(text, colour, shadow)` (`TextRenderCache.CacheKey.equals`).
- **Value:** `CachedTextMesh` holding one or more `TextRenderPass` entries; each pass is a
  GL display-list id plus the font texture to bind before `glCallList`.
- **Build:** one `glNewList(GL_COMPILE)` per texture batch, glyphs into a
  `POSITION_TEX_COLOR` buffer.
- **Lifetime:** entries live **200 ticks** (10 s at 20 TPS), trimmed every **50 ticks**.
- **Map:** fastutil `Object2ObjectOpenHashMap`.
- **Why it wins:** repeated HUD/chat/scoreboard strings become `glCallList` per texture pass
  instead of re-tessellating every glyph.

### 1.5 Other Lunar render facts that touch the HUD

- No general geometry batcher: no multi-draw, no persistent-mapped HUD upload, no GL display
  lists outside the font cache. The HUD's "batch" is the framebuffer replay. [LOCAL] research/36 §3
- `FastMath` uses an 8192-entry cosine table; squared distances everywhere; no `sqrt` in hot
  paths. [LOCAL] research/70 C1/C3
- HUD caching requires Fast Render **off**; Lunar also forces AA off while Fast Render is on.
  [LOCAL] research/26 §4, research/70 O1/O7

---

## 2. OneClient / OneConfig / EvergreenHUD / PolyPatcher / Chatting strategy

### 2.1 OneConfig `HudManager` - retained per-HUD command capture

Read from `modules/hud/.../HudManager.kt`, `Hud.kt`, `TextHud.kt`,
`minecraft/.../LegacyHudRenderer.kt`, `OneConfig.java`. [LOCAL] code paths; retained-buffer
internals are [INFERRED] because `CapturingRenderer` lives in the external `polycompose`
dependency.

- **Frame gate:** `beginFrame(...)` returns `dirty`. Caller `OneConfig.renderHudWrapper` does
  `if (!dirty) return;` on 1.8.9. The HUD is not re-recorded when nothing changed.
- **Dirty sources:** Compose snapshot read observation (`drawReadObserver`) on state actually
  read while drawing; `contentDirty`; a frame key that includes HUD instances, order,
  viewport, screen size and GUI scale; a `drawEpoch` bumped on `invalidate()`.
- **Per-HUD cache (`HudDraw`):** runtime identity, runtime revision, number of state reads,
  draw epoch, editing flag, a renderer state key, and the captured commands. A hit requires
  all of them to match and the captured commands to still be valid under the current GL
  state; then `hudCr.append(cached.captured)` replays them.
- **Volatility:** a HUD that missed recently is marked volatile; after `VOLATILE_HITS = 60`
  consecutive stable hits it stops being treated as volatile. Chroma changes force live
  redraw (`PolyColor.chromaReads`).
- **Update rate:** `Hud.updateFrequency()` in nanoseconds; `updateIfDue(hud)` skips `update()`
  until the interval elapses. `-1` means every frame.
- **Skip when hidden:** `passesFilters` rejects hidden HUDs, F3-disabled, tab-disabled, chat
  and screen rules; `shouldShow()` is the per-HUD content gate; `drawsWhileHidden()` covers
  closing animations; geometry is cached (`refreshFrameGeometry`) until revision, parent,
  screen size or GUI scale changes; z-order is cached per frame.
- **Text:** `TextHud` caches measured text against `(text, spec identity, FontManager revision)`
  and caches styled line runs behind a `StyleKey`.
- **Escape hatch:** `-Doneconfig.hud.nocache=true` disables retained replay.

### 2.2 EvergreenHUD - per-element content and rate caching

`CachedTextHud`, `GenericNumberHud`, `FpsHud`, `SpacedTextHud`. [LOCAL]

- Per-HUD `updateFrequency()`: FPS default `updateRate = 1F` second, `0` means every frame.
- `CachedTextHud` keeps `lastValue` and a `styledLinesState`; it rebuilds styled `TextRun`
  lines only when a `StyleKey(value, color, prefix, suffix, brackets, separator)` changes.
- `GenericNumberHud` formats only when the value updates, not per frame.
- `shouldShow()` lets a HUD hide itself (FPS range / hide-above thresholds).

### 2.3 PolyPatcher - HUD FBO + font cache

`HUDCaching.java`, `GuiIngameMixin_HUDCaching.java`, `GuiIngameForgeMixin_HUDCaching.java`,
`FontRendererMixin_Optimization.java`, `FontRendererHook.java`, `EnhancedFontRenderer.java`,
`PatcherConfig.java`. [LOCAL]

- **FBO cache:** display resolution, `Framebuffer(width, height, true)` (depth), NEAREST,
  `cacheFPS = 20` default and configurable.
- **Dirty triggers:** hotbar slot change, chat open/closed, plus the time deadline. That is
  narrower than Lunar's identity set but covers the common cases.
- **Live overlays:** vignette, pumpkin/helmet, portal and crosshair are **captured and drawn
  outside** the cache so they blend with the scene correctly. [LOCAL] mixins
- **Composite blend:** `GL_ONE, GL_ONE_MINUS_SRC_ALPHA` for the cached texture, then restore
  `SRC_ALPHA, ONE_MINUS_SRC_ALPHA, ONE, ZERO`. That is the correct blend for a texture whose
  colour was already multiplied by alpha while rendering into the FBO.
- **Restore:** rebinds `mc.getFramebuffer()` rather than framebuffer 0.
- **Font cache:** Caffeine cache `maximumSize(5000)` keyed by `StringHash(text, r, g, b, a,
  shadow)`; values are GL display lists (`GL_COMPILE_AND_EXECUTE`) with cached width/height
  and last colour. Removed list ids are deleted on the render thread through a queue.
  `getStringWidth` has a separate `HashMap<String,Integer>` capped at 5000 and cleared when
  it overflows. Obfuscated strings are invalidated every tick.
- **Glyph batching:** a whole string is tessellated inside one `glBegin(GL_QUADS)` (lazy
  `startDrawing` / `endDrawing`), not one begin per glyph.

### 2.4 Chatting

Chat is feature-heavy, not a HUD engine: `ChatWindowHud` caches its last baseline
(position, revision, instance count, screen size, scaled size, growth anchor) and returns
early when none changed. [LOCAL] `ChatWindowHud.kt`. No FBO and no retained draw list.

### 2.5 VanillaHUD

The bundle ships `vanillahud-3.5.25+1.8.9.jar`. Its changelog reports redraw-only-on-change
caching and 1.8.9 optimizations. [LOCAL] manifest; [INFERRED] behaviour from research/54's
summary; the repo was not cloned, so no code was read.

---

## 3. What our helper does today

`OjbsHelper.java`, current read. [LOCAL]

**Outer cache - parity with Lunar:**
- FBO at `mc.d x mc.e` (display pixels), RGBA8 colour only, NEAREST, no depth.
- 50 ms throttle (`HUD_CACHE_THROTTLE_MILLIS = 50L`), `hudCacheDirty`, redraw when dirty or
  50 ms elapsed; one fullscreen fixed-function blit per frame.
- Ortho `(0, sw, sh, 0, 1000, 3000)` + `translate(0, 0, -2000)`.
- Falls back to direct drawing if EXT FBO is unavailable/incomplete.

**Gaps against both stacks:**
- **Blit blend is `SRC_ALPHA, ONE_MINUS_SRC_ALPHA`** while the FBO content is already
  alpha-multiplied. Translucent panels get their alpha applied twice at composite time.
  PolyPatcher uses `ONE, ONE_MINUS_SRC_ALPHA`.
- **Framebuffer restore is hard-coded to 0** in `hudCacheEnd`, not the previous binding.
- **12 `glGet*` calls every frame** in `drawHud` (matrix mode, 7 enables, texture binding,
  blend src/dst, current colour, line width, clear colour) even when the HUD is only blitted.
  `glGet*` can force a pipeline sync.
- **No text width cache.** `fr.a(line)` is called in `hudMeasureElement` and again in
  `hudDrawLines` for alignment; chroma calls `fr.a(ch)` for advance and `fr.a(ch, ...)` to
  draw, with `plain.substring(i, i + 1)` allocating a String per character per frame.
- **No per-element measure cache.** Every element rebuilds its strings every redraw.
- **No adaptive redraw.** The HUD redraws every 50 ms even when nothing changed.
- **Immediate-mode primitives.** `hudRoundedRect` issues 3 `glBegin` quads plus 4 triangle
  fans (7 begin/end pairs), the border another line loop, and each keystroke box both. Six
  `glBegin` sites in the HUD section, 26 `fr.a(` sites, 51 string-concatenation sites.
- **Trig per corner per frame.** `hudQuarterDisc` calls `Math.cos/sin` for k=0..4 on every
  corner of every panel on every redraw; Lunar builds the arc table once per JVM.
- **No `hideGUI` (F1) gate**; the current-screen gate (`mc.m == null`) is present.

**Correct behaviour worth keeping:** 200 ms occlusion cache, per-element anchor/scale math,
alpha floor, chroma formula, rounded-corner geometry, FBO failure fallback, state restore in
`finally`.

---

## 4. Bake-off table

Winner is per technique, not per product. "Impact" is HUD frame-time impact, [INFERRED]
unless it is a correctness change.

| # | Technique | Lunar | OneClient stack | Better | Evidence | Expected impact |
|---|---|---|---|---|---|---|
| 1 | Whole-HUD FBO replay | FBO at display res, 50 ms floor, dirty identity set, one blit | PolyPatcher FBO, `cacheFPS=20`, hotbar/chat dirty, live overlays captured, NEAREST | Tie | [LOCAL] research/36 §2; PolyPatcher `HUDCaching` | **H** - removes HUD submission from N-1 of N frames |
| 2 | Composite blend / FBO restore | Blend set for draw, restore `SRC_ALPHA`; target unbound after [INFERRED] | `ONE, ONE_MINUS_SRC_ALPHA`; rebinds MC framebuffer [LOCAL] | OneClient | PolyPatcher code vs our `hudCacheEnd` | **M** - visual correctness, no FPS |
| 3 | Redraw policy | Fixed 20 Hz | Configurable FPS (20 default) | OneClient | [LOCAL] `PatcherConfig.cacheFPS` | L-M |
| 4 | Dirty invalidation | Owner identity set + external supplier | PolyPatcher hotbar/chat; OneConfig snapshot reads + revision + epoch | OneConfig | [LOCAL] research/36; `HudManager` | **M** |
| 5 | Per-element caching | `RenderCache` width/text/state per element | OneConfig retained command list per HUD with state key; Evergreen `StyleKey` | OneClient | [LOCAL] research/70 C7; `HudManager` | **M-H** |
| 6 | Font string cache | Display lists, key `(text,color,shadow)`, 200-tick TTL, trim 50 ticks, fastutil | Caffeine 5000 display lists + 5000 width entries, invalidate obfuscated | Lunar by a nose (TTL/eviction) | [LOCAL] research/70 R1; `FontRendererHook` | **H** |
| 7 | Text-width cache | Per element, inside `RenderCache` | Global 5000-entry map | OneClient | [LOCAL] both | **M** |
| 8 | Solid-primitive batching | No general batcher; 3 rects + 4 fans per panel inside FBO | OneConfig captures/replays commands; PolyCompose batches | OneClient | [LOCAL] research/36 §3; `HudManager` | **M-H** |
| 9 | GL state per element | Push/scale/pop per element, font binds | State-keyed retained command replay | OneClient | [LOCAL] research/56 §1.2; `HudManager` | **M** |
| 10 | Skip when invisible | Screen/F3/chat/editor gates before draw | `passesFilters` + `shouldShow` + geometry/z-order caches | OneClient | [LOCAL] research/56 §1.2; `HudManager` | **M** (H with F1) |
| 11 | Per-HUD update rate | Fixed frame cache | `updateFrequency()` ns; Evergreen 0..5 s | OneClient | [LOCAL] `Hud.kt`, `FpsHud.kt` | L-M |
| 12 | Chroma | Per char, exact HSB formula | `PolyColor` chroma, live-redraw invalidation | Lunar for look; OneClient for engine | [LOCAL] research/56 §1.6; `HudManager` | L |
| 13 | Memory footprint | RGBA8 + depth (~16.6 MB at 1080p) | Framebuffer with depth | Ours (colour only) | [LOCAL] research/36 §2; PolyPatcher | L (ours lighter; no 3D items) |
| 14 | Measure duplication | Once per element | Once per text node | Lunar | [LOCAL] research/70 C7; our `hudMeasureElement` + `hudDrawLines` | **M** |
| 15 | Allocation churn | `RenderCache`, fastutil, but builds Components | Compose state objects, reused lists | Lunar | [LOCAL] research/70 M4/C7 | **M** |
| 16 | Maintenance / age | 2.23.41 product current; 1.8.9 HUD path legacy | 1.8.9 Ornithe stack actively maintained | OneClient engine freshness | [LOCAL] git logs and bundle versions | No direct FPS; bug-fix velocity |

Tally: OneClient stack wins 10, Lunar wins 3, tie 1, ours 1. Lunar wins where it matters
most for text (`RenderCache` + display-list TTL); OneClient wins the overall engine shape.

### 4.1 Transfer from `research/70` (non-HUD techniques)

| research/70 item | HUD relevance | Action here |
|---|---|---|
| `FastMath` 8192-entry trig table (C1) | Direct: our corner arcs call `Math.cos/sin` every redraw | Precompute a 5-point arc table once |
| `RenderCache` width/text/state (C7) | Direct | Per-element measured-line cache |
| LRU caps / fastutil maps (M2, M4) | Direct | Cap the width cache, use `HashMap<String,Integer>` |
| JIT cache budget 512 MiB (M1) | Context only | FBO is ~8-33 MB; budget it, do not leak on resize |
| Turbo batching + state grouping (R12-R13) | Shape transfers | One solid-geometry batch per redraw |
| Staged submission (R14) | Shape transfers | Collect all panel/border vertices, submit once |
| Per-particle event objects (R15) | Anti-pattern | Do not allocate per HUD element per frame |
| Event-bus supplier allocation (C5) | Already good | Keep the helper's direct calls |
| Chunk scheduling, lighting, threading (R3-R10, T1-T7) | Out of HUD scope | Do not spend HUD effort here; they move the world frame, not the HUD |

---

## 5. Software age - which stack is newer

| Codebase | Version read | Last commit / date | Age note |
|---|---|---|---|
| Lunar Client | `2.23.41` installed (current) | HUD source snapshot `2.22.35-2637`; Reversal repo initial commit 2026-09-16 | Product current; the 1.8.9 HUD cache design is a legacy feature (mixin manifest era) |
| OneConfig | `1.8.9-ornithe-1.12.1` | `f280e0f`, 2026-12-18 | Newest engine architecture in the set (Compose-based, retained draws) |
| EvergreenHUD | `3.10.4+1.8.9` | `579dd81`, 2026-12-18 | Actively developed |
| PolyPatcher | 1.8.9 bundle entry via PolyPlus stack | `71e7fa1`, 2026-11-16 | Maintained multiversion tree; its HUDCaching file has 1.8.9 branches |
| Chatting | `3.2.8+1.8.9` | `3abb457`, 2026-12-17 | Actively developed |
| DataStorageV2 (bundle manifests) | OneClient 1.8.9-ornithe bundle | `9460438`, 2026-12-18 | Authoritative 1.8.9 inventory |

[LOCAL] from git logs and `*.pw.toml` versions. Read: **OneClient's 1.8.9 HUD engine is newer
and more actively worked than Lunar's legacy HUD cache; Lunar's product and visual polish are
current.** Steal the look from Lunar, the engine ideas from OneConfig/PolyPatcher.

---

## 6. Reassembly plan - Lunar look, faster engine, in `OjbsHelper.java`

### 6.0 Decision: full-HUD FBO stays, per-element FBO does not

Keep the single full-HUD FBO. Reasons:

- One FBO at display resolution is 8.3 MB at 1080p; 23 per-element FBOs at the same
  resolution would be ~190 MB and 23 binds/blits per frame.
- Nobody in this set uses per-element FBOs. OneConfig's per-HUD cache is a **retained command
  list**, not a texture. The benefit we want is "do not re-record unchanged element work",
  which a CPU-side content/measure cache delivers without another FBO.
- If profiling later shows redraw cost still high, the next step is **dirty-rectangle**
  repaint inside the same FBO (scissor to the union of changed element rects), not more FBOs.

Keep the look layer untouched: anchor formulas, `1.88` baseline, 4 px radius, alpha floor,
chroma period, panel colours.

### 6.1 New data structures

```java
// Per-element content cache. Version counters are bumped by the producers that change
// what an element shows; the draw pass compares against the version it last rendered.
private static final int[] hudElementVersion = new int[HUD_ELEMENT_COUNT];
private static final int[] hudElementDrawnVersion = new int[HUD_ELEMENT_COUNT];
private static final String[][] hudElementCachedLines =
        new String[HUD_ELEMENT_COUNT][HUD_MAX_ELEMENT_LINES];
private static final int[][] hudElementCachedLineWidths =
        new int[HUD_ELEMENT_COUNT][HUD_MAX_ELEMENT_LINES];
private static final int[] hudElementCachedLineCount = new int[HUD_ELEMENT_COUNT];
private static final int[] hudElementCachedW = new int[HUD_ELEMENT_COUNT];
private static final int[] hudElementCachedH = new int[HUD_ELEMENT_COUNT];
private static final boolean[] hudElementCachedVisible = new boolean[HUD_ELEMENT_COUNT];
private static final int[] hudElementLastHash = new int[HUD_ELEMENT_COUNT];

// Bounded width cache: PolyPatcher's 5000-entry policy, smaller because we have fewer strings.
private static final int HUD_WIDTH_CACHE_CAP = 4096;
private static final java.util.HashMap<String, Integer> hudWidthCache =
        new java.util.HashMap<String, Integer>(512);
private static avn hudWidthCacheFont;

// One-char strings for chroma and key labels: no substring allocation per character.
private static final String[] HUD_ASCII = new String[128];
static {
    for (int c = 0; c < HUD_ASCII.length; c++) {
        HUD_ASCII[c] = String.valueOf((char) c);
    }
}

// Solid-geometry batch: x, y, r, g, b, a per vertex, flushed as one draw.
private static final int HUD_SOLID_CAP = 8192;
private static final float[] hudSolid = new float[HUD_SOLID_CAP * 6];
private static int hudSolidCount;

// Arc table, built once (Lunar builds its corner table once per JVM; we currently
// call Math.cos/sin per corner per redraw).
private static final float[] HUD_ARC_X = new float[5];
private static final float[] HUD_ARC_Y = new float[5];
static {
    for (int k = 0; k <= 4; k++) {
        HUD_ARC_X[k] = (float) Math.cos(k * Math.PI / 8.0);
        HUD_ARC_Y[k] = (float) Math.sin(k * Math.PI / 8.0);
    }
}
```

### 6.2 Cache keys

- **Width key:** exact `String` content. Minecraft font width depends on the font instance
  and the unicode flag, so clear the map when `fr != hudWidthCacheFont` and expose
  `hudInvalidateTextMetrics()` for resource-pack/F3+T reloads and config changes that swap
  fonts. `String.hashCode` is cached inside the String, so map lookup is cheap.
- **Element key:** `hudElementVersion[i]` (content) combined with the layout generation
  (GUI scale, screen size, scale, anchor/offset/background/border/rounded flags). Layout
  setters can bump all versions; content producers bump one.
- **Content hash (tier 1, no per-element key code):** after building the lines, hash them
  plus the colour array, width, height and visibility. If the hash is unchanged, reuse the
  cached widths and skip `fr.a` entirely. This does not avoid string building, only
  measuring.
- **Content key (tier 2, per element):** for hot elements, compare the raw inputs before
  building strings, e.g. FPS `(fps)`, CPS `(left, right)`, clock `(minute)`, coordinates
  `(round(x), round(y), round(z), yaw bucket)`, potion list `(count, first expiry second)`.
  Only where the profile shows the element is expensive.

### 6.3 Dirty flags

```java
private static int hudLayoutGeneration;   // bumped by every layout/theme setter
private static long hudAnimationDeadline;  // next time an animated element must redraw
private static boolean hudAnyAnimated;     // any enabled element that animates
```

- `hudMarkDirty()` keeps forcing an immediate redraw (existing behaviour, keep it).
- Recompute `hudAnyAnimated` when the element table changes: true if any enabled element has
  chroma on, or is clock/CPS/FPS/coordinates/potion/scoreboard/keystrokes/cooldowns/
  notifications/titles.
- `hudAnimationDeadline = now + 50` when animated, else `Long.MAX_VALUE`.
- **Honest caveat:** with FPS, coordinates, clock and CPS enabled the HUD is effectively
  always animated, so adaptive skipping rarely fires. Its value is for minimal HUDs
  (watermark/armor only). Keep Lunar's 50 ms fallback redraw regardless; a dirty-only cache
  without an audited producer list risks a frozen HUD.
- Keep `hudCacheDirty` on: FBO (re)creation, window resize, GUI scale change, resource reload,
  element table change, Apollo data updates (team/cooldowns/notifications/titles already call
  `hudMarkDirty` in their setters).

### 6.4 Batching and buffer reuse

1. **Arc table:** replace the `Math.cos/sin` calls in `hudQuarterDisc` with `HUD_ARC_X/Y`.
2. **Solid batch:** append every panel fill, keystroke box, bar track and title background to
   `hudSolid`, then flush once per redraw:

```java
private static void hudSolidVertex(float x, float y, int argb) {
    if (hudSolidCount >= HUD_SOLID_CAP) {
        hudFlushSolid();
    }
    int o = hudSolidCount * 6;
    hudSolid[o] = ((argb >> 16) & 0xFF) / 255.0f;
    hudSolid[o + 1] = ((argb >> 8) & 0xFF) / 255.0f;
    hudSolid[o + 2] = (argb & 0xFF) / 255.0f;
    hudSolid[o + 3] = ((argb >>> 24) & 0xFF) / 255.0f;
    hudSolid[o + 4] = x;
    hudSolid[o + 5] = y;
    hudSolidCount++;
}

private static void hudFlushSolid() {
    if (hudSolidCount == 0) {
        return;
    }
    GL11.glBegin(GL11.GL_TRIANGLES);
    try {
        for (int i = 0; i < hudSolidCount; i++) {
            int o = i * 6;
            GL11.glColor4f(hudSolid[o], hudSolid[o + 1], hudSolid[o + 2], hudSolid[o + 3]);
            GL11.glVertex2f(hudSolid[o + 4], hudSolid[o + 5]);
        }
    } finally {
        GL11.glEnd();
        hudSolidCount = 0;
    }
}
```

   `hudQuad` becomes 6 vertices (two triangles) instead of a `GL_QUADS` begin/end;
   `hudQuarterDisc` becomes 4 triangles from the arc table. Border line loops become
   triangle quads of the exact thickness (0.5 px lines are driver-dependent; quads are not).
3. **Ordering:** append in the same order the immediate path draws, so overlapping translucent
   panels blend identically. One stream preserves order.
4. **Optional VBO:** if the batch shows up in profiles, reuse a preallocated direct
   `FloatBuffer` and submit with `glDrawArrays`; fixed-function client arrays are enough for
   phase 1.
5. **Text:** phase 1 keeps `fr.a`; phase 3 batches glyphs (below).

### 6.5 Text changes

- `hudTextWidth(fr, text)`: width cache above. Replace every `fr.a(line)` used for alignment
  and measurement.
- Chroma: replace `plain.substring(i, i + 1)` with `hudChar(c)`; advance with
  `fr.getCharWidth(c)` (`FontRenderer.getCharWidth(char)` exists in 1.8.9) instead of drawing
  a throwaway measure. Keep the exact `x + y` position and the HSB formula.
- Avoid building the same line twice: `hudDrawLines` should receive the widths cached by
  `hudMeasureElement`, not re-measure.
- Phase 3 (agent transform, not helper-only): replicate Lunar R1 / PolyPatcher in
  `FontRenderer.renderStringAtPos` via `ojbs-agent` transformer rules - cache key
  `(text, colour, shadow)`, GL display lists per texture pass, TTL 200 ticks, trim every 50
  ticks, bounded map, invalidate on resource reload. This is the largest text win and the
  largest compatibility risk (OptiFine fast font, unicode pages).

### 6.6 Composite and framebuffer correctness

```java
// In hudCacheEnd, after the HUD runnable:
EXTFramebufferObject.glBindFramebufferEXT(
        EXTFramebufferObject.GL_FRAMEBUFFER_EXT, hudPreviousFbo);
GL11.glEnable(GL11.GL_TEXTURE_2D);
GL11.glBindTexture(GL11.GL_TEXTURE_2D, hudFboTexture);
GL11.glColor4f(1.0f, 1.0f, 1.0f, 1.0f);
GL11.glBlendFunc(GL11.GL_ONE, GL11.GL_ONE_MINUS_SRC_ALPHA);
// one textured quad at (0,0)-(width,height)
```

- Query the previous framebuffer once per frame (`GL_FRAMEBUFFER_BINDING_EXT`) or track it
  around our own binds; restore it, not 0.
- A/B the composite blend against the current `SRC_ALPHA` path on a scene with translucent
  panels and semi-transparent text. Expect the `ONE` path to look correct (no double alpha)
  and the `SRC_ALPHA` path to look darker.
- Keep NEAREST and no depth for the 2D HUD. If HUD item icons (armour, potions) are added,
  revisit depth; Lunar attaches depth.

### 6.7 GL state - stop querying every frame

- Move the 12 `glGet*` calls into a block that runs only when the HUD is actually redrawn,
  or query once when the FBO is created and restore known constants afterwards.
- On blit-only frames set only what the blit needs: blend on with the composite func, texture
  on and bound, colour white, matrix pushed/popped. Restore texture binding and blend function
  to the values the HUD contract expects (`SRC_ALPHA, ONE_MINUS_SRC_ALPHA`).
- `glGet*` can sync the pipeline; 12 per frame at 240 FPS is 2,880 queries/s for no benefit.

### 6.8 Skip drawing earlier

- Keep `mc.m == null` (current screen gate).
- Add `GameSettings.hideGUI` (F1) - `// FILL: hideGUI field is MCP field_74319_N; confirm the 1.8.9 obf name from the runtime mappings`.
- Add `hudHasAnyEnabledElement()` and skip the FBO bind/blit when false and no watermark/Apollo panel.
- Per element, add cheap early outs before `hudMeasureElement`: armor with no pieces, potions with
  no effects, scoreboard with no objective and no rows, team list empty. Today these do the work
  and then set `hudElementVisible = false`.
- Mirror Lunar's night-vision cache bypass only if the visual A/B shows a difference.

### 6.9 What to measure

Counters behind a `hudProfile` flag, logged every 200 frames:

| Counter | What it tells you | Baseline expectation | Target |
|---|---|---|---|
| `hudRedraws` / `hudBlits` | redraw ratio | 20/s redraw, fps/s blits | unchanged or lower |
| `hudGlBegin` per redraw | draw-call count | ~150-300 with 10 elements (7+ per rounded panel, 2 per key box, 1+ per string) | <= 8 (one solid batch, one border batch, font strings) |
| `hudWidthQueries` / hits | cache effectiveness | 200-400 queries/redraw | < 30 misses/s |
| `hudStringBuilds` per element | content churn | 23 per redraw | only changed elements |
| `hudCharsDrawn` | chroma cost | ~1-2k/s | unchanged (look) |
| `hudRedrawNanos` | redraw CPU | 0.5-2 ms [INFERRED] | 0.2-0.7 ms |
| `hudBlitNanos` | composite | 0.02-0.06 ms [INFERRED] | unchanged |
| `hudCacheHits[i]` | per-element reuse | 0 | high for static elements |

In-game A/B on a fixed scene (singleplayer superflat, no entities, 1920x1080, GUI scale 2,
10 HUD elements, 60 s each): direct / FBO 20 Hz / FBO + caches / FBO + caches + batch.
Record average FPS, 1% low, and frame-time p99 from a 512-sample ring. Expected shape
[INFERRED]: direct -> FBO is the biggest jump (HUD cost ~0.3-1.0 ms/frame to ~0.05 ms);
caches cut redraw CPU 40-70%; batching cuts another 20-40% of what remains. The composite
blit is nearly free at 1080p and grows linearly with resolution.

---

## 7. Risk list

| # | Risk | Why it bites | Mitigation |
|---|---|---|---|
| 1 | Stale HUD | Dirty flag misses a content change (cooldowns, notifications, title fade, potion expiry, scoreboard, keystrokes) | Keep the 50 ms fallback redraw until every producer is audited; add a 1 s forced redraw as a backstop |
| 2 | Composite blend change alters look | `ONE` vs `SRC_ALPHA` changes translucent panel brightness | A/B screenshots before shipping; keep the old path behind a flag |
| 3 | Framebuffer restore | Hard-coded 0 breaks shader/OptiFine stacks | Save and restore the real binding |
| 4 | Width cache staleness | Resource pack or unicode-font change keeps old widths | Clear on font instance change + explicit invalidation on resource reload |
| 5 | Batching changes blend order | Overlapping translucent panels | Append in existing draw order; one stream preserves order |
| 6 | Border as quads changes look | Current line loop may render 1 px at any thickness | Side-by-side visual check; quads are the exact 0.5 px Lunar asks for |
| 7 | `glGet*` removal leaves state wrong | Other mods rely on restored state | Keep the restore block; only remove the *queries*, restore known constants |
| 8 | Font display-list transform conflicts | OptiFine fast font, unicode pages, resource reloads | Gate behind the existing transformer rules; fall back to vanilla on mismatch; invalidate on reload |
| 9 | FBO memory / resize churn | 4K = 33 MB; repeated resize recreates texture | Delete on resize (already), budget one FBO, log failure once |
| 10 | No 3D item support in colour-only FBO | Armour/potion icons may need depth | Colour-only for text HUD; revisit depth if icons land |
| 11 | Testing surface | GUI scales 1-4, resize, fullscreen, F1, chat, scoreboard, packs, OptiFine on/off, shaders | Fixed matrix in the PR notes; each box checked once |

---

## 8. Prioritized top 10

Impact H/M/L is HUD frame-time impact; effort S/M/L.

| # | Change | Impact | Effort | Where | Why |
|---|---|---|---|---|---|
| 1 | Composite with `ONE, ONE_MINUS_SRC_ALPHA` and restore the real framebuffer | M | S | `hudCacheEnd` | Correct alpha, no double-darkened panels |
| 2 | Solid-geometry batch (one begin/end per redraw) + precomputed arc table | H | M | `hudQuad`, `hudQuarterDisc`, `hudRoundedRect`, `hudRoundedOutline` | 150-300 begin/end -> a handful; kills 80 trig calls per panel |
| 3 | Text-width cache + per-frame memo + one-char table (no `substring`) | H | S | `hudTextWidth`, `hudDrawText`, `hudDrawLines`, `hudKeyBox` | Removes duplicate measuring and per-char allocation |
| 4 | Stop the 12 `glGet*` queries on blit-only frames | M | S | `drawHud` | Avoids a potential pipeline sync every frame |
| 5 | Per-element measured-line cache keyed by content hash | H | M | `hudMeasureElement`, `hudDrawElement` | Reuses widths and visibility for unchanged elements |
| 6 | FontRenderer string display-list cache via agent transform | H | M | `ojbs-agent` transformer rules, not the helper | Lunar R1 + PolyPatcher both ship it; biggest text win |
| 7 | Adaptive redraw deadline for animated vs static elements | M | S | `drawHud` redraw condition | Minimal HUDs stop redrawing 20x/s; keep 50 ms fallback |
| 8 | Early skip: `hideGUI`, no enabled elements, empty armor/potion/scoreboard/team | M | S | `onFrame`, `hudDrawElement`, `hudMeasureElement` | Stops work before it starts |
| 9 | Borders as triangle quads inside the batch | M | S | `hudRoundedOutline` | Exact thickness, one state instead of line loops |
| 10 | Dirty-rectangle FBO repaint (scissor to changed element union) | M | L | `drawHud` + element rects | Only if redraw CPU stays above budget after 1-9 |

---

## 9. Evidence index and limits

**Read [LOCAL]:** `research/26`, `27`, `36`, `54`, `56`, `58`, `70`; `OjbsHelper.java`
(3,631-line read); `Lunar-Client-Reversal` (`HudElementBase.java`, `HudRenderContext.java`,
`TypedHudRenderer.java`, `HudElementRegistryImpl.java`, `RenderCache.java`,
`FontRendererCacheMixin.java`); `PolyPatcher` (`HUDCaching.java`, `GuiIngameMixin_HUDCaching.java`,
`GuiIngameForgeMixin_HUDCaching.java`, `FontRendererMixin_Optimization.java`,
`FontRendererHook.java`, `EnhancedFontRenderer.java`, `PatcherConfig.java`);
`OneConfig` (`HudManager.kt`, `Hud.kt`, `TextHud.kt`, `LegacyHudRenderer.kt`, `OneConfig.java`);
`EvergreenHUD` (`CachedTextHud.kt`, `FpsHud.kt`, `GenericNumberHud.kt`, `SpacedTextHud.kt`);
`Chatting` (`ChatWindowHud.kt`); `DataStorageV2` 1.8.9 bundle manifests.

**Limits.**
- No in-game benchmark; all frame-time numbers are [INFERRED] with the basis stated.
- Lunar source is the 2.22.35 snapshot, not the installed 2.23.41; the HUD cache path is a
  legacy feature and is [INFERRED] unchanged, but not verified against 2.23.41.
- OneConfig's `CapturingRenderer` is in the external `polycompose` dependency and was not
  read; its retained-command nature is [INFERRED] from `HudManager`'s `append`/`sameState`/
  `valid` usage.
- PolyPatcher is CC BY-NC-SA 4.0 with LGPL portions: read its ideas, do not copy code into a
  distributed build without accepting the licence.
- VanillaHUD source was not cloned; only its manifest and changelog summary.
- No visual A/B was run; blend and border changes need one.
