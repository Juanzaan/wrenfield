# 96 - Lunar mod-menu render bridge (font atlas, dynamic widgets, pose, in-game wrapper)

Read-only research. Scratch work in `%TEMP%\swarm\menu-bridge\`; no existing research doc or
repo code was modified except the helper integration in
`java/ojbs-helper/src/ojbs/ingame/Boot.java`. Inputs: doc 64's inline spike source, the Lunar
classes and 1.8.9/legacy jars, and the extracted assets under
`java\ojbs-helper\assets\lunar-gui`.

Tags: **[LOCAL]** = observed running in this session; **[INFERRED]** = deduced from bytecode
or call sites, not observed.

---

## 1. Verdict

**The Lunar mod menu now renders its real panels, tab strip, search field, footer buttons and
real font glyphs into the offscreen LWJGL 2 context [LOCAL].**

Output: `%TEMP%\swarm\menu-bridge\menu-full.png` (854x480, 14,144 bytes, magenta
`0xFFFF00FF` clear colour).

| Metric | Doc 64 baseline | Doc 96 bridge |
|---|---:|---:|
| Non-background pixels | 804 | **151,259** |
| Unique colours | 229 | **1,273** |
| Fill / gradient / text / blit draw calls | 5 / 0 / 0 / 134 | 5 / 0 / 0 / 25 |
| Dynamic widget draw calls (`submitDynamic`) | 0 | **345** |
| Pose stack calls | 110 | 390 |
| Texture allocations (`texAlloc`) | 0 | **68** |
| Texture uploads (`texUpload`) | 0 | **68** |
| Glyph placeholder fills | 17,408 across 17 fonts | **0 across 17 fonts** |
| Fonts loaded through `aloxkudezxyayy` | never | **17 / 17** |
| Warm-up passes | NPE x4 (null glyph page) | **OK x4** |

Visible in `menu-full.png`: the 492x303 panel centred at (181, 88), the header with the Lunar
logo and "LUNAR CLIENT" text, the header action title, the close `X` button, the 5 category tab
buttons, the two small grid/spacer icon buttons, the search field, the left navigation column,
the three footer buttons (profile sharing / save / import), and real glyphs everywhere text is
drawn. A crop check of the header text region (x 185..480, y 95..125) contains thousands of
non-background, non-panel glyph pixels and the text is legible at native size.

**Round 2 (this pass)** exercised every renderer path the menu root does not reach and all
checks pass:

```
SELFTEST graphPx=107 itemPx=552 tipPx=3200 pipPx=8400 bgra=2 pose3d=5 items=3 tips=1 deferred=1 pip=1
SELFTEST CHECKS bgra=PASS quat=PASS xrot=PASS zrot=PASS yrot=PASS qaxis=PASS pop=PASS
```

The selftest scene (`bridge-selftest.png`, 854x480) has 16,502 non-background pixels and 254
unique colours. `menu-full.png` is 14,144 bytes; the menu pass is 151,259 non-background
pixels / 1,273 unique colours (the unique-colour count moved from 1,400 because the resource
manager now serves the real classpath icons instead of a white fallback).

**What still does not render: the mod-list rows in the content area.** They are built from
`rcbefujmxdxvps.rinmafwnklutqs(ymcojylhbgyccw.class)` (Lunar's mod-config manager), and that
manager's constructor cannot complete in the offscreen harness because it instantiates every
feature against live game registries. The exact chain and every platform dependency is in
section 6.1: it is not bridge data and cannot be seeded from Lunar's config JSON alone.

---

## 2. Reproduction

Scratch directory: `%TEMP%\swarm\menu-bridge\`.

```
src\MenuPixels.java
src\org\junit\Harness.java
run.ps1          (doc 64 runner pointed at menu-bridge instead of menu-pixels)
menu-full.png    (copy of the final menu.png)
bridge-selftest.png
```

Run:

```powershell
powershell -ExecutionPolicy Bypass -File "$env:TEMP\swarm\menu-bridge\run.ps1"
```

Expected tail:

```
SEEDED pipelines=35 maps=45
SEEDED com.moonsworth.lunar.dqzijtbjmcqnnv.fahpcbegjwhcpj.uczlgmymontqqk
FONTS LOADED: 17 / 17
warmup pass 0..3: OK
GLYPH PLACEHOLDERS FILLED: 0 across 17 fonts
RENDER OK
draw calls: fill=5 gradient=0 text=0 blit=25 pose=390 dynamic=345 graph=0 texAlloc=68 texUpload=68
NON-BACKGROUND PIXELS: 151259 / 409920
UNIQUE COLOURS: 1273
SELFTEST graphPx=107 itemPx=552 tipPx=3200 pipPx=8400 bgra=2 pose3d=5 items=3 tips=1 deferred=1 pip=1
SELFTEST CHECKS bgra=PASS quat=PASS xrot=PASS zrot=PASS yrot=PASS qaxis=PASS pop=PASS
```

The script compiles `src\MenuPixels.java` and `src\org\junit\Harness.java` with `--release 8`
and runs `org.junit.Harness` against the Lunar jars, the 1.8.9 jar and LWJGL 2.
`menu.pixels.dir` points output at the scratch directory, so `menu.png`, `menu-full.png`
and `bridge-selftest.png` are written there.

---

## 3. Exact bridge services found in bytecode

The menu is drawn through Lunar's own `ozjbauwgdiyvzb` context (`nizdlfnttqxnlg` subclass),
which forwards every primitive to the platform renderer `jaulzgjknckmal`. The important
services and their real signatures:

| Service | Exact class / method | Role |
|---|---|---|
| Renderer bridge | `com.moonsworth.lunar.dqzijtbjmcqnnv.kqsgbmqrcnszsl.rkpqyrmmjgnvwb.jaulzgjknckmal` | `bridge$fill$v1_20_0`, `bridge$fillGradient$v1_20_0`, `bridge$scissor$1_20_0`, `bridge$stopScissor$1_20_0`, `bridge$scissorAbsolute$v1_21_6`, `bridge$peekScissor$v1_21_6`, `bridge$blit$v1_21_6`, `bridge$blit$v1_20_0`, `bridge$drawString$v1_20_0`, `bridge$drawStringNoBidi$v1_20_0`, `bridge$getPoseStack`, `bridge$submitDynamic$v1_21_6`, `bridge$submitGraph$v1_21_6` |
| Pose stack | `...etvgfrwkhqrlth.mbwxxfkrtejpmo.dsyiemeufrjqiy` | `bridge$pushPose`, `bridge$popPose`, `bridge$translate(double,double,double)`, `bridge$scale(float,float,float)`, `bridge$rotate(float,float,float)`, `bridge$rotateDegrees(float,float,float)`, `bridge$loadIdentity`, `bridge$clear` |
| Texture object | `...tlvrtqfpxbycdb.usxbcbtqlefeok.dmrfjjjcbskmfx` (extended by `grsqoxrvzjcdla`) | `bridge$allocate(boolean,boolean,int,int,nvsrhtpsgymfzb,boolean,boolean)`, `bridge$upload(int,int,int,int,int[])`, `bridge$uploadBgra(int,int,int,int,ByteBuffer,int,int,int)`, `bridge$setFilter(boolean,boolean)`, `bridge$release()`, `bridge$getGlTextureId()` |
| Texture manager | `...usxbcbtqlefeok.cwhvusmysrterc` | `bridge$getTexture`, `bridge$loadTexture`, `bridge$bindTexture`, `bridge$deleteTexture`, `bridge$readTexture`, `bridge$loadCustomTexture(fqdfmzespimhyp, vmmfzmdkxuumvt)`, `bridge$getDynamicTextureLocation`, `bridge$getTextureMap` |
| Atlas uploader | `...usxbcbtqlefeok.yhfjgerbrmdhts` stored in `fahpcbegjwhcpj.uczlgmymontqqk`, getter `fahpcbegjwhcpj.srvuwbkgrdqkzd()` | `iredsmeezutynl(xhskivqaavsddp decoded, dmrfjjjcbskmfx texture)`; `jrqrkivivttjib(int,int,int)` |
| Atlas builder | `com.moonsworth.lunar.client.bhpewoijxhvutg.jerkmdnjhrjkte.yinisaxwlseqyh.pyxwpjcioadmub` | builds 1048-wide glyph pages; acquires `Semaphore itxrrzhkgffkee`; calls `fahpcbegjwhcpj.srvuwbkgrdqkzd().iredsmeezutynl` |
| Font base | `...jerkmdnjhrjkte.yinisaxwlseqyh.nelvhugjtbeosi` and `puvgbcstzksfxn` | `aloxkudezxyayy()` loads the TTF and starts the default page sync (`thgrcosujdbzhq(..., bl3=true)`) then bold/italic/italic-bold pages async (`bl3=false`) |
| Font text path | `...jerkmdnjhrjkte.yinisaxwlseqyh.gsswwfcqegmtqg` (modern `hvpxgmvehaafzb`) | emits glyph quads through `nizdlfnttqxnlg.offzmztiswvfir(aerykxgimdbxzo.ypeztvxzittowt.get(location), location, x, y, w, atlasHeight, Consumer<azugbvfyqgoesq>)` |
| Vertex consumer | `...tlvrtqfpxbycdb.nybxyniccmstbj.youhtxgafxknht.azugbvfyqgoesq` | `jblildrwphnsex(x,y,z)`, `ibfwdtgmhbevaq(u,v)`, `sicgjtebbudlyq(r,g,b,a)` / `lczxriwgtxhupo(argb)`, `oxqbmilipamoxj()` (commit vertex) |
| Pipelines | `...tlvrtqfpxbycdb.rmlrjopgeicwcm` and the 35 pipeline + 45 render-type-map fields of `...nybxyniccmstbj.mquwciiagbmeat.aerykxgimdbxzo` | `bridge$getRenderPipeline()` returns the `ffsypedrydjumu` shader pipeline; `bridge$getName()` names it (`lunar_gui_triangles`, `lunar_gui_quads`, ...) |
| Screen wrapper | `fahpcbegjwhcpj.dcimwkxwvahmke().afasfiixlowaxu(viyeftxhtqjajc)` | wraps a Lunar screen in the GuiScreen adapter `yymypbqnkqzdbp`; native open path in `weaqwstgosdgnx` and `hsacoqhtwdxurc` always wraps before `bridge$displayScreen` |

The failure in doc 64 was never GL. It was two missing bridge halves:
1. `fahpcbegjwhcpj.uczlgmymontqqk` was a generic no-op proxy, so `pyxwpjcioadmub` uploaded into
   nothing and the `.thenAccept` callbacks never filled the real glyph entries.
2. `bridge$submitDynamic$v1_21_6` and `bridge$submitGraph$v1_21_6` were no-ops in the GL proxy,
   so every rounded rectangle / shadow / glyph quad emitted by the vertex consumer vanished.

---

## 4. Stubs implemented in the spike

### 4.1 Font-atlas uploader (`yhfjgerbrmdhts`)

- Seed `fahpcbegjwhcpj.uczlgmymontqqk` with a proxy implementing `iredsmeezutynl`.
- `uploadDecoded(decoded, texture)` reads `getWidth()`, `getHeight()`,
  `yvagdyzxneskyx()` (ARGB `int[]`), allocates a real GL texture if needed, converts to RGBA
  and calls `glTexImage2D(..., GL_RGBA, w, h, ...)`.
- Fixes a latent doc-64 bug: `uploadTexture(provider, location)` called
  `textureObject(customTexTypeRef, location)` while `customTexTypeRef` was still `null` on the
  first call (`makeTextureManager` never set it). That produced
  `NullPointerException: Cannot invoke "Class.getMethods()" because "intf" is null` inside
  `Proxy$ProxyBuilder`; setting `customTexTypeRef = customTexType` in `makeTextureManager`
  fixed it.
- Font pages are built lazily: the spike calls `aloxkudezxyayy()` on every font obtained from
  `ouhvuxxouywikl.ktfvvrktzqostu()`'s map values. Each call loads the default page
  synchronously and schedules three async pages (bold / italic / italic-bold) on
  `pyxwpjcioadmub.executor()`, which posts the upload runnable to the main thread through
  `rmpxmvxuczlgol.ejsqdeddtzlvpg` -> `mc.bridge$submit(runnable)`.
- `mc.bridge$submit` in the spike queues runnables into `MAIN_QUEUE`; `drainMainQueue()` runs
  them on the GL thread. Without pumping this queue between fonts, the atlas semaphore
  deadlocks (an async raster task holds the permit while its upload waits for the main
  thread, and the main thread blocks in `acquireUninterruptibly` loading the next font).
  With the pump, all 68 pages (17 fonts x 4 faces) upload cleanly.
- `System.exit(0)` is required after `Display.destroy()`: `rmpxmvxuczlgol.mnodtoklyczgor()`
  creates non-daemon `lunar-background-task-*` threads that otherwise keep the JVM alive after
  main returns.

### 4.2 Texture object / texture manager

Corrected the proxy against the real `dmrfjjjcbskmfx` defaults:

- `bridge$allocate(boolean, boolean, int w, int h, nvsrhtpsgymfzb format, boolean, boolean)`:
  allocates a GL texture, sets LINEAR filters and CLAMP wrap, records `{w,h}` in `TEX_DIM`,
  increments `texAlloc`.
- `bridge$upload(int level, int x, int y, int ?, int[] data)`: real signature is 4 ints + `int[]`;
  the old proxy expected 6 args. Uploads full-width rows derived from `data.length / width`.
- `bridge$setFilter(boolean, boolean)`: real signature is two booleans (NEAREST vs LINEAR).
- `bridge$uploadBgra`, `getCustomTexture` / `bridge$setCustomTexture`, `delegateTo`,
  `bridge$release`, `bridge$getGlTextureId` implemented.
- Texture manager: `bridge$readTexture` returns the cached texture proxy;
  `bridge$deleteTexture` drops the GL id, proxy, dimensions and provider mapping;
  `bridge$loadCustomTexture` creates the proxy, stores the provider, runs
  `jhuypmzfluuryg(repo, tex)` and returns it.

### 4.3 Pose stack

`dsyiemeufrjqiy` is now a real 2D affine stack:

- `[m00 m01 m02; m10 m11 m12]`, identity default; push clones, pop restores.
- `bridge$translate` post-translates; `bridge$scale` scales rows; `bridge$rotate` /
  `bridge$rotateDegrees` multiply by the Z rotation; `bridge$loadIdentity` / `bridge$clear`
  reset.
- `fill`, `gradient`, `drawTex`, `drawText` quads and dynamic vertices all pass through
  `tp(x, y)` before the `H - y` flip. Before this, widgets that call
  `ctx.push(); ctx.nxqujoqbdenuva(...)` drew at untransformed coordinates.

### 4.4 `bridge$submitDynamic$v1_21_6`

Signature: `(ffsypedrydjumu, fqdfmzespimhyp location, double x, double y, double w, double h,
Consumer<azugbvfyqgoesq>)`.

- A dynamic proxy implements `azugbvfyqgoesq`: records position
  (`jblildrwphnsex`/`odfjvuadmsafav`/`bqkzfeofakvrul`/`corwackabokfcv`/`dcwnrqofzewlbq`),
  UV (`ibfwdtgmhbevaq`), colour (`sicgjtebbudlyq` / `lczxriwgtxhupo` / `attxixibvhyesw`), and
  appends one vertex per `oxqbmilipamoxj()`. Chain methods return the proxy; `qprmijzqjnoemp`
  resets state.
- After the consumer runs, vertices are replayed with `glBegin(mode)`:
  - `location != null` -> textured `GL_QUADS` bound to `textureId(location)` (font glyphs,
    images). UV `v` is flipped (`1 - v`) because the decoded atlas rows land at `v=0` bottom
    in this immediate-mode pipeline (observed upright only with the flip).
  - `location == null` -> solid colours; mode chosen from the pipeline tag
    (`lunar_gui_triangles` / `lunar_gui_quads` / `lines`), field-name table, or vertex count.
- `aerykxgimdbxzo` is seeded with distinct tagged proxies: 35 `rmlrjopgeicwcm` pipeline
  fields and 45 `dgjlpyqwwqrykg` render-type maps. `bridge$getRenderPipeline()` returns a
  unique token mapped to the field name so `submitDynamic` can tell triangles from quads.
  Without distinct tokens every field shared one cached stub proxy and the mode was unknown.
- This single change produced all rounded panels, shadows, separators and every glyph quad
  (345 dynamic calls in the final pass).

### 4.5 `bridge$submitGraph$v1_21_6` and scissor

- `submitGraph(int x, int y, int[] values, int height, int width, int color)`: bounded line
  graph; clamps `width` to `values.length`, scales each value by the max, draws `GL_LINES`.
  Not exercised by the mod-menu root (`graph=0`), covered by the round-2 selftest (4.8).
- `bridge$scissorAbsolute$v1_21_6(int x, int y, int w, int h)`: sets GL scissor directly.

### 4.6 Orientation and texture blits

Doc 64's `upload(BufferedImage)` wrote rows bottom-up, while `drawTex` mapped the top vertex
to `v=0`; icons and any blit PNG were upside-down. With the pose stack and glyph path active
the default font page also rendered inverted. The spike now uses:
- `upload(BufferedImage)`: flipped row upload; `drawTex` maps top vertex to `v1` and bottom to
  `v0` (swap-v in the quad); `drawQuad` (AWT fallback text) likewise.
- `uploadDecoded(int[])`: natural row upload; dynamic textured quads use `1 - v`.
Both paths now render upright; verified in the header crop ("LUNAR CLIENT" and the Lunar
crest are upright, legible, and unmirrored).

### 4.7 Glyph placeholder fallback

`fillGlyphs()` still runs after the warm-up passes and reports
`GLYPH PLACEHOLDERS FILLED: 0 across 17 fonts`, proving every glyph entry came from the real
atlas pages rather than the AWT placeholder.

### 4.8 Round-2 selftest coverage

`selfTest(rendererType, gl, poseType, customTexType)` runs after the menu capture into a cleared
framebuffer and drives each path the mod-menu root never reaches, then reads pixels back:

| Path | Exercise | Result |
|---|---|---|
| `bridge$submitGraph$v1_21_6` | 9 values, 120x120, colour `0xFF00E000` | 107 non-background px in the graph region (`GRAPH_CALLS=1`) |
| `bridge$drawItem$1_20_0` / `bridge$drawItemSharp$v1_21_6` / `bridge$drawItemDecorations$1_20_0` | item-stack proxy with `bridge$getStackSize()=16` at (200,40) and (220,40) | 552 px in the item region, stack count drawn |
| `bridge$setTooltipForNextFrame$1_21_6` + `bridge$renderDeferredElements$1_21_6` | two-line tooltip at (300,60), then deferred flush | 3,200 px; `tips=1 deferred=1`; queue cleared |
| `bridge$submitPictureInPicture$v1_21_6` | 120x70 frame at (40,200) with a no-op consumer | 8,400 px; `pip=1` |
| `bridge$uploadBgra` (full) | 32x32 red BGRA at (0,0), stride 128 | `bgraPx=0xFFFF0000` at (202,202) |
| `bridge$uploadBgra` (partial, skip/stride) | 16x16 green block from a 24x24 source at (4,4), target (8,8), `skipPixels=4`, `skipRows=4`, `strideBytes=96` | `partialPx=0xFF00FF00` at (216,216); `BGRA_UPLOADS=2` |
| Pose Z rotation | `push; translate; mulPose(Quaternionf rotationZ 90); fill; pop` | yellow/green pixel checks pass |
| Pose X rotation | `push; translate; rotateDegrees(60,0,0); fill; pop` | `xrot=PASS` |
| Pose Y rotation | `push; translate; rotateDegrees(0,90,0); tp(10,0)` | maps to (100,50): X collapses into depth, `yrot=PASS` |
| Quaternion about an arbitrary axis | `push; translate; mulPose(rotationAxis(90, 1,1,0)); tp(10,0); pop` | maps to (105,55) as Rodrigues predicts, `qaxis=PASS` |
| Push/pop restore + depth | `push; translate(0,0,7); tp3 z; pop; tp(0,0)` | depth 7 inside, identity restored after pop, `pop=PASS` |

Full line: `SELFTEST CHECKS bgra=PASS quat=PASS xrot=PASS zrot=PASS yrot=PASS qaxis=PASS pop=PASS`.
The pose stack now carries a full 4x4 matrix; `bridge$mulPose(Quaternionf)` converts via
`x,y,z,w` getters (the spike compile classpath has no JOML), and Euler rotations multiply X, then
Y, then Z.

---

## 5. What has to exist in the real runtime (vs spike-only)

The spike's stubs exist only because the offscreen harness boots Lunar classes without
Lunar's platform bootstrap. **No stub classes are transferred into `ojbs-helper`.** In the
real game the following platform services are already supplied by Lunar's 1.8.9 legacy layer:

| Bridge service | Real runtime provider | Why Boot does not implement it |
|---|---|---|
| Font-atlas uploader `yhfjgerbrmdhts` | `fahpcbegjwhcpj.uczlgmymontqqk`, installed by Lunar; legacy implementation `com.moonsworth.lunar.legacy.wrapper.ylnphcspucmvrc.rsuabfttvtkjku.ksgdeccasxsnkh.vmnppovshalgmn` (uses `TextureUtil.allocateTexture` + `bridge$uploadTextureSub`) | Runs in the live GL context against real textures; nothing for the helper to add |
| Renderer `jaulzgjknckmal` (fill / gradient / blit / scissor / drawString / submitDynamic / submitGraph) | 1.8.9 legacy platform renderer selected by `weaqwstgosdgnx` (`qteqjajenlxfna` / buffer source path) | The real screen already uses the platform's own renderer |
| Pipelines `rmlrjopgeicwcm`, maps `dgjlpyqwwqrykg` | Initialised by Lunar bootstrap via `aerykxgimdbxzo.jqaihcchcdmwuq()` (real shader pipelines + render-type cache) | Real bootstrap supplies real pipelines; seeding is spike-only |
| Pose stack `dsyiemeufrjqiy` | Platform implementation supplied by the legacy renderer wrapper | Real stack carries Minecraft pose transforms |
| Main-thread task queue | `kewlwgzrxblseh.bridge$submit(Runnable)` -> Minecraft `addScheduledTask` | Real game already pumps it |
| Font TTF / asset resources | `kewlwgzrxblseh.bridge$getResourceManager()` / `getMcDefaultResourcePack()` | Real resource packs; spike classpath fallback only |

### `Boot.java` changes

File: `java/ojbs-helper/src/ojbs/ingame/Boot.java` (Java 8, no new classes, never throws).

1. `openLunarMenu` now falls back to `bridge$getCurrentScreenOrRewind()` when
   `bridge$getCurrentScreen()` returns null (playing in-world has no open screen), keeping the
   old null check and fallback to `OjbsScreen`.
2. New `wrapLunarScreen(loader, screen)` helper calls, reflectively,
   `fahpcbegjwhcpj.dcimwkxwvahmke().afasfiixlowaxu(screen)` (`hgdaycbdwtbxyh.afasfiixlowaxu(viyeftxhtqjajc)`)
   to obtain the `GuiScreen` adapter (`yymypbqnkqzdbp`), and passes that adapter to
   `bridge$displayScreen(unvfyvqjemomyl)`.
   - Why: the 1.8.9 Minecraft bridge's `bridge$displayScreen` does
     `this.displayGuiScreen((GuiScreen) unvfyvqjemomyl2)`. `sexwudjluyhhpl` is not a
     `GuiScreen`; passing it raw throws `ClassCastException`. Lunar's own open paths
     (`hsacoqhtwdxurc` pause button, `rgdjrleycmnizx` service path) always wrap with
     `afasfiixlowaxu` first.
   - If the handle or `afasfiixlowaxu` is missing, the helper returns the raw screen so the
     previous behaviour still runs.
3. `initGui()` is triggered by the display wrapper's `setWorldAndResolution`; the existing
   reflective `screen.init()` call after display then lays out the root at 492x303.

Build check: `Boot.java` compiled standalone with
`javac --release 8` -> `Boot.class` and `Boot$ByteLoader.class` major 52. Round 2 re-ran the full
helper build when the tree was clean:
`powershell -ExecutionPolicy Bypass -File java\ojbs-helper\build.ps1` ->
`OK: 6 class file(s), all major 52 (Java 8)`, refreshing
`java/ojbs-helper/out/ojbs/ingame/Boot.class` and `Boot$ByteLoader.class`.

---

## 6. Remaining gaps

| Gap | Detail |
|---|---|
| Mod-list rows empty in the spike | `rdlpmogbrpgzma.jlxxjdghzgfjgz()` reads `rcbefujmxdxvps.rinmafwnklutqs(ymcojylhbgyccw.class)`; the manager cannot be constructed offscreen. Full chain in 6.1. |
| Other manager-driven pages | Settings/waypoints/staff pages and profile buttons read stubbed managers (language strings loaded from `lang/lunar/en_US`, so labels render, but values differ from a real session). |
| `bridge$submitEntity` / `bridge$blitGuiSprite` | Still default no-ops; not exercised because they need a live entity render dispatcher / GUI sprite atlas. `submitGraph`, items, tooltips, deferred and PIP are now covered (4.8). |
| Pose `bridge$setPose` / `bridge$copy` / `bridge$last` | Not modelled beyond returning the proxy; the menu path uses only push/pop/translate/scale/rotate/mulPose. |
| AWT fallback text (`drawText`) | Still renders via a Java2D texture when the platform calls `bridge$drawString*`; real text goes through the dynamic glyph path, so `text=0` in this pass. |

### 6.1 Mod-list investigation (`ymcojylhbgyccw`, exact chain)

The mod list is `rdlpmogbrpgzma.jlxxjdghzgfjgz()`, which does
`rcbefujmxdxvps.rinmafwnklutqs(ymcojylhbgyccw.class)` and iterates the manager. The manager is a
`rlgophwzdyzdhy<wlqmpowqqreyyo>` (abstract feature manager) whose constructor walks a service
registry and instantiates every feature:

1. `ymcojylhbgyccw.<init>` -> `lswegndsayogmp.<init>` ->
   `rlgophwzdyzdhy.jfrmjhzmxeoqhc()` -> `ymcojylhbgyccw.suvijuiyuaaqsp()`.
2. `suvijuiyuaaqsp()` loads `puvcbrhkvfoofp` providers through `tarlorrxqmglui.mzwmagbwhuqkgv`
   (`ServiceLoader`; 14 providers listed in
   `META-INF/services/com.moonsworth.lunar.client.szqtukmelnhzeu.puvcbrhkvfoofp` inside
   `lunar.jar`), then calls `Supplier.get()` on every registered feature and puts the result in
   the manager map. One feature throwing aborts the whole manager.

Each successive NPE, and what it needed:

| # | Frame | Missing platform data | Spike status |
|---|---|---|---|
| 1 | `rryjgwqvmdohei.pabvwscpgdvnli` | `fahpcbegjwhcpj.lymfpobcqipuaz().bridge$getGameSettings().bridge$getKeyBindings()` returns `oocxjjxnmtmxjq[]`, the stub returned `null` | fixed: generic stubs return an empty array for array return types |
| 2 | `bcnoqehvchornh.fmgllcmwopggbe` | `inbrlcbzrsvdpb` version constants, assigned by `fwhuthfvcmyekr(Path)` from `versions.conf` (in `genesis-0.1.0-SNAPSHOT-all.jar`) | fixed: spike calls `fwhuthfvcmyekr(null)`; `get("1.8.9")` -> `v1_8` |
| 3 | `xkmnnyvdvwrhmi$mdsjqpgrogemlf.tauekziczfvwer` | `fahpcbegjwhcpj.getMinecraftVersion()` -> `hgdaycbdwtbxyh.getMinecraftVersion()`, which the handle proxy answered with `null` | fixed: handle proxy returns `v1_8` |
| 4 | `iwrbcyvtomgnlw.updateNametagPrefixLang` | `Ref.client()` (the `nmdiuynbtceezw` client singleton); a direct seed throws `IllegalStateException: Lunar is already initialized` | the singleton already exists by then; failure moved on |
| 5 | `iwrbcyvtomgnlw.vqkpcoubljpkwp` | `Ref.mc().bridge$getResourceManager().bridge$getResource(lunar:hypixel/bedwars_levels_format.json).bridge$getInputStream()`; the stub resource returned a null stream | fixed: resource repo now serves `assets/<domain>/<path>` from the classpath (the file exists in `lunar.jar`) |
| 6 | `uaebbnzervpafu.efippddtwleopz.<clinit>` | `fahpcbegjwhcpj.jzipldmpaublsk()` (item-model registry `mmczsclmtrdnig`) was null | partially fixed: `fgeufvqlrkgznt` seeded with a stub instance |
| 7 | `qintxgtpbzfawc.<clinit>` -> `bdnjzuktxfgonu.lskpdigquwhran.<init>` | `this.fudpmmmolmyzjk` null, then `bridge$setItemDamage(int)` on it: an item stack that should come from the item registry | **still blocked** |

The final blocker is item data, not config: the seeded `mmczsclmtrdnig` has empty maps (its
fields are defaulted), so every item lookup returns `Optional.empty()` and the feature gets a
null stack. Real entries are built from the running 1.8.9 `Item.itemRegistry` / model data.

Other features in the same pass touch `Ref.mc()`, `Ref.client()`, keybind objects from the live
`GameSettings`, and other game singletons during their constructors - a failure surface that
moves one class deeper with each seed.

**Where the mod data actually comes from.** The checked-out Lunar install has the config:
`~/.lunarclient/settings/game/Default/mods.json` (8,825 bytes),
`~/.lunarclient/settings/game/features.json`, and per-mod files under `mods/`. But the manager
applies those through `rlgophwzdyzdhy.load()/init()` **after** construction; the constructor
itself never reads them. They cannot satisfy any of rows 1-7.

**Conclusion:** the mod-list rows cannot be seeded from the checked-out Lunar config classes.
They need the in-game runtime (client singleton, item registry, keybind array, resource manager,
version registry), or a far larger platform fake than the render bridge. Bypassing it by
Unsafe-allocating the manager and hand-filling its feature map would fabricate rows rather than
seed real data, so it was not done.

---

## 7. In-game verification recipe

1. Build the helper: `powershell -ExecutionPolicy Bypass -File java\ojbs-helper\build.ps1`
   (expect 6 classes, major 52; `Boot`, `Boot$ByteLoader`, `OjbsHelper`, `OjbsScreen`,
   `OjbsWorld`, `ojbs.Hooks`).
2. Launch Lunar 1.8.9 with the agent/helper attached and confirm the log line
   `[ojbs-helper] Boot ready (...)`.
3. Join a world, open the pause menu (so `bridge$getCurrentScreen()` is non-null) or use the
   Lunar main-menu button, then press RSHIFT. `Boot.openMenu` tries `openLunarMenu` first.
4. In the game log check there is no
   `Boot.openLunarMenu open failed, falling back to the ojbs screen` line. If it appears, read
   the first line: a `ClassCastException` means the platform wrapper was absent
   (`afasfiixlowaxu`), a `NoSuchMethodException` means the Lunar release renamed the
   obfuscated classes (update the `LUNAR_*` constants in `Boot.java`).
5. Expected visual: a 492x303 centred panel (scaled to the GUI scale) with header "LUNAR
   CLIENT", the close `X`, the 5 tab buttons, search field, left nav column, real font glyphs,
   and (in a real session) the mod rows populated in the content area.
6. Exercise input through the wrapper: click tabs, type a search query, click the close `X`;
   the previous screen must be restored. If input does not reach the Lunar screen, check that
   the wrapper (`yymypbqnkqzdbp`) is what was passed to `bridge$displayScreen` — the raw
   `sexwudjluyhhpl` cannot be cast to `GuiScreen` by the 1.8.9 bridge.
7. If the helper falls back to `OjbsScreen` three times, `MAX_LUNAR_MENU_FAILURES` disables
   further Lunar attempts for the session; restart the session after fixing names.

---

## 8. Source excerpts

### 8.1 Font uploader and decoded texture upload (`MenuPixels.java`, scratch)

```java
static Object makeUploader(Class<?> uploaderType) {
    return Proxy.newProxyInstance(loader, new Class<?>[]{uploaderType}, (p, m, a) -> {
        if (m.getName().equals("iredsmeezutynl")) { uploadDecoded(a[0], a[1]); return null; }
        Class<?> ret = m.getReturnType();
        if (ret == boolean.class) return false;
        if (ret == int.class) return 0;
        return null;
    });
}

