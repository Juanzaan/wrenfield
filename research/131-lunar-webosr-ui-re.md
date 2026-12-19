# 131 - Lunar WebOSR HTML UI reverse engineering

Status: research note, 2026-12-19. Scope: how Lunar Client renders its HTML UI (WebOSR) inside the game, which screens are HTML, and whether we can reuse the stack on Java 17.

Tagging: `[LOCAL]` = read directly from a local artifact in this session (path cited). `[INFERRED]` = reasoned from evidence, not directly read.

Sources used:

- `%TEMP%\lunar-full-src` - decompiled Lunar jar (Java sources, obfuscated names preserved).
- `%TEMP%\lunar-re` - class corpus of the same jar plus resources and build metadata.
- `%USERPROFILE%\.lunarclient\ui\<sha1>\` - three shipped WebOSR UI bundles (`index.html`, `assets/`, `static/`).
- `%USERPROFILE%\.lunarclient\offline\multiver\` - `lunar.jar`, native zips, extracted `natives\0e4661c1c807b877\`.
- `%USERPROFILE%\.lunarclient\jre\c4515e204454410ef90d7ae04b36057d35ca66f7\` - shipped JRE.
- `%TEMP%\swarm\web\Lunar-Client-Reversal` - community reversal tree (named classes; names are community-assigned).
- Prior docs: `research/30`, `research/43`, `research/65`, `research/119`, `research/124`.

---

## 0. Executive summary

- WebOSR is Lunar's HTML UI runtime: **Ultralight** (a WebKit/WebCore derivative) wrapped by Lunar's own JNI binding `WebOSR-Binding.dll` and a self-contained Java package `com.moonsworth.webosr`. It is not CEF and not Chromium. `[LOCAL]` (`webosr/wrappers/WebOSR.java`, native DLL strings)
- The HTML is a **React single-page app** served from `~/.lunarclient/ui/<sha1>/index.html` (module entry `/static/index.js`, stylesheet `/assets/index.css`). Entry URL is `file:///index.html`. `[LOCAL]`
- Rendering is not a separate window: Ultralight rasterises into a texture, and Lunar composites that texture into the Minecraft framebuffer with a fullscreen textured quad (`ajgmnlrpxdxliq`). Input is forwarded event-by-event (mouse, scroll, key, char). `[LOCAL]`
- JS <-> Java is a string-based function bus: JS calls `window.lunarInternalInvoke(name, ...args)`; Java pushes events with `window.lunarInternalAccept(name, json)`. Providers and `@CallbackJS` methods form the API surface. `[LOCAL]`
- Every HTML screen is a route in the SPA. Main menu is `/home` (state `isMainMenu:true`); waypoints are `/navigator` and `/configure_waypoint`; HUD editor `/hud`; locker `/locker`; settings live in the navigator's settings tab and `/hud`. `[LOCAL]`
- **Java 17 reuse is feasible**: Lunar itself ships Zulu 17.0.21.1 x64, the `com.moonsworth.webosr` classes are Java-16 bytecode (major 60), and game classes are Java 17 (major 61). The native DLLs are Windows x64. `[LOCAL]`
- The `com.moonsworth.webosr` package has **zero imports from `com.moonsworth.lunar`** - it can be hosted by a minimal integration of ours. `[LOCAL]`
- The hard parts are the platform services (FileSystem, Clipboard, Logger, GraphicsDriver), GL/thread ownership, and Ultralight licensing - not the HTML.

---

## 1. Architecture

### 1.1 Java layer - `com.moonsworth.webosr` (self-contained)

Module manifest: `META-INF/lunar/genesis/lunar_lib-webosr.json` - genesis module `lunar_lib-webosr`, stage `PRE_INIT`, entrypoint `com.moonsworth.lunar.client.ui.osr.hqemznhtnlgrbb`, mixin configs `mixins.lunar_lib-webosr_legacy.json` (v1_7..v1_12) and `_modern.json` (v1_16_1..v26_4_1). `[LOCAL]`

