---
name: webosr-ui
description: Host, extend or debug Lunar's WebOSR HTML UI (Ultralight) - engine boot, the lunarInternalInvoke/lunarInternalAccept bridge, per-route payload providers and the offscreen/in-game integration. Use when working on Lunar's HTML menu or HUD screens, the webui HUD element or JS payloads.
---

# WebOSR UI (Lunar's HTML interface)

WebOSR is Lunar's HTML UI runtime: **Ultralight 1.4.0** (WebKit 615.1.18.100.1) wrapped by Lunar's
own JNI binding `WebOSR-Binding.dll` and the self-contained Java package `com.moonsworth.webosr`.
It is not CEF and not Chromium. Dossiers: `research/131` (architecture), `research/132`
(offscreen spike and every fix), `research/134` (payload providers per route). Load them for the
full tables; this skill is the working rule set.

## Local artifacts

| What | Path |
|---|---|
| UI bundle (React SPA) | `%USERPROFILE%\.lunarclient\ui\<sha1>\` - `index.html`, `static/index.js` (~4.5 MB), `assets/index.css`, lazy chunks |
| Natives (Windows x64) | `%USERPROFILE%\.lunarclient\offline\multiver\natives\<id>\` - `UltralightCore.dll`, `WebCore.dll`, `Ultralight.dll`, `WebOSR-Binding.dll`, `resources\icudt67l.dat`, `cacert.pem` |
| Runtime | Lunar's shipped Zulu 17.0.21.1 x64 under `%USERPROFILE%\.lunarclient\jre\...` |
| Lunar sources | `%TEMP%\lunar-full-src` (`com.moonsworth.webosr`, `...client.ui.osr`) |

The zip names say x86 but every PE is x64 (`0x8664`). The webosr classes are Java 16 bytecode
(major 60) and the Lunar game classes Java 17 (major 61): Java 17 is the intended runtime, not a
port target. `com.moonsworth.webosr` imports nothing from `com.moonsworth.lunar`, so it can be
hosted without the Lunar client.

## Official facts (131/132, both `[LOCAL]`)

- The engine banner the spike printed is `Ultralight v1.4.0 (WebKit 615.1.18.100.1)` - quote it
  instead of guessing the WebKit version.
- `lunar.jar` contains all 39 `com.moonsworth.webosr` classes; the runtime is Zulu 17.0.21.1.
- UI bundle selection: the newest `<ui>/<sha1>` directory that has both `index.html` and
  `static/index.js`; the `ui/` parent never qualifies (`laqwrzvaqkukmg`).
- Network policy (`fiqkzbejvrojso.onNetworkRequest`): `file:` always; https only to the
  Lunar/Moonsworth/CDN allowlist (lunarclient.com, lunarclientprod.com, lunarclientdev.com,
  lunarclientcdn.com, moonsworth.com/.store, mymoonsworth.store, mcstats.com/cloud,
  gstatic.com, ingest.sentry.io, googletagmanager.com, googleoptimize.com, fonts.googleapis.com,
  moonsworthllc.workers.dev, sky.shiiyu.moe, nmsr.nickac.dev, klipy.com, cdn.jsdelivr.net,
  cdn.discordapp.com, pbs.twimg.com, static-cdn.jtvnw.net, yt3.googleusercontent.com,
  yt3.ggpht.com); `localhost:3000` only in debug; `-Dlunar.webosr.noFilter` disables the filter.
- The remote inspector (`createInspector`, port 9222) is enabled outside production - use it to
  debug payloads.
- Licensing: Ultralight is free for non-commercial use and needs a commercial licence to
  distribute; the UI bundle and natives stay read-only private use.

## Boot sequence (spike-proven order, `research/132`)

1. Natives: `-Djava.library.path=<natives>`; preload the MSVC runtime, then
   `WebOSR.loadLibraries()`.
2. Config: `UltralightConfig.resourcePath = "resources/"` (resolved through the FileSystem, which
   must serve `icudt67l.dat`), a renderer (`CUSTOM` + `GraphicsDriver`, or
   `OPENGL_DEDICATED` / `OPENGL_DEFERRED` - AMD picks deferred), our `FileSystem`, `Clipboard`,
   `Logger`, `SystemConfig.window = <HWND>` with `display = 0` on Windows, `ThreadConfig` at
   1/120 s.
3. `WebOSR.createEngine(logger, cfg, threads)`, then `engine.setTimers(threads)`.
4. `engine.createSession("<name>", false)`; `engine.createBrowser(BrowserConfig{width, height,
   initialScale:1, session, eventHandler, accelerated:false, transparent:false, javascript:true,
   images:true, initialFocus:true})`.
5. `browser.bindFunction("lunarInternalInvoke", functionBus)` with every provider child already
   registered.
6. `browser.load("file:///index.html")` - the virtual root, never a `file:///C:/...` path -
   then `browser.triggerFocus(true)`.
