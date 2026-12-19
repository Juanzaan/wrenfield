# 119 - Real Lunar main-menu spike (offscreen bridge, 854x480)

Read-only research. One new file only: this doc. No repo code was changed. Scratch harness:
`%TEMP%\swarm\menu-main` (reuses `MenuPixels` from `%TEMP%\swarm\menu-bridge`).
Tags: **[LOCAL]** = observed running in this session; **[INFERRED]** = deduced from
bytecode, decompiled source or call sites, not observed.

---

## 1. Verdict

**The real HTML main menu cannot be rendered offscreen in the LWJGL 2 bridge. The closest
drivable Lunar surface - the splash/logo screen - renders to `mainmenu.png` [LOCAL].**

- The installed 1.8.9 main menu is the WebOSR HTML host
  `com.moonsworth.lunar.mainmenu.ui.qfzdsprmulbzlx`, not an Lcui `MainMenuScreen` [LOCAL].
  `qfzdsprmulbzlx.enjyhtuuggtzdv(int,int)` returns immediately when
  `cssgtaryujgmwm.hozydjvntbserw()` (the WebOSR browser wrapper) is null; no browser is
  created and no main-menu pixels are produced [LOCAL].
- The provider layer **does** load: `fnlssyvcnmjeyh.ywmddizibhalam(paxshppymnkzlg)` registered
  **26 providers + 11 top-level callbacks** [LOCAL]. Real payloads were recovered for
  `homeButtons` and `homeNavigation` (§5).