| Class | Role | Key members |
|---|---|---|
| `wrappers/WebOSR` | native facade | `loadLibraries()` -> `System.loadLibrary("UltralightCore","WebCore","Ultralight","WebOSR-Binding")`; native `createEngine(Logger, UltralightConfig, ThreadConfig)`; `allocateByteBuffer(int)` (direct, native order) |
| `wrappers/WebEngine` | engine handle | `invokeIteration()` (drains main-actor queue then native `invokeIteration0`), `createSession(name,persistent)`, `createBrowser(BrowserConfig)`, `createImageSourceTextured(String)`, `setTimers(ThreadConfig)`, `getPlatformInterface()`, `stop()` |
| `wrappers/Browser` | view handle | `load(String)`, `url()`, `next/previous/reload/stopLoad`, `focus()`, `triggerFocus(boolean)`, `inputFocus()`, `triggerResize(w,h)`, `triggerMouseEvent(button,action,x,y,mods)`, `triggerKeyEvent(text,keyCode,key,vk,Action,mods)`, `triggerScrollEvent(dx,dy,x,y,mods)`, `consume()`, `texture()`, `scaleFactor(double)`, `width()`, `height()`, `eval()`, `evalNoResult()`, `bindFunction(name,FunctionJS)`, `unbindFunction(name)`, `createInspector()`; nested `Listener` with load lifecycle, network filter, public-key enforcement, URL/title/tooltip/cursor/close and child-browser callbacks |
| `wrappers/Session` | cookie/storage session | `isPersistent()`, `name()` |
| `wrappers/PlatformInterface` | native platform | `setScrollCallback(BiConsumer<Double,Double>)`, `setCursor(Mouse.Cursor)` |
| `wrappers/NativeFuture`, `wrappers/PromiseJS` | async bridge | `PromiseJS.resolve/reject`, native `resolve0/1`, `reject0/1`, `bindBridgeCodec` |
| `wrappers/image/ImageSource`, `TexturedImageSource`, `ChildImageSource` | image sources | `acquire/bind/unbind/present/texture/uv/size`, `makeChild` |
| `config/UltralightConfig` (extends `EngineConfig`) | engine config | `resourcePath="resources/"`, `effectQuality`, `fontHinting`, `fontGamma=1.8`, `sampleSizeGPU`, `overrideMemorySize`, `bitmapAlignment=16`, `animationTimer=0.00606...`, `scrollTimer=0.01666...`, `recycleTimer=4.0` |
| `config/BrowserConfig` | view config | `width=800`, `height=600`, `initialScale=1.0`, `session`, `eventHandler`, `initialFocus=true`, `accelerated=false`, `transparent=false`, `images/javascript=true`, `compositing=false`, UA string, font families |
| `config/SystemConfig` | window handles | `display`, `window` (GLFW native handles from the version bridge) |
| `config/ThreadConfig` | timers | `idleTimer`, `renderTimer`, `updateTimer` (seconds) |
| `gpu/Renderer` | renderer enum | `OPENGL_DEFERRED`, `OPENGL_DEDICATED`, `CUSTOM` |
| `gpu/GraphicsDriver` | custom GPU interface | `createTexture()`, `deleteTexture(int)`, `uploadToTexture(...ByteBuffer,int)`, `readTexture(...)`, `allocateTextureData(...)` |
| `handler/FileSystem` | virtual filesystem | `onRequest(String) -> Payload(buffer,length,mimeType,statusCode)`, `doesResourceExist(String)` |
| `handler/Clipboard` | clipboard | `read()`, `write(String)`, `clear()` |
| `handler/Logger` | engine log sink | `onBrowserMessage`, `onStandardOut`, `onStandardErr`, `Level{DEBUG,INFO,WARNING,ERROR}` |
| `javascript/CallbackJS` | annotation | `value()` = bridge name, `async()` |
| `javascript/FunctionBus` | JS function dispatcher | children/routines maps, `subscribe(Object)`, `invoke(PromiseJS,Browser,name,String[])`, `consumeMainActorQueue()` (4096-slot queue), value codec |
| `input/Keyboard`, `Mouse`, `Modifiers` | input enums | Keyboard `DOWN/UP/CHAR/RAW_DOWN`; Mouse `DOWN/UP/MOVED`, buttons, 44 cursors; modifier masks |
| `NativeHandle`, `BridgeValueCodec` | base | `AutoCloseable` native handle; object <-> string codec |

`[LOCAL]` all rows: `%TEMP%\lunar-full-src\com\moonsworth\webosr\**`.

The package is engine-agnostic in Java terms: no `com.moonsworth.lunar` imports anywhere in `com.moonsworth.webosr` (`[LOCAL]`, grep over the package). All interaction with the game is through the interfaces above plus `FunctionBus` callbacks.

### 1.2 The integration layer - `com.moonsworth.lunar.client.ui.osr`

This is Lunar's Minecraft-side host. Key classes:

| Class | Role |
|---|---|
| `cssgtaryujgmwm` | WebOSR runtime facade: configured dirs (`nativeDir`, `uiDir`, `texturesDir`, `jitDir`), URL (`file:///index.html` default), engine singleton, shutdown hook, file-request wait, event dispatcher to JS |
| `hqemznhtnlgrbb` | Genesis entrypoint: registers `lunar.webosr.*` system properties and defaults to `~/.lunarclient/{webosr,ui,textures,jit}` |
| `rqukwgiowhxopb` | Engine bootstrap: `WebOSR.createEngine(new zeiriecimmrwzj(), config, threadConfig)`, resource dir resolution (`resources/icudt67l.dat` or `ul-resources/resources/icudt67l.dat`), shutdown hook |
| `paxshppymnkzlg` | Browser wrapper: builds `UltralightConfig` (renderer choice, GLFW handles, clipboard, FileSystem, remote debug port 9222 in non-production), `dodymhquonyue(w,h,scale,Listener)` creates the `Browser` and binds `lunarInternalInvoke` |
| `rgzwjsopxlbbvu` | In-game WebOSR driver: route/overlay model, browser screen, event pump, payload providers, JS dispatch |
| `zdthopanofqskc` | GuiScreen driver for WebOSR routes: render, input, color picker (reads one framebuffer pixel and pushes `pickedColor`) |
| `glffkfczhtrhni` (in `browser/oyiwxcapeurgje`) | Browser widget: translates mouse/scroll/keyboard/char into `Browser.trigger*` calls |
| `laqwrzvaqkukmg` | `FileSystem` implementation serving the UI bundle, Lunar/Minecraft resource packs, textures and `.imgsrc` virtual images |
| `fiqkzbejvrojso` | `Browser.Listener`: injects `window.lunar` shim at document ready, enforces the network allowlist, cursor tracking |
| `ajgmnlrpxdxliq` | GL quad compositor for the browser texture |
| `eszhljrugqndke` | `GraphicsDriver` implementation backed by Minecraft's texture manager |
| `xpwvlnguesrjac` | `FunctionBus` subclass for the in-game UI (Gson fallback for argument/return conversion) |
| `pzyfxozssldvxr` | Top-level bridge callbacks: `setActiveRoute`, `setActiveOverlay`, `hideOverlay`, `onClick`, `openUri`, `copyToClipboard`, `getClipboardString`, `playClickSound`, `setAllowKeybinds`, `setPickingColor`, `setScreen`, `requestPayload`, `unregisterPayload`, `invoke`, `escape` |