7. On `onDocumentReady`, eval the `window.lunar` shim and set `lunarReady` for the host.
8. Every frame on the engine-owning thread: `engine.invokeIteration()`, `browser.texture()`,
   `browser.consume()`.

A hidden 16x16 Win32 `STATIC` window plus a message-pump thread is enough for
`SystemConfig.window`: even `Renderer.CUSTOM` creates a WGL context and otherwise fails with
`IllegalStateException: Failed to get window handle`.

## Bridge contract

- JS -> Java: `window.lunarInternalInvoke(name, ...stringArgs)` ->
  `FunctionBus.invoke(PromiseJS, Browser, name, args)`. `name` is a provider child or a
  `@CallbackJS` routine. Arguments convert to String, int, double, boolean, float, long, short,
  byte, char, enum or UUID; `Browser`, `PromiseJS` and `String[]` are injected by type. Returns
  are strings (`Gson` fallback for JSON shapes).
- The `FunctionJS` callback receives the bound function name as its first string and all JS
  arguments in the array: `name = "lunarInternalInvoke"`, `jsArgs = [provider, method, ...args]`.
  Key replies on `jsArgs[0]`.
- Java -> JS: `window.lunarInternalAccept(name, json)`. Events: `data:<provider>`,
  `route` (`{route, state}`), `overlay`, `option:update`, `pickedColor`
  (`{hue,saturation,brightness,alpha}`), `lunarEvalResult`. The JS also subscribes to
  `model:hover`, `model:select`, `rewind-render`, `rewind-scroll`,
  `rewind-toggle-fullscreen`, `waypoints:searchResult`, `promotion:claimSuccess`, `gameTexture`.
- Two shims: the in-game driver shim maps `requestPayload(name, arg)` to
  `lunarInternalInvoke("requestPayload", name, arg)`; the standalone main-menu shim maps it to
  `lunarInternalInvoke(name, "provide", arg)`. Both use a custom-event bus because Ultralight
  cannot construct `EventTarget` directly.
- Sync callbacks queue on a 4096-slot main-actor queue drained by `invokeIteration`; async ones
  run inline on the engine thread. The bundle mounts only when `window.lunar` and
  `window.lunarReady` are both set, and retries every 500 ms.

## Payloads

Replies are dispatched **unwrapped** into the redux slice: the reply object *is*
`action.payload`. Two mandatory shapes:

- `metadata` must carry `lunarInfo.scale` as a number (`initMetadata` reads `payload.lunarInfo`).
- `mods` must carry `details` as an array; `[]` boots (`initMods` does `mods = payload.details`).

The shell requests 15 payloads at mount, before any route renders: `metadata, language,
accounts, mods, settings, skyblock, waypoints, assetsClient, friends, conversations, hostedWorlds,
colors, cosmeticPreview, uiState, notification`. `uiState` is
`{windows:{<id>:{x,y,width,height,fullscreen,shown}}, sorts, quickNavigation}`; window ids are
host-chosen and the JS mounts whatever id the host sends.

The JS bridge singleton exposes 39 top-level provider objects. The full provider catalog,
per-provider callback counts and signatures are `research/134` §2, §6 and §9. Route-specific
extras beyond the 15-payload baseline (`research/134` §3-4):

| Route | Extras | Distinct calls |
|---|---:|---:|
| `/profile_viewer` | 0 | 0 |
| `/hud` | 0 | 2 |
| `/store_preview_escape_menu` | 0 | 4 |
| `/language` | 0 | 3 |
| `/marker_wheel` | 1 | 1 |
| `/multiplayer_wrapped` | 1 | 1 |
| `/screenshot_upload` | 1 | 1 |
| `/profile_import` | 1 | 2 |
| `/spray_wheel` | 1 | 3 |
| `/configure_waypoint` | 1 | 6 |
| `/spirit_leap` | 1 | 7 |
| `/profile_share` | 1 | 8 |
| `/profit_tracker` | 1 | 4 |
| `/shader_cloak_editor` | 1 | 13 |
| `/emote_wheel` | 2 | 4 |
| `/home`, `/home_wrapped` | 2 in-game / 8 main menu | 21 |
| `/rewind_effects` | 2 | 5 |
| `/server_discovery` | 2 | 14 |
| `/rewinds_list` | 3 | 15 |
| `/navigator` | 4 | 30 |
| `/locker` | 9 | 40+ |
| `/rewind` | 12 | 60+ |

Start with `/profile_viewer` then `/hud` to prove the pipeline. `/rewind` is a full editor -
reuse Lunar's own `cvwkenryoxxgqq` package rather than reimplementing it.

## Route control and payload overrides (helper, 2026-12-20)

Driving a mounted page from our side without touching the bundle
(`java/ojbs-helper/src/OjbsHelper.java`, "Route/payload control" block):

- `setWebUiRoute(route)` queues the same `lunarInternalAccept('route', {route, state:{}})`
  event the real host pushes. The eval runs on the next browser iteration
  (`webUiFlushRoute`), **never from inside a bridge callback** - evaluating
  `lunarInternalAccept` synchronously while the bridge is dispatching re-enters Ultralight.