static void uploadDecoded(Object data, Object tex) {
    try {
        if (data == null || tex == null) return;
        int w = (Integer) data.getClass().getMethod("getWidth").invoke(data);
        int h = (Integer) data.getClass().getMethod("getHeight").invoke(data);
        int[] px = (int[]) data.getClass().getMethod("yvagdyzxneskyx").invoke(data);
        Object loc = TEX_LOC_BY_OBJ.get(tex);
        if (loc == null || px == null || w <= 0 || h <= 0) return;
        int id = TEX_IDS.getOrDefault(loc, 0);
        if (id == 0) {
            id = GL11.glGenTextures();
            GL11.glBindTexture(GL11.GL_TEXTURE_2D, id);
            GL11.glTexParameteri(GL11.GL_TEXTURE_2D, GL11.GL_TEXTURE_MIN_FILTER, GL11.GL_LINEAR);
            GL11.glTexParameteri(GL11.GL_TEXTURE_2D, GL11.GL_TEXTURE_MAG_FILTER, GL11.GL_LINEAR);
            GL11.glTexParameteri(GL11.GL_TEXTURE_2D, GL11.GL_TEXTURE_WRAP_S, GL11.GL_CLAMP);
            GL11.glTexParameteri(GL11.GL_TEXTURE_2D, GL11.GL_TEXTURE_WRAP_T, GL11.GL_CLAMP);
            TEX_IDS.put(loc, id);
            TEX_DIM.put(loc, new int[]{w, h});
            TEX_ALLOCS++;
        }
        GL11.glBindTexture(GL11.GL_TEXTURE_2D, id);
        ByteBuffer buf = BufferUtils.createByteBuffer(w * h * 4);
        for (int i = 0; i < w * h; i++) {
            int argb = px[i];
            buf.put((byte) ((argb >> 16) & 0xFF));
            buf.put((byte) ((argb >> 8) & 0xFF));
            buf.put((byte) (argb & 0xFF));
            buf.put((byte) ((argb >> 24) & 0xFF));
        }
        buf.flip();
        GL11.glTexImage2D(GL11.GL_TEXTURE_2D, 0, GL11.GL_RGBA, w, h, 0,
                GL11.GL_RGBA, GL11.GL_UNSIGNED_BYTE, buf);
        TEX_UPLOADS++;
    } catch (Throwable t) { }
}
```

### 8.2 Seeding the uploader and tagged pipelines (`MenuPixels.render`)

```java
String aery = "com.moonsworth.lunar.dqzijtbjmcqnnv.kqsgbmqrcnszsl.tlvrtqfpxbycdb.nybxyniccmstbj.mquwciiagbmeat.aerykxgimdbxzo";
seedStaticInterfaces(aery);
seedPipelines(aery);
Class<?> uploaderType = Class.forName(
        "com.moonsworth.lunar.dqzijtbjmcqnnv.kqsgbmqrcnszsl.tlvrtqfpxbycdb.usxbcbtqlefeok.yhfjgerbrmdhts", true, loader);