`[LOCAL]` `%TEMP%\lunar-full-src\com\moonsworth\lunar\client\ui\osr\**`.

Main menu host: `com.moonsworth.lunar.mainmenu.ui.qfzdsprmulbzlx` creates its own `Browser` from the same `paxshppymnkzlg` wrapper, injects a richer `window.lunar` shim, blits the texture fullscreen, and forwards GLFW input. `fnlssyvcnmjeyh` registers the main-menu providers and the lazy callback dispatcher (`window.__lunarProviders` + `lunarInternalInvoke_<provider>_<method>` proxy). `[LOCAL]` `qfzdsprmulbzlx.java`, `fnlssyvcnmjeyh.java`.

### 1.3 Engine and natives

- Engine: **Ultralight**, WebKit-derived `WebCore` (strings `WebCore`, `WTF`, `ultralight::` throughout `WebCore.dll`). Version evidence: `1.4.0` string in `UltralightCore.dll`; ICU data file is `icudt67l.dat` (ICU 67). `[LOCAL]` strings; `[INFERRED]` the exact Ultralight release is 1.4.0.
- No CEF, Chromium, or Electron classes exist in the jar corpus. `[LOCAL]` (name search across `%TEMP%\lunar-re`)

Native artifacts (Windows x64, PE machine `0x8664`):

| File | Size (bytes) | Source |
|---|---|---|
| `UltralightCore.dll` | 2,503,672 | `ul-natives-x86-win.zip` |
| `WebCore.dll` | 48,295,416 | `ul-natives-x86-win.zip` |
| `Ultralight.dll` | 613,880 | `ul-natives-x86-win.zip` |
| `WebOSR-Binding.dll` | 1,032,184 | `webosr-natives-x86-win.zip` |
| `resources/icudt67l.dat` | 6,463,504 | `ul-resources.zip` |
| `resources/cacert.pem` | 219,265 | `ul-resources.zip` |
| `resources/mediaControls.{css,js,LocalizedStrings.js}` | 48,078 / 100,432 / 1,674 | `ul-resources.zip` |
| `msvcp140*.dll`, `vcruntime140*.dll` | MSVC 2015-2022 runtime | `ul-natives-x86-win.zip` |