- The closest renderable Lunar surface is `...bhpewoijxhvutg.yfbsjidcqxzexi.oysoywalorekzy`
  (Lunar's splash/loading surface: splash background + 128x117 logo) [LOCAL]. It draws through
  the real 2D context and produced a full 854x480 frame (§6).
- The real panorama renderer `jgvjufufbfwnfs` executes (406 dynamic draw calls in one pass)
  but its composite is magenta: the 3D matrix stack is not supplied by the bridge, and the
  captured 256x256 framebuffer is the magenta clear. Supplying a GL-backed matrix bridge made
  the JVM exit with no capture (native hang) [LOCAL]. See §7.

`%TEMP%\lunar-re` was **absent** in this session; Lunar classes were read directly from
`%USERPROFILE%\.lunarclient\offline\multiver\lunar.jar` and
`legacy-0.1.0-SNAPSHOT-all-nomappings.jar` [LOCAL].

---

## 2. Inputs and environment

| Item | Value |
|---|---|
| Resolution | 854x480 |
| JDK | `C:\Users\jpzan\tools\jdk-21.0.12.1+1` |
| GL | LWJGL 2.9.4 Display, Intel UHD Graphics, `GL 4.6.0` [LOCAL] |
| Natives | `%USERPROFILE%\.lunarclient\offline\multiver\natives\0e4661c1c807b877` (the old `c1ce79a0c9f9e37a` path from docs 64/96 no longer exists) |
| Lunar jars | `lunar.jar` (70,770,282 B), `legacy-0.1.0-SNAPSHOT-all-nomappings.jar` (33,414,196 B), `genesis`, `common`, `lunar-lang` |
| Reused harness | `%TEMP%\swarm\menu-bridge\src\MenuPixels.java` (1,955 lines) + `src\org\junit\Harness.java` |
| New harness | `%TEMP%\swarm\menu-main\src\MainMenuPixels.java`, `src\MenuPixels.java`, `src\org\junit\Harness.java`, `run.ps1` |

`org.junit.Harness` is still required: Lunar's `Ref.<clinit>` skips the Ichor pipeline only
when an `org.junit.` frame is on the stack [LOCAL, from docs 64/96].

---

## 3. Class map - named sources vs installed build

| Role | `[SRC]` reversal name (research/65 §2.1) | Installed 1.8.9 class | Status |
|---|---|---|---|
| Main menu host | `ui.mainmenu.MainMenuScreen` (LcuiScreen) | `mainmenu.ui.qfzdsprmulbzlx` (HTML/WebOSR host) | **different architecture** [LOCAL] |
| Home screen | `ui.mainmenu.MainMenuHomeScreen` | no compiled twin identified | source only [LOCAL] |
| Button host | `ui.mainmenu.MainMenuButton` | HTML app | no compiled twin identified |
| Panorama | `ui.mainmenu.MainMenuBackground` | `...jerkmdnjhrjkte.pltktombssqvfr.jgvjufufbfwnfs` | **present and drivable, composite broken** [LOCAL] |
| Animated logo | `ui.mainmenu.AnimatedLogoWidget` | `...pltktombssqvfr.xtezsjyzvbftuy` | present, not driven [LOCAL] |
| Theme | `MainMenuTheme` / `LunarTheme` | `...pltktombssqvfr.auahsdcqopbdbw.kdukyebzmbtjqr` (`name() == "lunar"`) | present [LOCAL] |
| News ticker / account widget | HTML providers | `homeButtons`, `homeNavigation`, `accounts`, `blogPosts` providers | data layer loads; no pixel path [LOCAL] |

The `[SRC]` tree at `%TEMP%\swarm\web\Lunar-Client-Reversal\src\reference\java\com\moonsworth\lunar\client\ui\mainmenu\`
contains `MainMenuScreen.java`, `MainMenuHomeScreen.java`, `MainMenuButton.java`,
`MainMenuBackground.java`, `MainMenuTheme.java`, `MainMenuThemeManager.java`, `MainMenuThemeId.java`
[LOCAL]. They are reference sources, not classes shipped in the 1.8.9 jar.

`MainMenuScreen.init()` in the reference source calls `DualMarkerScreenLegacy.method18().init()`,
reads the theme splash, and `method1(...)` draws the splash full-screen then
`MainMenuBackground.method3(pose, width, height, partialTicks)` (source lines 20-48) [LOCAL].
The installed HTML host instead owns the theme swap through
`qfzdsprmulbzlx.pletvmbhmplevw()` (retry cap 600 ticks) and blits the browser texture
(`qfzdsprmulbzlx.enjyhtuuggtzdv`, decompiled lines 157-267) [LOCAL].

---

## 4. Harness architecture

`MainMenuPixels` reuses every helper in `MenuPixels` (package-private statics): `StubLoader`,
`AutoManagerMap`, `stub`, `seedStaticInterfaces`, `seedPipelines`, `glBridge`, `capture`,
`chain`, `unwrap`, `location`, `textureId`.

Boot order (identical to the working mod-menu bridge):

1. `StubLoader` over the Lunar jars; parent = application loader. TCCL set to it.
2. Seed `fahpcbegjwhcpj.rzlksijbiueknt` (resource locations),
   `rcbefujmxdxvps.qxwdgtchwwkcdx` (manager registry), `fahpcbegjwhcpj.fiswtfoxhqcgrc`
   (Minecraft bridge), `fahpcbegjwhcpj.uczlgmymontqqk` (texture uploader).
3. `seedStaticInterfaces(fahpcbegjwhcpj)` -> 29 fields;
   `seedStaticInterfaces(aerykxgimdbxzo)` -> 82 fields; `seedPipelines(aerykxgimdbxzo)` ->
   35 pipelines + 45 maps.
4. Client singleton seed, version registry (`inbrlcbzrsvdpb.fwhuthfvcmyekr`), mod manager seed.
5. Build `ozjbauwgdiyvzb(jaulzgjknckmal)` draw context over the immediate-mode GL proxy.

The new pieces are: a real `FunctionBus` instance for the provider registry; a vertex builder
for `nlpjabhfncqgcl`; pipeline-to-texture bookkeeping; and dynamic texture uploads.

---

## 5. Main menu host and providers

### 5.1 HTML host

```
===== MAIN MENU HOST (HTML / WebOSR) =====
LOADED: com.moonsworth.lunar.mainmenu.ui.qfzdsprmulbzlx
[LC MainMenu] setActive(true)
setActive(true): OK
enjyhtuuggtzdv(854,480): OK
xysxylnfzbaesw(): OK
```
`OK` is an early return, not a draw: `cssgtaryujgmwm.hozydjvntbserw()` is null, so
`jqxoaeqozcpfoe` logs "BrowserWrapper not set on runtime - cannot create browser yet" and
returns (decompiled `qfzdsprmulbzlx.java` lines 447-452) [LOCAL].

### 5.2 Provider registry

`fnlssyvcnmjeyh.ywmddizibhalam(paxshppymnkzlg)` registered 26 providers + 11 callbacks after
the wrapper was allocated with `Unsafe` and its `FunctionBus` field defaulted [LOCAL].

Real payloads from `xirslezmhdkuvl.lhzfvzitffngox()`:

```json
homeButtons = {"buttons":[
  {"id":"gui.components.singleplayer","style":"primary","type":"lunar","icon":977,"defaultPinned":true},
  {"id":"gui.components.multiplayer","style":"primary","type":"lunar","icon":973,"defaultPinned":true},
  {"id":"gui.components.discover","style":"emphasis","type":"lunar","icon":865,"defaultPinned":true},
  {"id":"settings.labels.store","style":"store","type":"lunar","icon":713,"defaultPinned":true}]}

homeNavigation = [
  {"id":"gui.components.btnMenu","icon":"icons/mainmenu/logo.svg"},
  {"id":"gui.components.btnLocker","icon":"icons/mainmenu/cosmetics.svg"},
  {"id":"gui.components.btnSatellite","icon":281},
  {"id":"gui.components.btnOptions","type":"vanilla","icon":"icons/mainmenu/cog.svg"},
  {"id":"gui.components.btnLanguage","icon":"icons/mainmenu/globe.svg"}]
```

`accounts` -> `null`, `blogPosts` -> `null` (the account/news managers are stubs in the
bridge) [LOCAL]. `homeTheme` -> `NoSuchMethodError: void com.google.gson.JsonArray.add(java.lang.String)`
because the harness carries gson 2.2.4 while the class was compiled against a newer gson
[LOCAL].

---

## 6. Pixel report - `mainmenu.png`

`%TEMP%\swarm\menu-main\mainmenu.png`, 854x480, **404,682 bytes** [LOCAL].

```
NON-BACKGROUND PIXELS: 409920 / 409920
UNIQUE COLOURS: 68999
  0xFFFFFFFF x3839
  0xFF12222B x1463
  0xFF0A141A x1447
  0xFF0B141A x1418
  0xFF101E26 x1331
  0xFF0A1319 x1166
  0xFF0F1D1F x959
  0xFF12212A x922
  0xFF0C141A x919
  0xFF13222B x891
draw calls: fill=0 gradient=0 text=0 blit=0 pose=0 dynamic=30
            texAlloc=72 texUpload=72
```

| Element | Result | Evidence |
|---|---|---|
| Splash background | **renders** | `oysoywalorekzy.draw` blits `lunar:backgrounds/splash.png` full-screen; 404 KB frame, 68,999 colours [LOCAL] |
| Logo | **renders** | `oysoywalorekzy.rddjkrfbklvupy` blits `lunar:logo/logo-128x117.png` at centre; sampled logo box (363,165)-(491,282) has max brightness 158 vs 30-62 in neighbouring boxes [LOCAL] |
| Panorama | **partial only** | `jgvjufufbfwnfs.upmrrpyxypflng` executes 406 dynamic draws, but the final 256x256 composite is magenta (65 unique colours, 203,762 non-background) [LOCAL] |
| Buttons | **data only** | `homeButtons` payload above; pixels live in the HTML app, no browser [LOCAL] |
| Account widget | **not rendered** | `accounts` provider returns null; pixels live in the HTML app [LOCAL] |
| News ticker | **not rendered** | `blogPosts` provider returns null; pixels live in the HTML app [LOCAL] |

---

## 7. NPE ladder and fixes

| # | Failure | Cause | Fix in the spike |
|---|---|---|---|
| 1 | `UnsatisfiedLinkError: no lwjgl64 in java.library.path` | natives hash directory changed (`c1ce79a0c9f9e37a` -> `0e4661c1c807b877`) | point `-Djava.library.path` at the existing directory [LOCAL] |
| 2 | Main-menu host draws nothing | `cssgtaryujgmwm.hozydjvntbserw()` null: no WebOSR browser wrapper/runtime | none possible in LWJGL2; documented. The host's `enjyhtuuggtzdv` early-returns [LOCAL] |
| 3 | `IllegalArgumentException: ...paxshppymnkzlg is not an interface` | provider wrapper is a concrete final class | allocate it with `MenuPixels.stub` (Unsafe + field defaults) instead of `Proxy` [LOCAL] |
| 4 | `IllegalArgumentException: ...webosr.javascript.FunctionBus is not an interface` | `FunctionBus` is a concrete class | use a real `new FunctionBus()` via `MenuPixels.stub` [LOCAL] |
| 5 | Splash `draw` NPE: `nlpjabhfncqgcl.bridge$begin(...) because this.gkxqxdxusmorkz is null` | `rctjjlahxanone` field initialiser calls `fahpcbegjwhcpj.dcimwkxwvahmke().gzqmvptmqxgtmp()`, which returned null from the handle proxy | return an immediate-mode vertex builder for `gzqmvptmqxgtmp` [LOCAL] |
| 6 | Splash renders all white/grey | vertex builder drew untextured quads | record the pipeline location when `aerykxgimdbxzo.*.get(location)` is called, bind it on flush [LOCAL] |
| 7 | `TEXTURE MISS: assets/lunar/dynamic/lunar_background.png` / `lunar_logo.png` | dynamic texture location was returned without uploading the source image | capture the asset bytes in the default resource pack and upload them at `bridge$getDynamicTextureLocation` [LOCAL] |
| 8 | Panorama quads untextured | face pipelines came from a map the vertex builder did not know; fixed by the same location recording | face textures `panorama_0..5.png` bound [LOCAL] |
| 9 | Panorama composite all magenta | 3D matrix stack is a no-op stub; the 256x256 capture is the magenta clear and the final quad covers the frame | attempted a GL-backed `iruxwvimuputce`; JVM exited with no capture (native hang), so the attempt was dropped [LOCAL] |
| 10 | `homeTheme` `NoSuchMethodError: JsonArray.add(String)` | gson 2.2.4 on the harness classpath, class compiled against newer gson | not fixed; needs the Lunar-matched gson version [LOCAL] |

---

## 8. Bridge services needed beyond the mod-menu ones

The mod-menu bridge already supplies: resource locations, manager registry, Minecraft bridge,
texture manager + custom texture object, renderer proxy, pose-stack proxy, font atlas uploads,
render pipelines, item models, uploader.

The main menu needs these extra services:

| Service | Lunar type / use | Why |
|---|---|---|
| WebOSR runtime facade | `cssgtaryujgmwm` (`hozydjvntbserw`, `shcbxzwkokrfri`, `url`, `nrmwssnukrqmgp`) | the host is HTML; without it no browser is created |
| Browser wrapper | `paxshppymnkzlg.dodmymhquonyue(w,h,scale,Listener)` | owns the browser and its GL texture |
| Browser / WebEngine | `com.moonsworth.webosr.wrappers.Browser`, `WebEngine.invokeIteration` | actual HTML rendering and JS |
| GLFW context | `org.lwjgl.glfw.GLFW.glfwGetCurrentContext` in `jenrcoovnocahh` | the host reads a GLFW framebuffer size; the bridge runs LWJGL 2 |
| GUI scale | `rgzwjsopxlbbvu.jijosnuxuhstuu/kyudnukasephkr` | mouse coordinate conversion |
| Browser blit | `ajgmnlrpxdxliq.rkxoasejjurhzv` or `pywcnchumjvaqp.blit` | copies the browser texture to the frame |
| Main render target | `gfowfcpasbomxa.mc().bridge$getMainRenderTarget()` (`unbindFrameBuffer`, `present`) | panorama/splash present path |
| Real matrix stack | `iruxwvimuputce` (`qozmzyoxfzjkse`, `czxoyjxsaqctkg`, `bridge$loadIdentity`, `guywbnytkzuwvs`, `potsvfoqynwwhb`, `ekvplnfexfqtsj`, `bridge$translate`, `bridge$scale`, `ijzinsboalwvsl`) | panorama projection/modelview; splash 2D ortho |
| Dynamic texture + copy | `dmrfjjjcbskmfx` allocation, `glCopyTexSubImage2D` | panorama captures the framebuffer into a 256x256 texture |
| FunctionBus | `com.moonsworth.webosr.javascript.FunctionBus` | provider registration |
| Theme manager | `aefzznoxdjcmxp.ptnakpvqouvwmo()` / `wazssrjqnvykqc.qogykiurqjogjd` | splash and panorama base selection |
| Gson matching Lunar | `JsonArray.add(String)` and friends | providers serialise with the Lunar version |
| Account/news managers | `accounts`, `blogPosts` providers | account widget and news ticker data |

---

## 9. In-game integration plan (Boot's loader - document only, Boot.java not edited)

`java/ojbs-helper/src/ojbs/ingame/Boot.java` already uses a parent-delegating `ByteLoader`
whose parent is Lunar's loader, plus a failure counter and a fallback path (docs 52/64 §7).
No Boot change is needed to *read* Lunar's main-menu classes; a change is only needed if we
want to *show* the captured surface ourselves.

Plan, in the existing pattern:

1. **Loader.** Keep `ByteLoader` parent-delegating. Resolve every Lunar class with
   `Class.forName(name, true, parent)`; never `initialize=false` for classes whose static
   initialisers seed themes/textures.
2. **Entry point.** Add one method beside `Boot.openLunarMenu(mc)` (if present) or beside
   `Boot.lunarHudFrame`, e.g. `Boot.openLunarMainMenuOverlay(mc)`. Gate it with the same
   `rcbefujmxdxvps.isLoaded()` check and the same `try/catch (Throwable)` + disable counter as
   the HUD path.
3. **Do not re-host the HTML menu in-game.** Lunar already owns the main menu there; the
   WebOSR browser is already initialised by Lunar's own bootstrap. Re-creating
   `qfzdsprmulbzlx` would create a second browser. If an overlay is wanted, read the
   existing browser texture (`paxshppymnkzlg.wuvwrwlnipfmyw()` / `oattcbqhthwagm()`) and blit
   it through `pywcnchumjvaqp`, never construct a new engine.
4. **Show the splash/logo surface** (proven drivable) by constructing
   `oysoywalorekzy(mcBridge, textureManager, width, height)` on the game thread and calling
   `draw(context)` inside an `OjbsScreen` render frame. `Boot.java` would need one new
   dispatch branch for that; this doc does not add it.
5. **Input** goes through the existing `unvfyvqjemomyl` bridge methods
   (`jyqcwxybamiyhu`, `iclhplgijdigxi`, `wdrezkcyagkyib`) - the same path the HTML host uses.
6. **Fail soft.** Any throwable disables the overlay for the session and leaves the vanilla
   `GuiMainMenu` untouched. No mixin is required for the first pass.
7. **Fallback.** `OjbsHelper.openMenu` keeps trying the real Lunar menu first, then
   `OjbsScreen`, as documented in doc 64 §7.

---

## 10. Reproduction

```powershell
# scratch harness
cd "$env:TEMP\swarm\menu-main"

# 1. copy MenuPixels.java and org\junit\Harness.java from the menu-bridge spike
# 2. MainMenuPixels.java and run.ps1 are in this scratch dir
powershell -ExecutionPolicy Bypass -File .\run.ps1

# outputs
#   mainmenu.png  (854x480 splash/logo surface)
```

Classpath order in `run.ps1`: `out`, `lunar.jar`, `legacy-...-nomappings.jar`, joml 1.10.5,
fastutil 8.5.12, netty 4.0.23, guava 17.0, authlib 1.5.21, gson 2.2.4, 1.8.9.jar, LWJGL 2.9.4,
lwjgl_util, jinput 2.0.5, jutils 1.0.0, commons-lang3 3.3.2, commons-io 2.4, log4j api/core
2.22.1, genesis-all, common-all-nomappings, lunar-lang.

---

## 11. Evidence index

- Splash/logo surface: `oysoywalorekzy.draw`, `.rddjkrfbklvupy`, `.xlivddegdtmorx`
  (`dec\...\yfbsjidcqxzexi\oysoywalorekzy.java` lines 128-189, 229-238) [LOCAL]
- HTML host: `qfzdsprmulbzlx.enjyhtuuggtzdv`, `.jqxoaeqozcpfoe`, `.pletvmbhmplevw`
  (`dec\...\mainmenu\ui\qfzdsprmulbzlx.java` lines 200-267, 447-509) [LOCAL]
- Provider registry: `fnlssyvcnmjeyh.ywmddizibhalam`, `.duooicipzqpzbw`
  (`dec\...\mainmenu\ui\fnlssyvcnmjeyh.java` lines 100-146, 152-179) [LOCAL]
- Panorama: `jgvjufufbfwnfs.upmrrpyxypflng`, `.lkdhlhwumamhrd`, `.mivkiresukibdw`
  (`dec\...\pltktombssqvfr\jgvjufufbfwnfs.java` lines 73-153) [LOCAL]
- Animated logo: `xtezsjyzvbftuy.wfvqqugcswpwpd` and its 8 layer timings
  (`dec\...\pltktombssqvfr\xtezsjyzvbftuy.java` lines 22-148) [LOCAL]
- Lunar theme: `kdukyebzmbtjqr.kwpsmhswicljpd()` -> `backgrounds/splash.png`,
  `.oirhzhjmiwlylw()` -> `backgrounds/panorama` (`...\auahsdcqopbdbw\kdukyebzmbtjqr.java` lines 9-28) [LOCAL]
- Reference main-menu sources: `%TEMP%\swarm\web\Lunar-Client-Reversal\src\reference\java\com\moonsworth\lunar\client\ui\mainmenu\*.java` [LOCAL]
- Prior dossiers: research/30 §2 (HTML main menu), research/65 §2 (class map and panorama algorithm), research/64/96 (bridge harness) [LOCAL]

Open threads: real WebOSR browser drive in a GLFW context; panorama matrix stack; gson version
for `homeTheme`; account/news manager data.