setStatic("com.moonsworth.lunar.dqzijtbjmcqnnv.fahpcbegjwhcpj", "uczlgmymontqqk", makeUploader(uploaderType));
```

### 8.3 Dynamic vertex replay (`MenuPixels.submitDynamic`, condensed)

```java
Object builder = Proxy.newProxyInstance(loader, new Class<?>[]{azuTypeRef}, (p, m, a) -> {
    switch (m.getName()) {
        case "jblildrwphnsex": pos[0] = ((Number) a[0]).doubleValue(); pos[1] = ((Number) a[1]).doubleValue(); pos[2] = ((Number) a[2]).doubleValue(); return p;
        case "ibfwdtgmhbevaq": st[4] = ((Number) a[0]).floatValue(); st[5] = ((Number) a[1]).floatValue(); hasUv[0] = true; return p;
        case "sicgjtebbudlyq": st[0] = ((Number) a[0]).floatValue()/255f; st[1] = ((Number) a[1]).floatValue()/255f;
                               st[2] = ((Number) a[2]).floatValue()/255f; st[3] = ((Number) a[3]).floatValue()/255f; return p;
        case "lczxriwgtxhupo": int c = ((Number) a[0]).intValue();
                               st[0] = ((c >> 16) & 0xFF) / 255f; st[1] = ((c >> 8) & 0xFF) / 255f;
                               st[2] = (c & 0xFF) / 255f; st[3] = ((c >> 24) & 0xFF) / 255f; return p;
        case "oxqbmilipamoxj": verts.add(new float[]{(float) pos[0], (float) pos[1], (float) pos[2],
                                       st[0], st[1], st[2], st[3], st[4], st[5], hasUv[0] ? 1f : 0f}); return p;
        default: /* chain methods return p; zcpypcbldzhohk/mampzgmpofmjco return null */
    }
});
((Consumer<Object>) (Consumer) consumer).accept(builder);
int mode = textured ? GL11.GL_QUADS : modeForTag(tag, verts.size());
if (textured) { GL11.glEnable(GL11.GL_TEXTURE_2D); GL11.glBindTexture(GL11.GL_TEXTURE_2D, textureId(loc)); }
else GL11.glDisable(GL11.GL_TEXTURE_2D);
GL11.glBegin(mode);
for (float[] v : verts) {
    GL11.glColor4f(v[3], v[4], v[5], v[6]);
    if (textured) GL11.glTexCoord2f(v[7], 1f - v[8]);
    double[] q = tp(v[0], v[1]);
    GL11.glVertex2d(q[0], H - q[1]);
}
GL11.glEnd();
```

### 8.4 `Boot.java` wrapper transfer

```java
private static final String LUNAR_PLATFORM_HOLDER =
        "com.moonsworth.lunar.dqzijtbjmcqnnv.fahpcbegjwhcpj";
private static final String LUNAR_HANDLE =
        "com.moonsworth.lunar.dqzijtbjmcqnnv.hgdaycbdwtbxyh";
private static final String LUNAR_VIEW =
        "com.moonsworth.lunar.dqzijtbjmcqnnv.kqsgbmqrcnszsl.rkpqyrmmjgnvwb.viyeftxhtqjajc";

private static Object wrapLunarScreen(ClassLoader loader, Object screen) {
    try {
        Class<?> holder = Class.forName(LUNAR_PLATFORM_HOLDER, false, loader);
        Object handle = holder.getMethod("dcimwkxwvahmke").invoke(null);
        if (handle == null) return screen;
        Class<?> viewType = Class.forName(LUNAR_VIEW, false, loader);
        if (!viewType.isInstance(screen)) return screen;
        Class<?> handleType = Class.forName(LUNAR_HANDLE, false, loader);
        Object wrapped = handleType.getMethod("afasfiixlowaxu", viewType).invoke(handle, screen);
        return wrapped != null ? wrapped : screen;
    } catch (Throwable t) {
        return screen;
    }
}
```
