# 132 - WebOSR offscreen spike: hosting Lunar's HTML UI without Minecraft

Status: research note, 2026-12-19. Scope: prove whether Lunar's own WebOSR HTML UI can be hosted and rendered offscreen on Java 17, with no Minecraft client and no visible window, and capture the rendered surface to a PNG.

Tagging: `[LOCAL]` = read or executed directly in this session (path or command cited). `[INFERRED]` = reasoned from evidence, not directly observed.

Sources used:

- Natives: `%USERPROFILE%\.lunarclient\offline\multiver\natives\0e4661c1c807b877\` (copied to `%TEMP%\swarm\webosr-spike\natives\`, the install was never modified).
- UI bundle: `%USERPROFILE%\.lunarclient\ui\871bdc42f9274379617b17be3714a1ec562eba0b\` (newest of three bundles, 143 files).
- `%USERPROFILE%\.lunarclient\offline\multiver\lunar.jar` (70,770,282 bytes) for `com.moonsworth.webosr.*`.
- Runtime: `%USERPROFILE%\.lunarclient\jre\c4515e204454410ef90d7ae04b36057d35ca66f7\zulu17.70.201-ca-jre17.0.21.1-win_x64\` (Zulu 17.0.21.1 x64).
- Compiler: JDK 21 at `C:\Users\jpzan\tools\jdk-21.0.12.1+1\`, `--release 17`.
- Decompiled Lunar sources at `%TEMP%\lunar-full-src` for `com.moonsworth.webosr.**` and `com.moonsworth.lunar.client.ui.osr.**`.
- Prior doc: `research/131-lunar-webosr-ui-re.md`.

Artifacts (scratch, not committed): `%TEMP%\swarm\webosr-spike\`

- `src\WebOSRSpike.java` - the harness
- `helper\window_helper.rs` - hidden-window JNI helper
- `natives\window_helper.dll` - compiled helper
- `probe-store.js`, `probe-dom.js`, `probe-fix.js` - in-page diagnostics
- `webosr.png` - final captured frame
- `webosr-first.png` - first clean frame
- `run*.log` - every run's full output

---

## 0. Executive summary

- **Yes, the full WebOSR stack runs offscreen on Java 17**: Ultralight v1.4.0 (WebKit 615.1.18.100.1) initializes with `Renderer.CUSTOM`, a hidden Win32 window, and a pure-Java `GraphicsDriver`, with no Minecraft and no visible window. `[LOCAL]`
- The shipped React bundle **loads and executes**: HTML, CSS, fonts and the 4.5 MB `static/index.js` are served through our own `FileSystem`, `window.lunar` mounts, the JS bridge round-trips, and the redux store initializes 15 slices. `[LOCAL]`
- **Pixels come back through the Java driver**: the view allocates one 854x480 texture (stride 3424) and uploads BGRA frames; we capture them and write `webosr.png`. The first frame is uniformly white - the page paints, but the only mounted React content is the (invisible) notifications layer plus an empty route container. `[LOCAL]`
- The remaining gap is **host data, not rendering**: Lunar's UI builds its windows and routes from payloads pushed by the game (`uiState.windows`, settings features, mods list, event stream). With a stub bridge those stay empty, so the menu draws nothing. This is exactly the "hard part" named in `research/131` - platform services and host state, not the HTML. `[LOCAL]`/`[INFERRED]`
- WebView2 fallback: the runtime is installed (159.0.4402.72) but no WebView2 SDK host, no Edge browser binary and no other Chromium browser exists in this environment, so a 1:1 reference screenshot could not be produced. Documented in section 7. `[LOCAL]`

---

## 1. Environment and artifacts

### 1.1 Natives (`[LOCAL]`)

From `%USERPROFILE%\.lunarclient\offline\multiver\natives\0e4661c1c807b877\`:

| File | Bytes |
|---|---|
| `WebOSR-Binding.dll` | 1,032,184 |
| `WebCore.dll` | 48,295,416 |
| `UltralightCore.dll` | 2,503,672 |
| `Ultralight.dll` | 613,880 |
| `resources\icudt67l.dat` | 6,463,504 |
| `resources\cacert.pem` | 219,265 |
| `msvcp140*.dll`, `vcruntime140*.dll` | MSVC 2015-2022 runtime |

All Windows x64. The engine banner prints `Ultralight v1.4.0 (WebKit 615.1.18.100.1)`. `[LOCAL]`

### 1.2 UI bundle (`[LOCAL]`)

Newest bundle: `ui\871bdc42f9274379617b17be3714a1ec562eba0b\` (mtime 2026-12-19 00:49), 143 files.

- `index.html` (360 B): `<script type="module" crossorigin src="/static/index.js">`, `<link rel="stylesheet" crossorigin href="/assets/index.css">`, `<div id="root">`.
- `static\index.js` (4,534,361 B) plus ~50 lazily imported chunks (`navigator-view.js`, `window.js`, `profile.js`, ...).
- `assets\index.css` (20,970 B), fonts (`DMSans-*.ttf`, `Minecraft*.ttf`, `Roboto-*.ttf`), images (`bg.png`, `overworld.png`, ...).

### 1.3 Java side

`lunar.jar` contains all 39 `com.moonsworth.webosr` classes (verified with `jar tf`). The harness was compiled against it with `--release 17` and run on Lunar's own Zulu 17 JRE. `[LOCAL]`

---

## 2. Harness

`%TEMP%\swarm\webosr-spike\src\WebOSRSpike.java`, one file, Java 17 bytecode, runs on Lunar's JRE 17.

### 2.1 Classes and methods used (`[LOCAL]`)

| Class | Members used |
|---|---|
| `com.moonsworth.webosr.wrappers.WebOSR` | `loadLibraries()`, `createEngine(Logger, UltralightConfig, ThreadConfig)` |
| `config.UltralightConfig` | `resourcePath="resources/"`, `renderer=Renderer.CUSTOM`, `customRenderer`, `fileSystem`, `clipboard`, `system`, `animationTimer`, `scrollTimer` |
| `config.EngineConfig` (super) | `remoteDebugPort` left null (no inspector) |
| `config.SystemConfig` | `display=0`, `window=<HWND>` |
| `config.ThreadConfig` | `renderTimer=updateTimer=1/120 s` |
| `config.BrowserConfig` | `width=854`, `height=480`, `initialScale=1.0`, `session`, `eventHandler`, `accelerated=false`, `transparent=false`, `javascript=true`, `images=true`, `initialFocus=true` |
| `wrappers.WebEngine` | `invokeIteration()`, `createSession("webosr-spike", false)`, `createBrowser(BrowserConfig)`, `stop()`, `close()` |
| `wrappers.Browser` | `load("file:///index.html")`, `texture()`, `consume()`, `triggerFocus(true)`, `eval(String)` -> `NativeFuture`, `evalNoResult(String)`, `bindFunction("lunarInternalInvoke", FunctionJS)`, `close()`, `width()`, `height()` |
| `wrappers.Browser.Listener` | `onBeginLoad`, `onWindowObjectReady`, `onDocumentReady`, `onFinishLoad`, `onFailLoading`, `onNetworkRequest`, `onEnforcePublicKey`, `onChangeTitle`, `onChangeURL` |
| `wrappers.NativeFuture` | `isDone()`, `get(0, MILLISECONDS)` |
| `wrappers.Session` | handle only (`name()`/`isPersistent()` are not callable, see 3.3) |
| `gpu.GraphicsDriver` | `createTexture()`, `allocateTextureData()`, `uploadToTexture()`, `readTexture()`, `deleteTexture()` |
| `gpu.Renderer` | `CUSTOM` |
| `handler.FileSystem` | `onRequest(String)` -> `Payload(ByteBuffer, length, mimeType, statusCode)`, `doesResourceExist(String)` |
| `handler.Clipboard` | `read()`, `write(String)`, `clear()` |
| `handler.Logger` | `onBrowserMessage(...)`, `onStandardOut(...)`, `onStandardErr(...)` |
| `handler.FunctionJS` | `invoke(PromiseJS, Browser, String, String[])` |
| `wrappers.PromiseJS` | `_resolve(String)` |

### 2.2 Shape of the harness

1. `WebOSR.loadLibraries()` under `-Djava.library.path=<scratch>\natives`.
2. `UltralightConfig` with the custom driver, UI `FileSystem`, clipboard, hidden window handle and `Renderer.CUSTOM`.
3. `WebOSR.createEngine(...)`, then pump `invokeIteration()`.
4. `createSession`, `createBrowser` at 854x480, `bindFunction("lunarInternalInvoke", ...)`, `load("file:///index.html")`, `triggerFocus(true)`.
5. Pump loop: `invokeIteration()`, `browser.texture()`, `browser.consume()`, sleep 5 ms. The `texture()` pull is what makes the binding upload frames.
6. Diagnostics via `eval` (DOM, store walk, JSON.parse/console patches), then save captured BGRA uploads to PNG.

Run line (PowerShell, from scratch):

```
java -Djava.library.path=natives -Dspike.helper=natives\window_helper.dll -Dspike.natives=natives `
     -cp "<lunar.jar>;out" WebOSRSpike "<uiDir>" 20
```