`[LOCAL]` `%USERPROFILE%\.lunarclient\offline\multiver\` (zip listings, extracted dir `natives\0e4661c1c807b877`). The zip names say `x86` but the PE headers are x64 (`[LOCAL]`, machine field check).

Loading:

1. `lluzajnlnnijfj.loadWebOSR()` preloads `vcruntime140`, `vcruntime140_1`, `msvcp140`, `msvcp140_atomic_wait`, `msvcp140_codecvt_ids`, `msvcp140_1`, `msvcp140_2` on Windows, then calls `WebOSR.loadLibraries()` (`[LOCAL]` `vpmkeaytvuxdzt/lluzajnlnnijfj.java`).
2. `System.loadLibrary` resolves through `-Djava.library.path=<natives dir>` (the launcher sets this; `[LOCAL]` launcher `main.js` and `research/43` line 93/157).
3. Launcher JVM properties (`[LOCAL]` launcher `main.js`): `-Dlunar.webosr.uiDir=<.lunarclient>/ui/<sourceSha1>`, `-Dlunar.webosr.url=file:index.html`, `-Dlunar.webosr.nativeDir=<natives>`, `-Dlunar.webosr.texturesDir=<.lunarclient>/textures`, `-Dlunar.webosr.jitDir=<.lunarclient>/jit`.
4. `hqemznhtnlgrbb` supplies `~/.lunarclient/*` defaults if a property is absent; `yfmmqucotfjguo` normalises `file:index.html` to `file:///index.html` (`[LOCAL]` `rgzwjsopxlbbvu.java:1197-1209`).
5. Resource path for Ultralight is `resources/` (next to the DLLs) - it must contain `icudt67l.dat` or engine creation throws `RuntimeException("Did not find Ultralight Resource Directory")` (`[LOCAL]` `rqukwgiowhxopb.java:53-65`).

Runtime JVM: Zulu OpenJDK **17.0.21.1** (17.0.21.1+2-LTS), 64-bit (`[LOCAL]` `~/.lunarclient/jre/c451.../.../java.exe -version`). Class-file versions: `com.moonsworth.webosr.*` = major 60 (Java 16), game classes (e.g. `rgzwjsopxlbbvu`, `yqrlxlrxzcvqku`, `qfzdsprmulbzlx`) = major 61 (Java 17) (`[LOCAL]` class headers).

### 1.4 Rendering and compositing

- The engine runs its own render/update timers (`ThreadConfig`), default 120 Hz in-game (`renderTimer=updateTimer=1/120`), 60 Hz render / 120 Hz update for the main menu (`xaxzuvmoefxpni(60)`); the in-game driver adjusts timers to the game FPS cap (`rgzwjsopxlbbvu.msluwubamwrtxl`). `[LOCAL]`
- The engine is pumped from the render thread: `WebEngine.invokeIteration()` throttled to every 5 ms in the WebOSR screen driver and every 8 ms in the main menu; rewind code pumps it in a `Thread.yield()` loop when waiting for a frame. `[LOCAL]` (`zdthopanofqskc.java:91-94`, `qfzdsprmulbzlx.java:176-186`, `hwuuwwdmbsomwq.java:168-172`)
- `Browser.texture()` returns the frame texture id; `Browser.consume()` releases/consumes the frame after iteration. `[LOCAL]`
- Two GPU paths:
  - `OPENGL_DEDICATED` / `OPENGL_DEFERRED`: Ultralight's own OpenGL renderer. AMD GPUs pick DEFERRED, everything else DEDICATED; `lunar.webosr.renderer` overrides (`paxshppymnkzlg.tgyvbcvuxdtkyh`). `[LOCAL]`
  - `CUSTOM`: Ultralight renders through Lunar's `GraphicsDriver` (`eszhljrugqndke`): `createTexture()` allocates a Minecraft custom texture `lunar:texture-<n>`, `uploadToTexture` calls `bridge$uploadBgra(...)`, `allocateTextureData` allocates `RGBA8`. Chosen when the platform is not OpenGL (`bylssuekcwuqpt.isOpenGL()` false). `[LOCAL]`
- Compositing: `ajgmnlrpxdxliq.rkxoasejjurhzv(texture, x, y, w, h, drawW, drawH)` draws a fullscreen ortho quad. Shader `#version 120` when `!OpenGL32`, else `#version 150 core`; sampler `uTex`; blend `glBlendFuncSeparate(GL_ONE, GL_ONE_MINUS_SRC_ALPHA, GL_ONE, GL_ONE_MINUS_SRC_ALPHA)` (premultiplied alpha), depth/cull/scissor disabled, and all touched GL state restored afterwards (program, VAO, array buffer, active texture, bound texture, viewport, scissor, blend/depth/cull enables). `[LOCAL]`
- The main menu blits the browser fullscreen over vanilla `GuiMainMenu` at native size (`ajgmnlrpxdxliq.rkxoasejjurhzv(tex,0,0,w,h,w,h)`). `[LOCAL]`; see `research/30` §2.1.
- The in-game HTML UI is hosted in `afhfmknfnakhxe` (a GuiScreen) driven by `zdthopanofqskc`: it pushes a pose, translates in Z (-11000 modern / -2000 legacy), draws the browser, then restores. Scale factor is `max(1, guiScale/2)` (`dvrqlycmoiurbq.gutqvdtfsijoux()/2`). `[LOCAL]` `zdthopanofqskc.java:96-135`, `rgzwjsopxlbbvu.java:483-497`
- `SystemConfig.display/window` are GLFW native handles from the version bridge (`uohwjjaugtumyr.bridge$getDisplayHandle()/getWindowHandle()`), or `0` when no window (`[LOCAL]` `paxshppymnkzlg.java:69-83`).

### 1.5 Input forwarding

- Mouse move: `triggerMouseEvent(Button.NONE, MOVED, x, y, mods)`; coordinates are widget position plus local, converted to GUI space by dividing by GUI scale (`rgzwjsopxlbbvu.kyudnukasephkr`). `[LOCAL]` `glffkfczhtrhni.java:134-151`
- Mouse buttons: `triggerMouseEvent(button, DOWN/UP, x, y, mods)`, mods include held buttons (`Modifiers.LEFT/RIGHT/MIDDLE_MOUSE_BUTTON`). `[LOCAL]`
- Scroll: accumulated fractional wheel deltas scaled by `WheelScrollDistance` per browser width/height, sent as `triggerScrollEvent(dx, dy, x, y, mods)` followed by a mouse move; Ctrl suppresses scroll. `[LOCAL]`
- Keyboard: `triggerKeyEvent("", keyCode, "", vk, RAW_DOWN, mods)` for key events; Enter/Tab additionally synthesise a `CHAR` event; character input goes through `triggerKeyEvent(chars, codepoint, chars, 0, CHAR, 0)`; legacy MC filters character types 0 and 15. `[LOCAL]`
- Modifier mask from GLFW state: SHIFT, CONTROL, ALT, SUPER, CAPS_LOCK, NUM_LOCK (`xvalczrtbiivan`). `[LOCAL]`
- Cursor: engine `onCursorChange` -> `rgzwjsopxlbbvu.setCursor(Cursor)` -> `PlatformInterface.setCursor`; Lunar maps to MC cursor (`fiqkzbejvrojso.onCursorChange`). `[LOCAL]`
- Focus/capture is coordinated with Lunar's screen routing (`triggerFocus`, `inputFocus`, `setAllowKeybinds`) (`[LOCAL]` `rgzwjsopxlbbvu`).

### 1.6 JS <-> Java bridge

Contract:

- Java -> JS: `window.lunarInternalAccept(<eventName>, <payloadJson>)` via `Browser.evalNoResult`. Event names observed: `route`, `overlay`, `option:update`, `data:<provider>`, `pickedColor`, `lunarEvalResult`. `[LOCAL]` (`rgzwjsopxlbbvu.tpamxueorbplyw`, `bjnmwuhvhgidbp`, `mlgqvgainbtogf`, `zdthopanofqskc.baumtvcxwpdhej`)
- JS -> Java: `Browser.bindFunction("lunarInternalInvoke", functionBus)`; JS calls `window.lunarInternalInvoke(name, ...stringArgs)` which returns a JS promise. `[LOCAL]` (`paxshppymnkzlg.java:112`)
- `FunctionBus.invoke` resolves `name` against registered children (provider names) and routines (`@CallbackJS` values). Arguments arrive as strings and are converted to `String/int/double/boolean/float/long/short/byte/char/enum/UUID`; `Browser`, `PromiseJS` and `String[]` are injected by type. Return values are converted back to strings; `xpwvlnguesrjac` falls back to Gson for JSON-shaped values. `[LOCAL]` (`FunctionBus.java`, `xpwvlnguesrjac.java`)
- Async methods run inline on the engine thread; sync methods are queued on `MAIN_ACTOR_QUEUE` (capacity 4096) and drained by `WebEngine.invokeIteration()` on the owning thread. `[LOCAL]`
- Provider registration: `FunctionBus.subscribe(Object)` scans `@CallbackJS` methods, keyed by provider/child name. JS sees a lazily installed proxy: `window.__lunarProviders` maps provider -> method names, and `window.lunarInternalInvoke_<provider>_<method>(token, ...args)` forwards to `lunarInternalInvoke(provider, method, ...args)`. `[LOCAL]` (`fnlssyvcnmjeyh.nszixrrbwrfagm`)
- Main menu providers (`fnlssyvcnmjeyh.ywmddizibhalam`): `accounts`, `alerts`, `blogPosts`, `homeButtons`, `homeNavigation`, `homeRadio`, `homeTheme`, `language`, `metadata`, `route`, `socialMedia`, `store`; streaming: `friends`, `friendsChat`, `assetsClient`. `[LOCAL]`
- In-game providers are the `@CallbackJS` classes under `ui/osr/ofrhfjxikaotcn/...`: `waypoint` (add/edit/delete/teleport/toggle/import/export/groups/map drag+zoom), `settings` (update/reset/invokeAction/setEditingKeybind/stopEditingKeybind/setAdvancedMode), `mods`, `emotes`, `sprays`, `cosmetics`, `friends`, conversations, trackers, accounts, server discovery, theme/store, etc. `[LOCAL]` (annotation scan; ~150 callback names)
- Network policy (`fiqkzbejvrojso.onNetworkRequest`): `file:` always allowed; https allowed only for `lunarclientprod.com`, `lunarclientdev.com`, `lunarclientcdn.com`, `lunarclient.com`, `moonsworth.com`, `moonsworth.store`, `mymoonsworth.store`, `mcstats.com`, `mcstats.cloud`, `gstatic.com`, `ingest.sentry.io`, `googletagmanager.com`, `googleoptimize.com`, `fonts.googleapis.com`, `moonsworthllc.workers.dev`, `sky.shiiyu.moe`, `nmsr.nickac.dev`, `klipy.com`, `cdn.jsdelivr.net`, `cdn.discordapp.com`, `pbs.twimg.com`, `static-cdn.jtvnw.net`, `yt3.googleusercontent.com`, `yt3.ggpht.com`; `localhost:3000` only in debug; `lunar.webosr.noFilter` disables. `[LOCAL]`

### 1.7 HTML asset delivery

- UI bundle root: `~/.lunarclient/ui/<sha1>/` (content-addressed; `.sha1` file contains the same hash). Three versions present: `8cce7bc4...` (2026-12-15), `3e187ab1...` (2026-12-18), `871bdc42...` (2026-12-19, newest). `[LOCAL]`
- Version selection: `laqwrzvaqkukmg` takes the UI root if it has `index.html`, otherwise the most recently modified subdirectory that has one. `[LOCAL]` (`laqwrzvaqkukmg.java:35-51`)
- `index.html`: `<div id="root">`, `<script type="module" src="/static/index.js">`, `<link rel="stylesheet" href="/assets/index.css">` (one version also has `<base href="/" />`). `[LOCAL]`
- Bundle size (3e187): `static/index.js` 4,536,670 B; `assets/index.css` 20,970 B; ~40 lazy chunks (`index2..19.js`, `profile.js` 503,817 B, `data.js` 775,586 B, `navigator-view.js` 72,924 B, `configure-waypoint-modal.js` 28,094 B, `color-picker-option.js` 37,585 B, ...). `[LOCAL]`
- MIME map in `laqwrzvaqkukmg`: png/imgsrc -> image/png, gif, jpeg/jpg, webp, html, js, css, svg, ttf, else octet-stream. `[LOCAL]`
- The FileSystem also serves `lunar` and `minecraft` resource-pack assets, `resourcepacks/`, `assets/`, `textures/assets/lunar`, `jit/assets/lunar-jit`, and synthesises `.imgsrc` responses (`IMGSRC-V1\n<path>`) consumed by `TexturedImageSource`. `[LOCAL]`

---

## 2. HTML screens

Entry point for every screen is the same document: `file:///index.html` in the UI bundle. Routing is a React Router table in `static/index.js` (`[LOCAL]`, offset ~4,529,428 in 3e187 / ~4,527,095 in 871bdc; identical route list in both).

| Route | Screen / module | Host / notes |
|---|---|---|
| `/` | empty fragment | bootstrap route |
| `/home` | main menu home (`home` component) | main menu (`isMainMenu:true` from `rwgqruwaqnxhho`); in-game home too |
| `/home_wrapped` | wrapped variant | main menu |
| `/server_discovery` | server discovery | multiplayer |
| `/multiplayer_wrapped` | multiplayer wrapped | multiplayer |
| `/hud` | HUD editor | settings/HUD |
| `/language` | language picker | `adgzzuftwmqedr` bridge |
| `/locker` | cosmetics locker | `fexhfnhqvgltkl` bridge |
| `/emote_wheel` | emote wheel | `gowssjewlooojy` |
| `/spray_wheel` | spray wheel | `dhrwkhyrrhuloy` |
| `/marker_wheel` | marker wheel | `yqrlxlrxzcvqku.mpvnxjxxnjmhcu` |
| `/rewind` | replay/rewind editor | `ongiistevvsuhw.tjldsldghmdhiy` |
| `/rewind_effects` | rewind effects | `yqrlxlrxzcvqku.tuvhogcarxpcrk` |
| `/rewinds_list` | rewind list | `yqrlxlrxzcvqku.ouqplzsqqcjoic` |
| `/spirit_leap` | spirit leap | `mbwkkcjixfazpa` |
| `/profit_tracker` | profit tracker | session tracker bridge |
| `/shader_cloak_editor` | shader cloak editor | `eehaxaqbmatpcb` |
| `/screenshot_upload` | screenshot upload | `vgxhcjqbbibauy` |
| `/navigator` | waypoint/settings/mod navigator (`navigator-view.js`) | `ongiistevvsuhw.dsdqbcqgrvjcnw`; tabs `mods`, `settings`, `waypoints`, optional `staff` (`fjhwqdwpadgqzi`) |
| `/configure_waypoint` | waypoint editor modal (`configure-waypoint-modal.js`) | `ongiistevvsuhw.cpgzngzicogiez`; types `Manual`, `Quick`, `Server`, `Death`; default window 1200x660, min 600x480, max 2400x1220 |
| `/store_preview_escape_menu` | store preview / escape menu | `lF1` component |
| `/profile_viewer` | profile viewer | `kesqjjatnsadog` |
| `/profile_import` | profile import | `vjoicjtbsvrlnf` |
| `/profile_share` | profile share | `byragfozofcgum` |

Overlays (Java `phjkbfrvdsnnpg`, pushed as `overlay` events): `friends`, `hostedWorldsConfirmation`, `lockerSettings`, `sbStorageOverlaySettings`, `emojiPicker`, `accountSettings`, `accountSwitcher`, `themeSelector`, `socialLink`. `[LOCAL]` `phjkbfrvdsnnpg.java:11-23`

Waypoint-related bridge surface (`@CallbackJS`, `[LOCAL]`): `addWaypoint`, `editWaypoint`, `deleteWaypoint`, `setEnabled`, `toggleVisibility`, `teleportToWaypoint`, `showMap`, `setMap`, `setMapDimensions`, `mapDrag`, `mapZoomBy`, `resetMapInteraction`, `resetMapInteractionZoom`, `requestColor`, `showAddWaypoint`, `setActiveSortIndex`, `updateWaypointSortIndexes`, `createWaypointGroup`, `updateWaypointGroup`, `deleteWaypointGroup`, `setWaypointGroup`, `copyWaypointGroups`, `importWaypointGroupsFromClipboard/File`, `saveImportedWaypointGroups`, `saveWaypointGroupsToFile`, `exportWaypoints`, `importWaypoints`, `importWaypointsFromClipboard/File`, `saveImportedWaypoints`, `pasteWaypoint`, `pasteWaypointGroups`, `searchForWaypoints`.

Chat-adjacent: the friends/chat window is HTML (`friends`, `friendsChat` streaming providers, `conversation` Redux slice, `emoji-picker-overlay.js`), while the in-game chat HUD itself is Lunar's native renderer (`research/29`), not WebOSR.

Version drift: `research/30` (older bundle) lists `/mods`, `/store`, `/server`, `/account-*` routes; the current bundle folds mods/settings/waypoints into `/navigator` and accounts into overlays. `[LOCAL]` current route table; `[INFERRED]` the older doc reflects an earlier UI build.

---

## 3. Feasibility on Java 17 with the Lunar jars

### 3.1 Evidence

- The shipped runtime is Java 17 x64 (`[LOCAL]`, Zulu 17.0.21.1). Class files of WebOSR are major 60, game classes major 61 (`[LOCAL]`) - Java 17 is the intended runtime, not a port target.
- Native DLLs are x64 Windows (`[LOCAL]`), JNI entry points are exported for the exact Java class names (`Java_com_moonsworth_webosr_wrappers_Browser_bindFunction`, `..._WebEngine_createBrowser`, `..._WebOSR_createEngine`, ...) (`[LOCAL]`, binding DLL strings).
- The WebOSR Java package is self-contained (`[LOCAL]`, no `com.moonsworth.lunar` imports).
- Lunar's launcher already runs this stack with `-Djava.library.path=<natives>` on Java 17 (`[LOCAL]` launcher `main.js`; `research/43` §).

### 3.2 Native requirements

Everything in §1.3: `UltralightCore.dll`, `WebCore.dll`, `Ultralight.dll`, `WebOSR-Binding.dll`; `resources/` with `icudt67l.dat` (+ `cacert.pem`, `mediaControls.*` for media elements); MSVC 2015-2022 runtime DLLs. Windows x64 only - no Linux/macOS natives are present in this install (`[LOCAL]` file search).

### 3.3 Platform bridge services to implement

| Service | Interface | Minimal implementation |
|---|---|---|
| Filesystem | `handler.FileSystem` | serve `index.html`, `/assets`, `/static` from a UI dir; MIME map; optional `.imgsrc`; return 404 payloads |
| Clipboard | `handler.Clipboard` | AWT clipboard or GLFW clipboard |
| Logger | `handler.Logger` | route to our log |
| GPU | `gpu.GraphicsDriver` | raw LWJGL GL texture (`glGenTextures`, `glTexSubImage2D` BGRA -> GL_BGRA, `glDeleteTextures`) for `Renderer.CUSTOM`, or use `OPENGL_DEDICATED` |
| JS callbacks | `javascript.FunctionBus` | register `@CallbackJS` providers; resolve `PromiseJS` |
| Input | `wrappers.Browser.trigger*` | forward from our screen/window |
| Window handles | `config.SystemConfig` | GLFW window/display handles, or zeros |

### 3.4 Boot integration sketch (class-accurate, not compilable as-is)

```text
// one-time, before first engine
System.setProperty("java.library.path", nativesDir)          // or -Djava.library.path
lluzajnlnnijfj.loadWebOSR()                                  // preloads MSVC runtime + 4 Ultralight DLLs
// per engine
UltralightConfig ul   = new UltralightConfig();
ul.resourcePath       = "resources/";                        // must contain icudt67l.dat
ul.renderer           = Renderer.OPENGL_DEDICATED;          // or CUSTOM + our GraphicsDriver
ul.customRenderer     = ourGraphicsDriver;                   // only for CUSTOM
ul.fileSystem         = ourFileSystem;                       // serves ~/.lunarclient/ui/<sha>/
ul.clipboard          = ourClipboard;
ul.system             = new SystemConfig(); ul.system.window = glfwWindow; ul.system.display = glfwDisplay;
ThreadConfig tc       = new ThreadConfig(); tc.renderTimer = 1.0/120; tc.updateTimer = 1.0/120;
WebEngine engine      = WebOSR.createEngine(ourLogger, ul, tc);
engine.setTimers(tc);
BrowserConfig bc      = new BrowserConfig();
bc.width = fbWidth; bc.height = fbHeight; bc.transparent = true;
Browser browser       = engine.createBrowser(bc);
browser.bindFunction("lunarInternalInvoke", ourFunctionBus);
browser.load("file:///index.html");
// every frame, on the thread that owns the engine
engine.invokeIteration();
browser.consume();
int tex = browser.texture();
if (tex > 0) ajgmnlrpxdxliq.rkxoasejjurhzv(tex, 0, 0, w, h, w, h);
// input
browser.triggerMouseEvent(Mouse.Button.LEFT, Mouse.Action.DOWN, x, y, mods);
browser.triggerKeyEvent("", keyCode, "", vk, Keyboard.Action.RAW_DOWN, mods);
```

`[INFERRED]` sequence from the real call sites (`rqukwgiowhxopb`, `paxshppymnkzlg`, `qfzdsprmulbzlx`, `zdthopanofqskc`, `ajgmnlrpxdxliq`), all `[LOCAL]`.

### 3.5 Boot integration in our client

- The pure `com.moonsworth.webosr.*` classes can be hosted without the rest of Lunar. The in-game host we would write needs: a route/overlay model, a `FunctionBus` with our providers, a `FileSystem`, a `GraphicsDriver`, and a GuiScreen that pumps `invokeIteration`.
- The Lunar-side route/overlay classes (`yqrlxlrxzcvqku`, `phjkbfrvdsnnpg`, `rgzwjsopxlbbvu`) depend on much of the Lunar client (version bridge, settings, accounts, mods, Apollo). Reusing them wholesale means reusing the Lunar runtime; reimplementing a smaller host is cleaner.
- Threading: engine calls are owned by the creating thread (`WebEngine.owner`), and GL texture work must happen with the GL context current. Lunar pumps the engine on the render thread and drains the main-actor queue there (`[LOCAL]`).
- Shutdown needs care: Lunar uses a shutdown hook with a 5 s lock timeout and a 2 s wait for file requests, and logs "Engine still in use after 5000 ms, exiting without closing it" (`[LOCAL]` `cssgtaryujgmwm.lnkbrospknradc`) - evidence that hangs are a known failure mode.
- Licensing: Ultralight 1.x is free for non-commercial use; commercial distribution requires an Ultralight license. One factual line, not a blocker for a private build. `[INFERRED from Ultralight's licensing model; not in the artifacts]`
- Windows-only in this install; other platforms need the matching Ultralight binaries.

---

## 4. Fallback plan if the engine cannot run

| Option | Fidelity for the Lunar bundle | GL compositing | Effort | Notes |
|---|---|---|---|---|
| WebOSR (Ultralight + binding) | exact (baseline) | native texture, quad blit | M | same stack Lunar uses; natives present |
| WebView2 (Edge/Chromium) | exact-ish (superset; the bundle targets Ultralight) | needs visual hosting + D3D11 shared texture, or CPU capture | S for a separate window, L for in-GL | supports ES modules, ResizeObserver, IntersectionObserver, matchMedia, rAF, WASM; bridge shim replaces `lunarInternalInvoke` |
| CEF offscreen (jcef) | exact-ish | `CefRenderHandler.onPaint` gives BGRA -> upload to GL | L | heavy (~200 MB), but same "paint to buffer -> texture" shape as WebOSR CUSTOM |
| JavaFX WebView (OpenJFX 17) | approximate | JavaFX scene -> Swing/SW pipeline, no GL texture | M | Java 17 does not bundle JavaFX; old WebKit; ES-module and WASM support uncertain |
| Flying Saucer / Lobo / pure Java HTML | not viable | - | - | no JS engine for a React SPA |

`[INFERRED]` fidelity ratings; `[LOCAL]` for bundle feature usage (`ResizeObserver` x8, `IntersectionObserver` x3, `matchMedia` x12, `requestAnimationFrame` x30, `WebAssembly` x5, `visualViewport` x7 in `index.js`).

The bundle is already constrained to Ultralight's WebKit, so any Chromium-class engine renders it at least as well. The real work in a fallback is the bridge + texture path, not HTML compatibility.

---

## 5. Our delta and ranked next steps

Delta:

- We have no browser engine, HTML host, JS bridge, or UI bundle in the tree. The extracted `lunar-gui` / `lunar-ui` assets are PNG/font/icon fragments, not the WebOSR bundle. `[LOCAL]` (`java/ojbs-helper/assets/lunar-gui`, `crates/ojbs-launch/assets/lunar-ui` contain only images/fonts)
- We already run Lunar HUD classes on Java 17 and have a parent-delegating loader (`lunar-runtime-hud`), so loading WebOSR classes on 17 is not new ground.
- The Lunar UI bundle and Ultralight natives are available locally from the install, so a spike can be done without downloading anything. `[LOCAL]` (`~/.lunarclient/ui`, `~/.lunarclient/offline/multiver`)

Ranked top-5:

| # | Step | Effort | Why |
|---|---|---|---|
| 1 | Offscreen proof: minimal `com.moonsworth.webosr` host (FileSystem + Clipboard + Logger + GraphicsDriver), load `~/.lunarclient/ui/<sha>/index.html`, render one frame, dump PNG | S-M | go/no-go for everything else; the package is self-contained and the natives are present |
| 2 | In-game waypoint screens: `/navigator` + `/configure_waypoint` wired to our waypoint data via `@CallbackJS` | M | highest-value 1:1 screens; API surface already documented in §2 |
| 3 | Main menu `/home` in the existing `GuiMainMenu` host, reusing the main-menu providers mapped in `research/30` | M | the most visible HTML surface; prior spike (`research/119`) shows the host path |
| 4 | HUD editor `/hud` + navigator settings tab, bound to the existing Lunar option system (`research/87`, `research/108`) | M-L | completes the settings story |
| 5 | Fallback spike: WebView2 window for launcher surfaces, CEF OSR only if (1) fails | S / L | keeps a path if Ultralight cannot be hosted |

---

## 6. Claims ledger

| # | Claim | Tag | Evidence |
|---|---|---|---|
| 1 | WebOSR wraps Ultralight, not CEF/Chromium | LOCAL | `webosr/wrappers/WebOSR.java`; no cef/chromium classes in `%TEMP%\lunar-re` |
| 2 | Native set is UltralightCore, WebCore, Ultralight, WebOSR-Binding | LOCAL | `WebOSR.loadLibraries()`; DLL listings |
| 3 | Natives are Windows x64 | LOCAL | PE machine `0x8664` on all four DLLs |
| 4 | Ultralight version is 1.4.0 | INFERRED | `1.4.0` string in `UltralightCore.dll`; `icudt67l.dat` |
| 5 | Runtime is Java 17 x64 | LOCAL | `~/.lunarclient/jre/.../java.exe -version` (Zulu 17.0.21.1) |
| 6 | WebOSR classes are Java 16 bytecode, game classes Java 17 | LOCAL | class header major 60 / 61 |
| 7 | `com.moonsworth.webosr` does not depend on Lunar classes | LOCAL | import grep over the package |
| 8 | UI is a React SPA served from `~/.lunarclient/ui/<sha1>` | LOCAL | `index.html`, `static/index.js`, `assets/index.css` |
| 9 | Entry URL is `file:///index.html` | LOCAL | `cssgtaryujgmwm.url` default; launcher `-Dlunar.webosr.url=file:index.html` |
| 10 | UI version dir = newest `index.html` subdir when root has none | LOCAL | `laqwrzvaqkukmg.java:35-51` |
| 11 | Browser texture is composited with a fullscreen quad shader | LOCAL | `ajgmnlrpxdxliq.java`; `qfzdsprmulbzlx.java:189-205` |
| 12 | JS bridge is `lunarInternalInvoke` / `lunarInternalAccept` | LOCAL | `paxshppymnkzlg.java:112`; `rgzwjsopxlbbvu.java:822-830` |
| 13 | Main menu route is `/home`, waypoints `/navigator` + `/configure_waypoint` | LOCAL | `index.js` router table; `yqrlxlrxzcvqku.java`; `ongiistevvsuhw.java` |
| 14 | Engine pumps on the render thread at 120 Hz default | LOCAL | `rqukwgiowhxopb.java`; `rgzwjsopxlbbvu.xaxzuvmoefxpni`; `ThreadConfig` |
| 15 | Network loads are allowlisted to Lunar/Moonsworth/CDN hosts | LOCAL | `fiqkzbejvrojso.onNetworkRequest` |
| 16 | Ultralight is licensed per commercial/non-commercial use | INFERRED | Ultralight licensing model, not in artifacts |

---

## 7. Open threads

- Does `WebOSR-Binding.dll` work unmodified on a modern JDK 21 as well as 17? The JNI surface is stable, but only 17 was present and tested here. `[LOCAL]` evidence stops at 17.
- The `OPENGL_DEDICATED` path calls Ultralight's GL driver directly; whether it survives our GL state machine on 1.8.9 (fixed-function context, no VAO on some drivers) needs a real run. The `CUSTOM` path exists for exactly this case.
- Remote inspector (`createInspector`, port 9222) is enabled outside production - useful for debugging the bridge during a spike.
- The bundle's `.map` files are not shipped; the minified `index.js` remains the only source for widget geometry (`research/30` §2.3 already notes this).