- Pending route state (`wuPendingRoute`, `wuRoutePending`) is guarded by `WU_LOCK`, and a
  repeated route within 1 s is folded into the earlier push. Route strings are capped at
  `WU_ROUTE_MAX = 256` and blank input is ignored.
- `setWebUiPayload(provider, json)` overrides one provider reply: the next
  `requestPayload` for that name returns the JSON verbatim, and a mounted page also gets a
  `data:<provider>` push. Bounded table (16 entries, 8192 chars each, oldest dropped);
  `null` json removes the override. Use it to reproduce a payload shape without rebuilding.
- Edit-ring fallback: the screen probes `OjbsHelper.setWebUiRoute` reflectively
  (`probeWebSetRoute`, retried every `COS_PROBE_TICKS`); when absent it queues
  `webui|route|<route>` through `addModEdit("webui","route",route)` and
  `drainWebUiRouteRequests()` compacts those entries out of the ring in place, keeping
  every other pending edit. Same contract as the staff/cosmetics reflective getters.
- The Web UI tab's detail strip is table-driven: `WEB_ROUTE_EXTRA_PROVIDERS` is parallel to
  `WEB_ROUTES` (extras named from `research/134` §3), the 15-payload baseline is split
  across two lines, and each row shows `p<payloads> / c<calls>`. Keep the arrays the same
  length or the detail panel silently draws the wrong route's extras.

## Failure signatures and fixes

| Symptom | Cause | Fix |
|---|---|---|
| `IllegalStateException: Failed to get window handle` | no real `HWND` in `SystemConfig.window` | hidden STATIC window + message pump |
| `Could not load resource: resources/icudt67l.dat` | Ultralight resources go through `FileSystem`, not the OS | resolve against the UI bundle root and the natives dir |
| `UnsatisfiedLinkError: ... Session.name()` | jar/binding version mismatch in the installed pair | do not call `name()` / `isPersistent()` |
| `#root` empty after `documentReady` | absolute asset paths resolved against `file:///C:/...` | load the `file:///index.html` virtual root |
| React never mounts, "Attempting to bind to Lunar" | shim missing at document ready | inject `window.lunar` and bind `lunarInternalInvoke` first |
| Bridge replies ignored | keyed on the wrong argument | key on `jsArgs[0]`, payload `jsArgs[1]` |
| Route push does nothing or hangs the page | `lunarInternalAccept` evaluated inside a bridge callback | queue the route, eval it after the next iteration (`webUiFlushRoute`) |
| `e.meta.lunarInfo.scale` TypeError | reply wrapped as `{"payload": ...}` | reply unwrapped |
| `e.reduce` TypeError in translations | `mods.details` missing | `{"details": []}` |
| Texture skewed by one row | later uploads are incremental (`stride 0`, `offset`) | handle offset uploads or capture full frames only |

The first texture upload is the full frame (854x480, stride 3424 = 8-byte-aligned rows); later
uploads can be partial.

## Rules

- Never modify the Lunar install or the UI bundle; copy to `%TEMP%`.
- The bundle and the Ultralight natives are read-only private use, never redistributed.
  Ultralight is free for non-commercial use and needs a commercial licence to distribute.
- Payload shapes are Lunar's contract: do not invent fields. An unrecoverable provider stays an
  empty payload, never a plausible substitute.
- A route is not done when the SPA mounts; it needs real payloads and a screenshot. Runtime
  verification of routes is still open (`research/132` §4.4, `research/134` §8).
  As of 2026-12-20 `/home`, `/navigator`, `/server_discovery`, `/hud`, `/locker`,
  `/store_preview` and `/rewind` render in-game with zero console errors
  (`docs/plan/HUD-1TO1-PLAN.md`); the Locker lists 5,866 cosmetics.
- Keep every webosr type reflective in the helper so it still compiles against 1.8.9.

## Our integration

- `java/ojbs-helper/src/OjbsHelper.java` - the "Lunar Web UI (WebOSR host)" section (~line
  20242): HUD element `webui` at index `WEBUI_ELEMENT = 70`, `-Dojbs.webui=on|off` (default off),
  `-Dojbs.webui.ui`, `.natives`, `.key`, `.hwnd`. A failure disables webui only, never the HUD.
- `java/ojbs-helper/src/ojbs/ingame/Boot.java` - `seedWebOsr` (~1373) sets the
  `lunar.webosr.*` properties (`nativeDir`, `uiDir`, `bundlePath`, `texturesDir`, `jitDir`,
  `renderer=CUSTOM`) and stages the DLLs next to the game natives.
- `java/ojbs-helper/src/OjbsScreen.java` - `TAB_WEBUI = 8` route browser; clicking a route queues
  `webui|route|<route>` for Rust to drain (`OjbsHelper.addModEdit`).