### 2.3 GraphicsDriver capture

`allocateTextureData(id, w, h, src, stride)` sizes a heap buffer; `uploadToTexture(id, level, stride, x, y, w, h, src, offset)` copies rows into it; `readTexture` copies back out. Argument order was confirmed empirically from the first native upload: `a2=0 a3=3424 a4=0 a5=0 a6=854 a7=480 rem=1643520 off=0`, i.e. `(level, stride, x, y, w, h, offset)`. `[LOCAL]`

---

## 3. Errors hit and fixes applied

| # | Symptom | Cause | Fix |
|---|---|---|---|
| 3.1 | `WebOSR.createEngine` throws `IllegalStateException: Failed to get window handle` (logged as `[ul-err] WARNING ... threw class std::runtime_error`). | The binding creates a WGL context even with `Renderer.CUSTOM`; `SystemConfig.window` must be a real `HWND`. Lunar's own bridge reports `display=0` on Windows, `window=GLFW HWND` (`uatmrtrbgmbiel.java`). | Wrote a 2-function Rust JNI cdylib (`window_helper.rs` -> `window_helper.dll`, no crates, links `user32`) exporting `WebOSRSpike.createWindow()`: `CreateWindowExW("STATIC", hidden, 16x16)` plus a `GetMessageW` pump thread. An AWT window was tried first but JDK 17 has no public `Component.getPeer()`. |
| 3.2 | `Could not load resource: resources/icudt67l.dat, FileSystem::FileExists() returned false ... Aborting.` | Ultralight resources are fetched through the `FileSystem` interface, not the OS file system. | `FileSystem` resolves URLs against two roots: the UI bundle and the natives dir (mirroring Lunar's `laqwrzvaqkukmg`, which adds the natives dir to its search roots). |
| 3.3 | `UnsatisfiedLinkError: 'java.lang.String com.moonsworth.webosr.wrappers.Session.name()'` | The installed `lunar.jar`'s `Session` declares `name()`/`isPersistent()` while the binding exports `Session_getName`/`Session_persistent` - a jar/binding version mismatch. | The harness does not call those methods. No install file was touched. |
| 3.4 | Page finished loading (`documentReady`, `readyState=complete`) but `#root` stayed empty and no console output appeared. | The absolute asset paths (`/static/index.js`) resolve against the `file://` origin root. Loading `file:///C:/.../index.html` made them resolve to `C:/static/index.js`. Lunar's own entry is the virtual root `file:///index.html` (doc 131, section 1.3). | Load `file:///index.html`; the `FileSystem` maps `/static/...`, `/assets/...` onto the bundle root. |
| 3.5 | After 3.4, the module ran but React never mounted; `document.body.innerText` empty. | The bundle gates mounting on `window.lunar && window.lunarReady` and retries every 500 ms (`Attempting to bind to Lunar (attempt #N)`). | Injected Lunar's own shim (`fiqkzbejvrojso.oddxiiulnqffam`, verbatim shape) at `onDocumentReady`, and bound `lunarInternalInvoke` with `bindFunction`. Console then showed `Lunar found!`. |
| 3.6 | Bridge replies were ignored by the app. | The `FunctionJS` callback receives the bound function name as its first string and all JS arguments in the array: `name="lunarInternalInvoke"`, `jsArgs=[provider, method, ...args]`. | Keyed payload replies on `jsArgs[0]=="requestPayload"` and `jsArgs[1]=<payload>`. |
| 3.7 | `TypeError: undefined is not an object (evaluating 'e.meta.lunarInfo.scale')` (error boundary, `/` route). | The parsed reply is dispatched straight into the slice reducer, so `action.payload = reply`. Reducers read `t.payload.lunarInfo`, i.e. the reply must **be** the payload object - an extra `{"payload": ...}` wrapper makes `payload.lunarInfo` undefined and `initMetadata` overwrites the default with `undefined`. | Replies unwrapped: `{"lunarInfo": {...}, "loaded": true, "topbarVisible": false}`. |
| 3.8 | `TypeError: ... 'e.reduce'` in the translation selector (`_P` <- `xP` <- `s7` <- `FF1` <- `KF1`). | `mod.mods` became `undefined`: `initMods` sets `e.mods = t.payload.details`, and the mods reply had no `details` field. | Mods reply `{"details": []}`. |
| 3.9 | Diagnostic noise: the temporary probe action dispatched `{payload:{payload:{...}}}` and clobbered `meta.lunarInfo`, then clicked the error boundary's Refresh. | My own probe bug (same wrapper mistake as 3.7). | Probe removed; luckily it also proved the diagnosis. |

Diagnostics used in the page: patching `JSON.parse` and `console.error/warn` before reload, `window.onerror`/`unhandledrejection`, and walking the React fiber tree from `#root` to the redux provider (`probe-store.js`, `probe-dom.js`).

---

## 4. Result: what rendered

### 4.1 Load lifecycle (`[LOCAL]`)

From `run22.log`:

```
[fs] 200 file:///resources/icudt67l.dat (6463504 bytes)
[fs] 200 file:///index.html (360 bytes)
[fs] 200 file:///static/index.js (4534361 bytes)
[fs] 200 file:///assets/index.css (20970 bytes)
[load] begin frame=1 main=true file:///index.html
[load] windowObjectReady file:///index.html
[load] documentReady file:///index.html
[load] finish frame=1 main=true file:///index.html
[fs] 200 file:///assets/DMSans-Medium.ttf ... Roboto-Italic.ttf
```

Console: `Attempting to bind to Lunar (attempt #1)` -> `Lunar not found... retrying again` -> `Attempting to bind to Lunar (attempt #2)` -> `Lunar found!`.

Bridge traffic after mount: `requestPayload` for `metadata, language, accounts, mods, settings, skyblock, waypoints, assetsClient, friends, conversations, hostedWorlds, colors, cosmeticPreview, uiState, notification`; `unregisterPayload` for the same; `uiState.setScrollPageSize(854, 480)`; `setActiveRoute("/")`.

### 4.2 DOM (`[LOCAL]`)

Before the route event (`probe-dom.js`):

```json
{"rootChildren":1,"htmlLen":224,
 "html":"<div class=\"c-JJMhY\"><div class=\"c-hinyfY\"><section aria-label=\"Notifications alt+T\" ...></section></div></div>",
 "bodyBg":"rgba(0, 0, 0, 0)","childTag":"DIV","childRect":[0,0,854,480],"childDisplay":"block"}
```

After pushing the host's route event (`lunarInternalAccept('route', {route:'/home'})`) an empty route container appears: `<div class="c-cKJuUH"> </div>`. No text content.

Store after mount: 15 slices (`auth, meta, profile, mod, assetsclient, conversation, lang, hostedworld, settings, skyblock, uiState, windowStack, waypoint, colors, storePreview`); `meta.lunarInfo` populated, `mod.mods=[]`, `auth.loaded=true`. `[LOCAL]`

### 4.3 Pixels (`[LOCAL]`)

- Texture: id 1, 854x480, stride 3424 (rows 8-byte aligned from 3416).
- `webosr-first.png`: the first upload, full frame with a valid stride - **uniformly white** (the blank page background; CSS sets no body colour and the only mounted content is an empty section).
- `webosr.png`: final state after later uploads - 408,964 of 409,920 pixels non-black, with a thin diagonal artifact. The later uploads carry `stride=0, offset=3424`, i.e. incremental/offset semantics different from the first full-frame upload; replaying them as full frames skews the image by one row. The clean first frame has no artifact. Correctly consuming incremental uploads is future work.

### 4.4 Why the menu itself is not drawn (`[LOCAL]`/`[INFERRED]`)

The app renders only a notifications layer and an empty route outlet. The menu windows are host-driven: `bK1` mounts window components from `uiState.windows`, and route content is fed by `route`/`data:*` events pushed from the game. A stub bridge that only answers `requestPayload` with minimal shapes cannot populate that. Getting a real screenshot requires porting Lunar's payload providers (window state, settings features, mods, language, friends, ...) - the platform-service layer, not the browser.

---

## 5. What this proves

- The browser half is solved: Ultralight + `WebOSR-Binding` run offscreen on Java 17, no Minecraft, no visible window, no OpenGL context of our own, and produce a capturable texture. `[LOCAL]`
- The Java half is composable: `com.moonsworth.webosr` needs only `Logger`, `FileSystem`, `Clipboard`, `GraphicsDriver`, a hidden `HWND` and the JS function bus - matching doc 131's finding that the package has no dependency on `com.moonsworth.lunar`. `[LOCAL]`
- The remaining work is 1:1 host behavior: the payload providers and event stream. `[INFERRED]`

---

## 6. Licensing notes

- Ultralight is a commercial SDK from Ultralight Labs: free for non-commercial use, a paid license is required for commercial distribution. Any product that bundles `Ultralight.dll`/`WebCore.dll` inherits that obligation. `[INFERRED]` from the SDK's licensing model; no license text ships in the install.
- `%USERPROFILE%\.lunarclient\licenses\` contains 50+ third-party notices (Fabric, LWJGL, Guava, Mixin, OptiFine, ReplayMod, ...) but **no Ultralight, WebKit or WebCore notice**. `[LOCAL]`
- `WebOSR-Binding.dll` and `com.moonsworth.webosr` are Lunar/Moonsworth's own code. `[LOCAL]` (package manifest `lunar_lib-webosr`).
- This spike only loads the DLLs locally from the user's own install; nothing is redistributed.

---

## 7. WebView2 fallback

Tried and blocked by the environment, not by the UI assets: `[LOCAL]`

- WebView2 runtime **is** installed: `C:\Program Files (x86)\Microsoft\EdgeWebView\Application\159.0.4402.72` (registry `pv` under `EdgeUpdate\Clients\{F3017226...}`).
- No WebView2 SDK host is available (`Microsoft.Web.WebView2.Core.dll`/WinForms not present), and no `msedge.exe` exists at any of the three standard locations; no Chrome, Brave, Opera or Firefox either.
- `msedgewebview2.exe --headless --screenshot ...` spawns processes and creates a profile but writes no screenshot - it is a runtime, not a browser front end.

So a 1:1 Chromium reference screenshot of the same `index.html` could not be produced here. It would also need the same `window.lunar` shim plus host payloads to show any UI, so its value as a reference is limited to asset loading unless the shim is injected too.

---

## 8. Follow-ups

1. Port Lunar's payload providers (start with `uiState.windows`, settings features, mods) to make the menu render.
2. Handle incremental `uploadToTexture` calls (stride 0 + offset) properly, or capture only full-frame uploads.
3. Wire the `lunarInternalAccept` event stream (`data:*`, `route`, `option:update`).
4. Optional: inspector on port 9222 (`remoteDebugPort`) to debug the UI in a DevTools front end.
