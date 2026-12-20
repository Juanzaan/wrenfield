# 134 - WebOSR payload providers per route

Status: research note, 2026-12-19. Scope: for every WebOSR route the Lunar UI opens, the
`lunarInternalInvoke` calls it makes, the `lunarInternalAccept` pushes it expects, and the
payload providers a host must answer to render it.

Tagging: `[LOCAL]` = read directly from a local artifact in this session (path cited).
`[INFERRED]` = reasoned from evidence, not directly observed.

Sources used:

- `research/131` (WebOSR architecture) and `research/132` (offscreen spike) in this repo.
- UI bundle `%USERPROFILE%\.lunarclient\ui\871bdc42f9274379617b17be3714a1ec562eba0b\`
  (`index.html`, `static/index.js` 4,534,361 B + 75 chunks) `[LOCAL]`.
- Decompiled Lunar sources `%TEMP%\lunar-full-src-named-v2\com\moonsworth\...` `[LOCAL]`.
- Scratch extracts: `%TEMP%\swarm\webosr-payload\` (`js_extract.json`, `java_provide.json`,
  `js_reducers.json`, `route_rows.json`, scripts).

---

## 0. Summary

- Every WebOSR page is the same React SPA document (`file:///index.html`); the route is pushed by
  Java as `lunarInternalAccept('route', {route, state})` and the app renders one of 24 route
  elements from a static router table. `[LOCAL]` (index.js route table at offset ~4,527,000).
- The JS bridge singleton (`q`, class `nB1`) exposes 39 top-level provider objects and their
  sub-providers, each with a wire name (`W9 extends b1`, `super("<bridge name>")`). `[LOCAL]`
- Payloads are pulled by the page: `window.lunar.requestPayload(name, argument)` ->
  `lunarInternalInvoke("requestPayload", name, argument)` in the in-game host, or
  `lunarInternalInvoke(name, "provide", argument)` in the standalone main-menu host. `[LOCAL]`
  (`fiqkzbejvrojso.oddxiiulnqffam`, `qfzdsprmulbzlx.nicfhoqxtpllwv`, `pzyfxozssldvxr:111-129`).
- Java replies with the provider JSON as a string. The reply is dispatched **unwrapped** into the
  Redux slice: `metadata` -> `{lunarInfo:{...}}`, `mods` -> `{details:[...]}` (spike fixes 3.7, 3.8).
- Java pushes updates with `lunarInternalAccept(name, json)`: `data:<provider>`, `route`,
  `overlay`, `option:update`, `pickedColor` (plus `rewind-render`, `rewind-scroll`,
  `rewind-toggle-fullscreen`, `model:hover`, `model:select`, `waypoints:searchResult`,
  `promotion:claimSuccess`, `gameTexture` read from the JS side). `[LOCAL]`
- The app shell requests 15 payloads at mount, before any route renders: `metadata, language,
  accounts, mods, settings, skyblock, waypoints, assetsClient, friends, conversations,
  hostedWorlds, colors, cosmeticPreview, uiState, notification`. `[LOCAL]` (index.js
  `fB1([...])` at 4,526,760; research/132 section 4.1 confirms the same list at runtime).
- Route-specific extras range from 0 (`/profile_viewer`, `/hud`, `/language`,
  `/store_preview_escape_menu`) to 12 (`/rewind`). The full provider catalog is section 2, the
  per-route tables section 3, the ranking section 4.
- Two different shims exist: the in-game driver shim (`fiqkzbejvrojso`, custom-event bus,
  `window.lunar.requestPayload` -> `lunarInternalInvoke("requestPayload", ...)`) and the
  standalone main-menu shim (`qfzdsprmulbzlx`, `window.lunar.requestPayload` ->
  `lunarInternalInvoke(name, "provide", ...)`). A host picks one; the spike used the first.
- The spike's remaining gap was exactly this data plane: with a stub bridge the page mounts, the
  redux store initialises 15 slices, but the route container is empty. Porting the providers in
  this note is the way to pixels.

---

## 1. The bridge contract

### 1.1 Wiring

`paxshppymnkzlg` creates the browser and binds the one JS entry point:

```
browser.bindFunction("lunarInternalInvoke", functionBus)
```

`[LOCAL]` `paxshppymnkzlg.java:112`. `FunctionBus` resolves the first argument as a registered
child name (provider) or a routine name (`@CallbackJS` value), converts string arguments to
`String/int/double/boolean/float/long/short/byte/char/enum/UUID`, injects `Browser`,
`PromiseJS` and `String[]` by type, and converts the return value back to a string
(`xpwvlnguesrjac` falls back to Gson for JSON-shaped returns). `[LOCAL]` `FunctionBus.java`,
`xpwvlnguesrjac.java`; detail in research/131 section 1.6.

### 1.2 The in-game shim (`fiqkzbejvrojso.oddxiiulnqffam`) `[LOCAL]` at :59-66

```js
if (!window.lunarInternalAccept) (function() {
  let eventBus = document.createElement("b");   // Ultralight can't construct EventTarget directly
  window.lunarInternalAccept = function(name, data) {
    eventBus.dispatchEvent(new CustomEvent(name, {detail: data}));
  };
  window.lunarReady = {READY};                    // host flag, false in the spike
  window.lunar = new Proxy({
    subscribe(name, cb)   { eventBus.addEventListener(name, cb); },
    unsubscribe(name, cb) { eventBus.removeEventListener(name, cb); }
  }, {
    get(obj, prop) {
      if (obj.hasOwnProperty(prop)) return obj[prop];
      return async (...args) => {
        let val = window[`lunarInternalInvoke`](prop, ...args);
        if (typeof val === 'symbol') return "";
        return val;
      };
    }
  });
})();
```

So `window.lunar.requestPayload(name, arg)` becomes `lunarInternalInvoke("requestPayload",
name, arg)`; `window.lunar.subscribe(event, cb)` listens on the custom-event bus fed by
`lunarInternalAccept`. The page mounts only when `window.lunar && window.lunarReady`.

### 1.3 The standalone main-menu shim (`qfzdsprmulbzlx.nicfhoqxtpllwv`) `[LOCAL]`

A literal string evaluated at document-ready. It implements `window.lunar` explicitly:
`setActiveRoute`, `setActiveOverlay`, `hideOverlay`, `onClick`, `openUri`, `copyToClipboard`,
`getClipboardString`, `playClickSound`, `setAllowKeybinds`, `setPickingColor`, `setScreen`,
`requestPayload(name, argument)` -> `lunarInternalInvoke(name, 'provide', argument||'')`,
`subscribe(name, cb)` (stores the sub, pulls once, then dispatches `{detail, target:null}`),
`unsubscribe(id)`, `unregisterPayload(){}`. `window.lunarInternalAccept(eventName, payload)`
fans out to matching subs, stripping a `data:` prefix for matching. `window.lunarReady = true`.

### 1.4 Payload reply rules (spike fixes 5-8)

From research/132 section 3, all `[LOCAL]`:

1. (3.4) Load `file:///index.html` (virtual root), not a `file:///C:/...` path; the FileSystem maps
   `/static/...` and `/assets/...` onto the bundle root.
2. (3.5) Inject the shim at `onDocumentReady` and bind `lunarInternalInvoke` first; the bundle
   retries every 500 ms until `window.lunar && window.lunarReady`.
3. (3.6) `FunctionJS.invoke(PromiseJS, Browser, name, jsArgs)` receives `name="lunarInternalInvoke"`
   and `jsArgs=[provider, method, ...args]`; reply keyed on `jsArgs[0]`.
4. (3.7) Reply with the payload object itself, never `{"payload": ...}`: the parsed reply is the
   redux `action.payload`. `metadata` must carry `lunarInfo.scale` as a number.
5. (3.8) `mods` must carry `details` (array; `[]` is enough to boot), because `initMods` does
   `e.mods = t.payload.details`.

### 1.5 Java -> JS push events `[LOCAL]`

| event | payload shape | source |
|---|---|---|
| `data:<provider>` | the provider's `lhzfvzitffngox()` JSON, as a JSON string | `rgzwjsopxlbbvu.tjtlaxevgdswsx` :842-850 |
| `route` | `{"route":"/home","state":{...}}` (`state` = `yqrlxlrxzcvqku.yzuerefjmhdybf()`) | `rgzwjsopxlbbvu` :536-540 |
| `overlay` | `{"params":{...},"state":true,"overlay":"friends"}` or `state:false` | `rgzwjsopxlbbvu` :712-716, 752-756, 797-801 |
| `option:update` | `[{"scope":"...","option":{...},"id":"..."}]` | `rgzwjsopxlbbvu.bjnmwuhvhgidbp` :437-455 |
| `pickedColor` | `{"hue":f,"saturation":f,"brightness":f,"alpha":1.0}` | `zdthopanofqskc` :280-284 |
| `lunarEvalResult` | async callback(token, result) the page invokes | `ienuuclzbshskb.ctltbcnkhhwrac` |

The JS side additionally listens for `model:hover`, `model:select` (locker),
`rewind-render`, `rewind-scroll`, `rewind-toggle-fullscreen` (rewind),
`waypoints:searchResult` (navigator), `promotion:claimSuccess`, `gameTexture`. `[LOCAL]`
(`.subscribe("...")` call sites in the chunks).

### 1.6 `uiState` window model `[LOCAL]` (index.js reducers)

`uiState` payload: `{windows:{<id>:{x,y,width,height,fullscreen,shown}}, sorts:{...},
quickNavigation:{...}}`. The `bK1` shell subscribes to `uiState.windows`, mounts window
components by id, keeps z-order from the `windowStack` slice, and exposes
`setWindowState/setWindowShown/subscribeWindowVisibility/...` to the window components. The window
ids are host-chosen; the JS registry mounts whatever id the host sends.

---

## 2. Provider catalog

`JS path` is the field path on the bridge singleton; `bridge name` is what goes on the wire
(first argument of `lunarInternalInvoke`, and the `data:` suffix). `Java provider` is the class
registered for that name in the Lunar registries (`fnlssyvcnmjeyh.ywmddizibhalam` for the
main-menu set, `pzyfxozssldvxr.qpoxlovygqcxso()` via `jffkdndbsimhup` services for the in-game
set). `payload fields` merges the Java `provide()`/JSON keys with the fields the JS reducers
actually read.

| JS path | bridge name | Java provider | callbacks | payload fields |
|---|---|---|---|---|
| `accounts` | `accounts` | `ztehswvcwjomcb.java` | 6 | accounts, addingAccount, loggingIn, selectedAccount |
| `analytics` | `analytics` | `ktzqrihiyutvgz.java` | 1 | - |
| `assets` | `assetsClient` | `vzirppwltzvujz.java` | 0 | - |
| `assets.friends` | `friends` | `-` | 0 | - |
| `assets.hostedWorld` | `hostedWorlds` | `-` | 0 | - |
| `conversation` | `conversations` | `ecywvtrfblplkz.java` | 31 | service, threads |
| `metadata` | `metadata` | `feaxlfwspexwio.java` | 0 | branch, fullGitHash, legacy, lunarInfo, minecraftVersion, minecraftVersionStr, modern, production, scale, sentrySendErrors, uiBranch, uiGitHash, version |
| `mods` | `mods` | `fvtevusoeetjfj.java` | 0 | details |
| `notification` | `notification` | `qvztktrzawnxly.java` | 3 | - |
| `home` | `homeButtons` | `eretmucbnjhswd.java` | 0 | buttons |
| `home.alerts` | `alerts` | `eegtbjgqxtizqb.java` | 2 | - |
| `home.blogPosts` | `blogPosts` | `BlogPostsBridge.java` | 1 | - |
| `home.navigation` | `homeNavigation` | `ctcvzqkequydww.java` | 0 | - |
| `home.social` | `socialMedia` | `qnzigcdbyruthc.java` | 4 | - |
| `home.theme` | `homeTheme` | `libxytmnxtgroc.java` | 18 | additions, balloonHighscore, id, isSelected, name, splash, theme, themes, year |
| `home.radio` | `homeRadio` | `rndfrzbzkbwofh.java` | 8 | currentSong, musicPlaying, volume |
| `cosmetic` | `cosmetics` | `-` | 0 | - |
| `cosmeticPreview` | `cosmeticPreview` | `indlklfpfmvnro.java` | 5 | - |
| `emote` | `emotes` | `-` | 0 | - |
| `spray` | `sprays` | `-` | 0 | - |
| `setting` | `settings` | `qdwfsmnaudxgys.java` | 6 | controls, features, general, performance, rewind |
| `profile` | `profiles` | `lrnltcxhfvylvz.java` | 0 | activeProfile, defaultProfiles, profiles |
| `profileImport` | `profileImport` | `abuzhjdbnjcpcd.java` | 2 | badlion, dawn, feather, maxImports |
| `profileShare` | `profileShare` | `jkyluhzjuxblpx.java` | 8 | active, displayName, maxProfiles, name, profiles |
| `savedSkin` | `savedSkins` | `gqltuanwwlhfez.java` | 7 | - |
| `waypoint` | `waypoints` | `-` | 0 | activeSortIndex, groups, knownDimensions, loadedWorld, server, waypoints |
| `waypoint.modImport` | `waypointModImport` | `fwlpqijgyyuucg.java` | 2 | - |
| `waypoint.map` | `waypointMap` | `remhjjghjshrfu.java` | 6 | - |
| `waypoint.importExport` | `waypointImportExport` | `-` | 0 | - |
| `waypoint.group` | `waypointGroup` | `lbuhbrewgfdvql.java` | 4 | - |
| `waypoint.groupImportExport` | `waypointGroupImportExport` | `wvlmeslvlmkfpm.java` | 6 | - |
| `waypoint.sort` | `waypointSort` | `-` | 0 | - |
| `waypoint.utility` | `waypointUtility` | `iuxmcafdlhtseg.java` | 2 | - |
| `language` | `language` | `adgzzuftwmqedr.java` | 6 | active, available, default, defaultLang, forceUnicode, japaneseGlyphVariants, lang |
| `rewind` | `rewind` | `sqyrmjsobwuvaq.java` | 22 | - |
| `rewind.timeline` | `rewindTimeline` | `ifuntfscdkmdro.java` | 20 | - |
| `rewind.properties` | `rewindProperties` | `idajnhjrxodeot.java` | 14 | - |
| `rewind.media` | `rewindMedia` | `fbjnkbycirinlq.java` | 7 | - |
| `rewind.timelinesList` | `rewindTimelinesList` | `wncglpqxrpwxic.java` | 5 | - |
| `rewind.export` | `rewindExport` | `pzwrhdvdpynobw.java` | 12 | - |
| `rewind.effects` | `rewindEffects` | `fsahqsayhgsjgx.java` | 1 | - |
| `rewind.list` | `rewindsList` | `thrtgvvsnsngwm.java` | 6 | - |
| `rewind.createProject` | `rewindCreateProject` | `zcsulxxpkplmgq.java` | 4 | options |
| `rewind.packs` | `rewindPacks` | `zyvixiydqnxqsw.java` | 0 | name, packs, path, type |
| `rewind.interaction` | `rewindInteraction` | `fgcgngsmszelps.java` | 4 | - |
| `rewind.dev` | `rewindDev` | `sdkeosqgagpynj.java` | 1 | - |
| `spiritLeap` | `spiritLeap` | `savumpiqdsgldl.java` | 7 | - |
| `skyblock` | `skyblock` | `abwjokbcmmxjkk.java` | 2 | isOnSkyBlock, locationId, locations, spiritLeap |
| `profitTracker` | `profitTracker` | `-` | 0 | - |
| `badges` | `badges` | `elqjugcomphhae.java` | 1 | - |
| `model` | `-` | `-` | 0 | - |
| `styngr` | `styngr` | `nvdckyihxixyzi.java` | 4 | - |
| `lunarPlus` | `lunarPlus` | `-` | 0 | - |
| `markers` | `markers` | `alqudrqzoboiyi.java` | 1 | - |
| `chatEmoji` | `chatEmoji` | `juonnqpzkyvcdj.java` | 3 | - |
| `screenshotUpload` | `screenshotUpload` | `nqkhpgvegjnpio.java` | 1 | - |
| `player` | `player` | `pjxnftrvvbbhby.java` | 0 | dimension, dimensionKey, location, name, world, x, y, z |
| `color` | `colors` | `oawxjegerczcdw.java` | 2 | colors |
| `promotion` | `promotion` | `adgnzhtnevthad.java` | 5 | - |
| `store` | `store` | `FriendApiLegacy.java` | 5 | - |
| `outfit` | `outfits` | `hvrejofnrtsnoa.java` | 5 | - |
| `shaderEditor` | `shaderEditor` | `sqejpymkthcesb.java` | 13 | - |
| `uiState` | `uiState` | `tukrorcfzhcqji.java` | 5 | quickNavigation, sorts, windows |
| `serverDiscovery` | `serverDiscovery` | `tbjtlfqqszygrh.java` | 8 | - |
| `serverPing` | `serverPing` | `wgkqfkbiazldln.java` | 1 | - |
| `serverPing.pending` | `-` | `-` | 0 | - |

Notes on the catalog:

- `-` in the Java column means the provider is registered by a class that the current corpus
  build did not name under that registry key (the bridge itself is real; e.g. `cosmetics` is
  served by `CosmeticsBridge`, whose callbacks exist but which my registry scan did not link).
  `[LOCAL]` for the callback names, `[INFERRED]` for the link.
- `model` has no bridge name: it is a JS-side model preview queue whose methods are local.
- `serverPing.pending` is a `Map` field, not a provider.
- Payload fields are the top-level keys only. Nested shapes (e.g. `settings.features`,
  `waypoints.waypoints[world][dim][]`) are read by the reducers and are listed in the reducer
  bodies in `%TEMP%\swarm\webosr-payload\js_reducers.json`.

---

## 3. Per-route tables

Every route is rendered inside the shell that already requests the 15 baseline payloads.
The baseline table below applies to **every** route; the per-route tables list only
**route-specific extras** on top of it, the wire-level calls (`bridgeProvider.method`) and the
pushes subscribed in that route bundle. `[LOCAL]` for the lists, `[INFERRED]` for the
"route bundle" attribution (deps resolved through `__vite__mapDeps` in index.js).

Baseline payloads (requested at mount, section 0):

| baseline payload | schema fields |
|---|---|
| `metadata` | branch, fullGitHash, legacy, lunarInfo, minecraftVersion, minecraftVersionStr, modern, production, scale, sentrySendErrors, uiBranch, uiGitHash, version |
| `language` | active, available, default, defaultLang, forceUnicode, japaneseGlyphVariants, lang |
| `accounts` | accounts, addingAccount, loggingIn, selectedAccount |
| `mods` | details |
| `settings` | controls, features, general, performance, rewind |
| `skyblock` | isOnSkyBlock, locationId, locations, spiritLeap |
| `waypoints` | activeSortIndex, groups, knownDimensions, loadedWorld, server, waypoints |
| `assetsClient` | opaque (pushed at runtime) |
| `friends` | opaque (pushed at runtime) |
| `conversations` | service, threads |
| `hostedWorlds` | opaque (pushed at runtime) |
| `colors` | colors |
| `cosmeticPreview` | opaque (pushed at runtime) |
| `uiState` | quickNavigation, sorts, windows |
| `notification` | opaque (pushed at runtime) |


Route-specific extras are counted against the baseline in section 4.

#### `/profile_viewer`

- chunk: `index11.js` - extras beyond baseline: 0 - calls: 0

| extra payload | schema fields |
|---|---|
| (none - baseline only) | - |

#### `/hud`

- chunk: `index3.js` - extras beyond baseline: 0 - calls: 2

| extra payload | schema fields |
|---|---|
| (none - baseline only) | - |

JS->Java: `mods.metadata`, `mods.properties`

#### `/store_preview_escape_menu`

- chunk: `cosmetic-preview-escape-menu.js` - extras beyond baseline: 0 - calls: 4

| extra payload | schema fields |
|---|---|
| (none - baseline only) | - |

JS->Java: `cosmeticPreview.checkout`, `cosmeticPreview.exitPreview`, `cosmeticPreview.openPreviewModal`, `cosmeticPreview.openStore`

#### `/language`

- chunk: `index4.js` - extras beyond baseline: 0 - calls: 10

| extra payload | schema fields |
|---|---|
| (none - baseline only) | - |

JS->Java: `colors.add`, `colors.remove`, `language.selectLanguage`, `language.setForceUnicode`, `language.setJapaneseGlyphVariants`, `settings.invokeAction`, `settings.reset`, `settings.setEditingKeybind`, `settings.stopEditingKeybind`, `settings.update`

Java->JS: `pickedColor`

#### `/marker_wheel`

- chunk: `marker-wheel-view.js` - extras beyond baseline: 1 - calls: 1

| extra payload | schema fields |
|---|---|
| `markers` | opaque (pushed at runtime) |

JS->Java: `markers.mark`

#### `/multiplayer_wrapped`

- chunk: `index6.js` - extras beyond baseline: 1 - calls: 1

| extra payload | schema fields |
|---|---|
| `serverDiscovery` | opaque (pushed at runtime) |

JS->Java: `serverDiscovery.openDiscovery`

#### `/screenshot_upload`

- chunk: `screenshot-upload-view.js` - extras beyond baseline: 1 - calls: 1

| extra payload | schema fields |
|---|---|
| `screenshotUpload` | opaque (pushed at runtime) |

JS->Java: `screenshotUpload.upload`

#### `/profile_import`

- chunk: `profile-import-view.js` - extras beyond baseline: 1 - calls: 2

| extra payload | schema fields |
|---|---|
| `profileImport` | badlion, dawn, feather, maxImports |

JS->Java: `profileImport.close`, `profileImport.importProfiles`

#### `/spray_wheel`

- chunk: `index14.js` - extras beyond baseline: 1 - calls: 3

| extra payload | schema fields |
|---|---|
| `sprays` | opaque (pushed at runtime) |

JS->Java: `sprays.selectSpray`, `sprays.showSprayLocker`, `sprays.spray`

#### `/configure_waypoint`

- chunk: `add-waypoint-view.js` - extras beyond baseline: 1 - calls: 7

| extra payload | schema fields |
|---|---|
| `player` | dimension, dimensionKey, location, name, world, x, y, z |

JS->Java: `colors.add`, `colors.remove`, `waypointGroup.createWaypointGroup`, `waypointGroup.updateWaypointGroup`, `waypointUtility.requestColor`, `waypoints.addWaypoint`, `waypoints.editWaypoint`

Java->JS: `pickedColor`

#### `/spirit_leap`

- chunk: `index13.js` - extras beyond baseline: 1 - calls: 7

| extra payload | schema fields |
|---|---|
| `spiritLeap` | opaque (pushed at runtime) |

JS->Java: `spiritLeap.close`, `spiritLeap.sendButtonPress`, `spiritLeap.sendMapPress`, `spiritLeap.setDefault`, `spiritLeap.setMap`, `spiritLeap.settings`, `spiritLeap.showMap`

#### `/profile_share`

- chunk: `profile-share-view.js` - extras beyond baseline: 1 - calls: 8

| extra payload | schema fields |
|---|---|
| `profileShare` | active, displayName, maxProfiles, name, profiles |

JS->Java: `profileShare.clipboardCode`, `profileShare.close`, `profileShare.copyCode`, `profileShare.importShared`, `profileShare.list`, `profileShare.preview`, `profileShare.share`, `profileShare.stopSharing`

#### `/profit_tracker`

- chunk: `index12.js` - extras beyond baseline: 1 - calls: 10

| extra payload | schema fields |
|---|---|
| `profitTracker` | opaque (pushed at runtime) |

JS->Java: `colors.add`, `colors.remove`, `settings.invokeAction`, `settings.reset`, `settings.setAdvancedMode`, `settings.setEditingKeybind`, `settings.stopEditingKeybind`, `settings.update`, `skyblock.releaseItemIcons`, `skyblock.setItemIcons`

Java->JS: `pickedColor`

#### `/shader_cloak_editor`

- chunk: `shader-cloak-editor-view.js` - extras beyond baseline: 1 - calls: 13

| extra payload | schema fields |
|---|---|
| `shaderEditor` | opaque (pushed at runtime) |

JS->Java: `shaderEditor.createSampler`, `shaderEditor.requestCustomShader`, `shaderEditor.requestDeleteSampler`, `shaderEditor.requestFeedAction`, `shaderEditor.requestHotReload`, `shaderEditor.requestSamplerFile`, `shaderEditor.requestSamplerRename`, `shaderEditor.toggleHiddenUniform`, `shaderEditor.toggleUniform`, `shaderEditor.updateMiscToggle`, `shaderEditor.updateResolution`, `shaderEditor.updateShaderType`, `shaderEditor.updateStaticShader`

#### `/home`

- chunk: `index.js` (inline component) - extras beyond baseline: 5 - calls: 21

| extra payload | schema fields |
|---|---|
| `homeButtons` | buttons |
| `homeRadio` | currentSong, musicPlaying, volume |
| `homeTheme` | additions, balloonHighscore, id, isSelected, name, splash, theme, themes, year |
| `promotion` | opaque (pushed at runtime) |
| `socialMedia` | opaque (pushed at runtime) |

JS->Java: `assets.friends.acceptFriendRequest`, `assets.friends.addFriend`, `assets.friends.denyFriendRequest`, `assets.friends.removeFriend`, `assets.friends.setPinnedFriend`, `conversation.createConversation`, `conversation.loadConversation`, `conversation.loadPinnedMessages`, `conversation.preSendAction`, `conversation.searchGifs`, `home.radio.close`, `home.theme.openWrapped`, `model.addModel`, `model.removeModel`, `model.updateModel`, `notification.dismiss`, `notification.invokeAction`, `notification.show`, `uiState.setSortState`, `uiState.setWindowShown`, `uiState.setWindowState`

#### `/home_wrapped`

- chunk: `index.js` (inline component) - extras beyond baseline: 5 - calls: 21

| extra payload | schema fields |
|---|---|
| `homeButtons` | buttons |
| `homeRadio` | currentSong, musicPlaying, volume |
| `homeTheme` | additions, balloonHighscore, id, isSelected, name, splash, theme, themes, year |
| `promotion` | opaque (pushed at runtime) |
| `socialMedia` | opaque (pushed at runtime) |

JS->Java: `assets.friends.acceptFriendRequest`, `assets.friends.addFriend`, `assets.friends.denyFriendRequest`, `assets.friends.removeFriend`, `assets.friends.setPinnedFriend`, `conversation.createConversation`, `conversation.loadConversation`, `conversation.loadPinnedMessages`, `conversation.preSendAction`, `conversation.searchGifs`, `home.radio.close`, `home.theme.openWrapped`, `model.addModel`, `model.removeModel`, `model.updateModel`, `notification.dismiss`, `notification.invokeAction`, `notification.show`, `uiState.setSortState`, `uiState.setWindowShown`, `uiState.setWindowState`

#### `/emote_wheel`

- chunk: `index2.js` - extras beyond baseline: 2 - calls: 4

| extra payload | schema fields |
|---|---|
| `emotes` | opaque (pushed at runtime) |
| `styngr` | opaque (pushed at runtime) |

JS->Java: `emotes.emote`, `emotes.selectEmote`, `emotes.showEmoteLocker`, `settings.update`

#### `/rewind_effects`

- chunk: `index8.js` - extras beyond baseline: 2 - calls: 5

| extra payload | schema fields |
|---|---|
| `rewind` | opaque (pushed at runtime) |
| `rewindEffects` | opaque (pushed at runtime) |

JS->Java: `rewindEffects.updateBoundingBoxes`, `rewindProperties.endPropertyUpdate`, `rewindProperties.startPropertyUpdate`, `rewindProperties.updatePropertyValue`, `rewindTimeline.selectLayer`

#### `/server_discovery`

- chunk: `index10.js` - extras beyond baseline: 2 - calls: 14

| extra payload | schema fields |
|---|---|
| `serverDiscovery` | opaque (pushed at runtime) |
| `serverPing` | opaque (pushed at runtime) |

JS->Java: `conversations.createConversation`, `conversations.loadConversation`, `conversations.sendConversationMessage`, `friends.join`, `hostedWorlds.inviteFriend`, `serverDiscovery.discoverServers`, `serverDiscovery.joinServer`, `serverDiscovery.loadAutocompleteSuggestions`, `serverDiscovery.loadServerModal`, `serverDiscovery.saveServer`, `serverDiscovery.searchServers`, `serverDiscovery.takePendingAnnouncementServerMappingsId`, `serverDiscovery.trackSectionNotInterested`, `serverPing.ping`

#### `/rewinds_list`

- chunk: `index9.js` - extras beyond baseline: 3 - calls: 18

| extra payload | schema fields |
|---|---|
| `rewind` | opaque (pushed at runtime) |
| `rewindCreateProject` | options |
| `rewindsList` | opaque (pushed at runtime) |

JS->Java: `colors.add`, `colors.remove`, `rewindCreateProject.init`, `rewindCreateProject.rename`, `rewindCreateProject.updateValue`, `rewindCreateProject.validate`, `rewindsList.consumeLauncherRecording`, `rewindsList.create`, `rewindsList.delete`, `rewindsList.getMissingMods`, `rewindsList.open`, `rewindsList.openLocation`, `settings.invokeAction`, `settings.reset`, `settings.setAdvancedMode`, `settings.setEditingKeybind`, `settings.stopEditingKeybind`, `settings.update`

Java->JS: `pickedColor`

#### `/navigator`

- chunk: `navigator-view.js` - extras beyond baseline: 4 - calls: 36

| extra payload | schema fields |
|---|---|
| `player` | dimension, dimensionKey, location, name, world, x, y, z |
| `waypointGroupImportExport` | opaque (pushed at runtime) |
| `waypointImportExport` | opaque (pushed at runtime) |
| `waypointModImport` | opaque (pushed at runtime) |

JS->Java: `colors.add`, `colors.remove`, `settings.invokeAction`, `settings.reset`, `settings.setAdvancedMode`, `settings.setEditingKeybind`, `settings.stopEditingKeybind`, `settings.update`, `waypointGroup.createWaypointGroup`, `waypointGroup.deleteWaypointGroup`, `waypointGroup.updateWaypointGroup`, `waypointGroupImportExport.copyWaypointGroups`, `waypointGroupImportExport.importWaypointGroupsFromClipboard`, `waypointGroupImportExport.importWaypointGroupsFromFile`, `waypointGroupImportExport.saveImportedWaypointGroups`, `waypointGroupImportExport.saveWaypointGroupsToFile`, `waypointImportExport.copyWaypoints`, `waypointImportExport.exportWaypoints`, `waypointImportExport.importWaypointsFromClipboard`, `waypointImportExport.importWaypointsFromFile`, `waypointImportExport.saveImportedWaypoints`, `waypointMap.mapDrag`, `waypointMap.mapZoomBy`, `waypointMap.resetMapInteraction`, `waypointMap.setMapDimensions`, `waypointMap.showMap`, `waypointModImport.searchForWaypoints`, `waypointSort.setActiveSortIndex`, `waypointSort.updateWaypointSortIndexes`, `waypointUtility.requestColor`, `waypoints.addWaypoint`, `waypoints.deleteWaypoint`, `waypoints.editWaypoint`, `waypoints.setEnabled`, `waypoints.teleportToWaypoint`, `waypoints.toggleVisibility`

Java->JS: `pickedColor`, `waypoints:searchResult`

#### `/locker`

- chunk: `index5.js` - extras beyond baseline: 10 - calls: 50

| extra payload | schema fields |
|---|---|
| `badges` | opaque (pushed at runtime) |
| `cosmetics` | opaque (pushed at runtime) |
| `emotes` | opaque (pushed at runtime) |
| `homeButtons` | buttons |
| `lunarPlus` | opaque (pushed at runtime) |
| `outfits` | opaque (pushed at runtime) |
| `savedSkins` | opaque (pushed at runtime) |
| `socialMedia` | opaque (pushed at runtime) |
| `sprays` | opaque (pushed at runtime) |
| `styngr` | opaque (pushed at runtime) |

JS->Java: `badges.equip`, `colors.add`, `colors.remove`, `cosmetics.markAllAsSeen`, `cosmetics.markAsSeen`, `cosmetics.previewCosmetics`, `cosmetics.requestData`, `cosmetics.setCosmeticFavorite`, `cosmetics.sync`, `cosmetics.toggleCosmetic`, `cosmetics.unequipAll`, `cosmetics.updateCosmeticOption`, `emotes.add`, `emotes.emote`, `emotes.remove`, `emotes.selectEmote`, `emotes.showEmoteLocker`, `emotes.unequipAll`, `lunarPlus.hidePlus`, `lunarPlus.setColor`, `lunarPlus.setLogoColor`, `outfits.add`, `outfits.delete`, `outfits.rename`, `outfits.setDefault`, `outfits.setFavorite`, `savedSkins.add`, `savedSkins.apply`, `savedSkins.delete`, `savedSkins.rename`, `savedSkins.save`, `savedSkins.setFavorite`, `savedSkins.updateSkinType`, `settings.invokeAction`, `settings.reset`, `settings.setAdvancedMode`, `settings.setEditingKeybind`, `settings.stopEditingKeybind`, `settings.update`, `socialMedia.openSocialMedia`, `sprays.add`, `sprays.remove`, `sprays.selectSpray`, `sprays.showSprayLocker`, `sprays.spray`, `sprays.unequipAll`, `styngr.addJam`, `styngr.previewJam`, `styngr.removeJam`, `styngr.stopPreview`

Java->JS: `model:hover`, `model:select`, `pickedColor`

#### `/rewind`

- chunk: `index7.js` - extras beyond baseline: 10 - calls: 89

| extra payload | schema fields |
|---|---|
| `rewind` | opaque (pushed at runtime) |
| `rewindCreateProject` | options |
| `rewindDev` | opaque (pushed at runtime) |
| `rewindExport` | opaque (pushed at runtime) |
| `rewindInteraction` | opaque (pushed at runtime) |
| `rewindMedia` | opaque (pushed at runtime) |
| `rewindPacks` | name, packs, path, type |
| `rewindProperties` | opaque (pushed at runtime) |
| `rewindTimeline` | opaque (pushed at runtime) |
| `rewindTimelinesList` | opaque (pushed at runtime) |

JS->Java: `colors.add`, `colors.remove`, `rewind.clickPreview`, `rewind.exit`, `rewind.goEnd`, `rewind.goStart`, `rewind.pause`, `rewind.redo`, `rewind.reload`, `rewind.save`, `rewind.setInputFocused`, `rewind.setPlayhead`, `rewind.setPreviewMode`, `rewind.setQuartersOverlay`, `rewind.setRuleOfThirdsOverlay`, `rewind.setZoom`, `rewind.showSettings`, `rewind.startPlayheadDrag`, `rewind.stopPlayheadDrag`, `rewind.undo`, `rewind.updateEditorLayout`, `rewind.updatePreviewWindow`, `rewindCreateProject.init`, `rewindCreateProject.updateValue`, `rewindCreateProject.validate`, `rewindDev.goToTick`, `rewindExport.addToRenderQueue`, `rewindExport.downloadFfmpeg`, `rewindExport.export`, `rewindExport.exportProject`, `rewindExport.exportScreenshot`, `rewindExport.removeTimeline`, `rewindExport.renderTimeline`, `rewindExport.resetPropertyValue`, `rewindExport.setRenderRegion`, `rewindExport.startRenderQueue`, `rewindExport.stopRendering`, `rewindExport.updatePropertyValue`, `rewindInteraction.hide`, `rewindInteraction.nametag`, `rewindInteraction.setAsCameraTarget`, `rewindInteraction.skin`, `rewindMedia.addLayer`, `rewindMedia.importMedia`, `rewindMedia.moveMedia`, `rewindMedia.newFolder`, `rewindMedia.onClick`, `rewindMedia.removeMedia`, `rewindMedia.rename`, `rewindProperties.addProperty`, `rewindProperties.deletePropertyValue`, `rewindProperties.endPropertyUpdate`, `rewindProperties.handlePropertyButton`, `rewindProperties.keyframe`, `rewindProperties.nextKeyframe`, `rewindProperties.previousKeyframe`, `rewindProperties.removeProperty`, `rewindProperties.resetPropertyValue`, `rewindProperties.setPropertyEnabled`, `rewindProperties.setPropertyExtended`, `rewindProperties.setShowKeyframesInTimeline`, `rewindProperties.startPropertyUpdate`, `rewindProperties.updatePropertyValue`, `rewindTimeline.addLayer`, `rewindTimeline.addTrack`, `rewindTimeline.cut`, `rewindTimeline.deleteTrack`, `rewindTimeline.linkLayers`, `rewindTimeline.moveKeyframes`, `rewindTimeline.moveLayer`, `rewindTimeline.moveLayers`, `rewindTimeline.selectKeyframes`, `rewindTimeline.selectLayers`, `rewindTimeline.setShowKeyframes`, `rewindTimeline.setTrackEnabled`, `rewindTimeline.trimLayer`, `rewindTimeline.unselectKeyframe`, `rewindTimeline.unselectLayer`, `rewindTimelinesList.deleteTimeline`, `rewindTimelinesList.duplicateTimeline`, `rewindTimelinesList.editTimelineName`, `rewindTimelinesList.newTimeline`, `rewindTimelinesList.selectTimeline`, `settings.invokeAction`, `settings.reset`, `settings.setAdvancedMode`, `settings.setEditingKeybind`, `settings.stopEditingKeybind`, `settings.update`

Java->JS: `pickedColor`, `rewind-render`, `rewind-scroll`, `rewind-toggle-fullscreen`


### 3.1 Route notes and minimal host data

- `/home`, `/home_wrapped` - the only route with a second host. Standalone main menu
  (`fnlssyvcnmjeyh`) registers `accounts, alerts, blogPosts, homeButtons, homeNavigation,
  homeRadio, homeTheme, language, metadata, route, socialMedia, store` and streams
  `friends, friendsChat, assetsClient`. Minimum for a main-menu render: `metadata.lunarInfo`
  (with numeric `scale`), `language`, `accounts`, `mods.details`, `settings`, `skyblock`,
  `waypoints`, `assetsClient`, `friends`, `conversations`, `hostedWorlds`, `colors`,
  `cosmeticPreview`, `uiState`, `notification`, `homeButtons.buttons`, `homeTheme.themes`,
  `homeRadio`, `socialMedia`, `blogPosts`, `homeNavigation`, `alerts`, `store`, plus a `route`
  push `{route:"/home", state:{isMainMenu:true, streaming:false, creative:false}}`. In-game
  `/home` drops the main-menu-only providers and adds `promotion`.
- `/profile_viewer` - no extra payload, no calls. Renders from baseline + `route` push; the
  profile payload it shows arrives through `profiles` (baseline set does not include it; the
  route bundle reads it through the window context instead). `[INFERRED]`
- `/hud` - `mods` payload only; each HUD element subscribes `mods.metadata(id)` and
  `mods.properties(id)`. `details: []` boots the screen.
- `/store_preview_escape_menu` - `cosmeticPreview` only; calls `exitPreview`, `openStore`,
  `openPreviewModal`, `checkout`.
- `/language` - `language` only; calls `selectLanguage`, `setForceUnicode`,
  `setJapaneseGlyphVariants`; expects a `pickedColor` push for the colour picker.
- `/marker_wheel` - `markers`; call `markers.mark(target, bool)`.
- `/multiplayer_wrapped` - `serverDiscovery`; call `serverDiscovery.openDiscovery()`.
- `/screenshot_upload` - `screenshotUpload`; call `screenshotUpload.upload(request)`. Java
  payload keys: `localId, path, privacy, title, toUpload, tweetMessage, worldDetails`.
- `/profile_import` - `profileImport`; calls `importProfiles(source, data)` and `close()`.
  Payload: `{feather, badlion, dawn, maxImports}` (each import source is a nested object from
  `ieamtykmnwvicd(name, available)`).
- `/spray_wheel` - `sprays`; calls `spray`, `selectSpray`, `showSprayLocker`.
- `/configure_waypoint` - `waypoints` + `player`; calls `addWaypoint`, `editWaypoint`,
  `waypointGroup.create/update`, `waypointUtility.requestColor`.
- `/spirit_leap` - `spiritLeap`; calls `setMap`, `sendButtonPress`, `sendMapPress`, `settings`,
  `close`, `showMap`, `setDefault`. The Java provider ships the current map payload from the
  skyblock location.
- `/profile_share` - `profileShare`; calls `share, list, stopSharing, copyCode, clipboardCode,
  preview, importShared, close`. Payload `{profiles:[{name,displayName,active}], maxProfiles}`.
- `/profit_tracker` - `profitTracker` + `skyblock`; calls `skyblock.setItemIcons`,
  `skyblock.releaseItemIcons` (item icons are handed over as textures).
- `/shader_cloak_editor` - `shaderEditor`; 13 calls (`toggleUniform`, `updateResolution`,
  `updateShaderType`, `requestCustomShader`, `requestHotReload`, sampler file/rename/delete...).
- `/emote_wheel` - `emotes` + `styngr`; calls `emote`, `selectEmote`, `showEmoteLocker`,
  `settings.update`.
- `/rewind_effects` - `rewind` + `rewind.effects`; calls `rewindEffects.updateBoundingBoxes`,
  `rewindProperties.start/update/endPropertyUpdate`, `rewindTimeline.selectLayer`.
- `/server_discovery` - `serverDiscovery` + `serverPing` (+ friends/hosted world joins and
  conversation creation); calls listed in the table. `serverPing.ping(address)` replies
  asynchronously through the `serverPing:result` data push with
  `{status,address,ping,playersOnline,playersMax,error}`.
- `/rewinds_list` - `rewind` + `rewind.createProject` + `rewind.list`; calls `list.open/delete/
  openLocation/getMissingMods/create/consumeLauncherRecording`, `createProject.init/validate/
  rename`, and the settings calls.
- `/navigator` - `waypoints` + `waypointGroupImportExport` + `waypointImportExport` +
  `waypointModImport` + `player`; 30 distinct calls (table). The map sub-provider
  (`waypointMap`) is subscribed lazily when the map tab opens.
- `/locker` - 9 payloads (`badges, cosmetics, emotes, homeButtons/socialMedia, lunarPlus, outfits,
  savedSkins, sprays, styngr`) plus `settings`; 40+ calls across cosmetics/emotes/sprays/outfits/
  saved skins/badges/lunarPlus.
- `/rewind` - the heaviest: 12 payloads (`rewind` plus 10 sub-providers and `settings`), ~60
  calls spanning editor, timeline, properties, media, export, packs, interaction, dev.

---

## 4. Ranking - easiest first

Ranked by route-specific payload extras beyond the 15-payload baseline, then by call count.
`[LOCAL]` counts from section 3.

| # | route | extra payloads | distinct calls | notes |
|---|---|---|---|---|
| 1 | `/profile_viewer` | 0 | 0 | renders from baseline + route push |
| 2 | `/hud` | 0 | 2 | mods.metadata/properties subscriptions |
| 3 | `/store_preview_escape_menu` | 0 | 4 | cosmeticPreview already baseline |
| 4 | `/language` | 0 | 3 | language already baseline |
| 5 | `/marker_wheel` | 1 (`markers`) | 1 | |
| 6 | `/multiplayer_wrapped` | 1 (`serverDiscovery`) | 1 | |
| 7 | `/screenshot_upload` | 1 (`screenshotUpload`) | 1 | |
| 8 | `/profile_import` | 1 (`profileImport`) | 2 | |
| 9 | `/spray_wheel` | 1 (`sprays`) | 3 | |
| 10 | `/configure_waypoint` | 1 (`player`) + waypoints baseline | 6 | map/group lazily |
| 11 | `/spirit_leap` | 1 (`spiritLeap`) | 7 | |
| 12 | `/profile_share` | 1 (`profileShare`) | 8 | |
| 13 | `/profit_tracker` | 1 (`profitTracker`) | 4 | skyblock baseline |
| 14 | `/shader_cloak_editor` | 1 (`shaderEditor`) | 13 | |
| 15 | `/emote_wheel` | 2 (`emotes`, `styngr`) | 4 | |
| 16 | `/home`, `/home_wrapped` | 2 in-game (`homeButtons`, `promotion`); 8 main menu | 21 | the window set drives the real cost |
| 17 | `/rewind_effects` | 2 (`rewind`, `rewindEffects`) | 5 | |
| 18 | `/server_discovery` | 2 (`serverDiscovery`, `serverPing`) | 14 | |
| 19 | `/rewinds_list` | 3 (`rewind`, `rewindCreateProject`, `rewindsList`) | 15 | |
| 20 | `/navigator` | 4 (`player`, `waypointGroupImportExport`, `waypointImportExport`, `waypointModImport`) | 30 | + waypoints baseline |
| 21 | `/locker` | 9 | 40+ | |
| 22 | `/rewind` | 12 | 60+ | |

Integration advice `[INFERRED]`: start with `/profile_viewer` and `/hud` to prove the pipeline,
then `/marker_wheel`, `/screenshot_upload`, `/profile_import`, `/profile_share` (each is one
provider with a small JSON payload), then `/language` and `/store_preview_escape_menu`, then
`/home` once `uiState.windows` and the home bundle are in place.

---

## 5. Registration sequence (from the spike)

This is the exact order that produced a mounted SPA in research/132, restated with the sources:

1. **Natives.** `-Djava.library.path=<natives>`; preload MSVC runtime then
   `WebOSR.loadLibraries()` (`lluzajnlnnijfj.loadWebOSR`). `[LOCAL]`
2. **Config.** `UltralightConfig`: `resourcePath="resources/"` (must contain `icudt67l.dat`),
   `renderer=CUSTOM` + a `GraphicsDriver` (or `OPENGL_DEDICATED`), a `FileSystem` rooted at both
   the UI bundle and the natives dir, a `Clipboard`, a `Logger`, `SystemConfig.window = <HWND>`
   (a hidden 16x16 `STATIC` window is enough; `display=0` on Windows), `ThreadConfig` at 1/120 s.
   `[LOCAL]` (spike 2.1, 3.1, 3.2).
3. **Engine.** `WebOSR.createEngine(logger, cfg, threads)` then `engine.setTimers(threads)`.
   `[LOCAL]`
4. **Session + browser.** `engine.createSession("<name>", false)`;
   `engine.createBrowser(BrowserConfig{width,height,initialScale:1,transparent:false,
   accelerated:false,javascript:true,images:true,initialFocus:true,session,eventHandler})`.
   `[LOCAL]`
5. **Bind.** `browser.bindFunction("lunarInternalInvoke", functionBus)` where the bus already has
   every provider child registered (section 6). `[LOCAL]`
6. **Load.** `browser.load("file:///index.html")`, then `browser.triggerFocus(true)`. Pump
   `engine.invokeIteration()` and `browser.texture()`/`browser.consume()` every frame.
   `[LOCAL]`
7. **Shim.** In `Listener.onDocumentReady` for the index URL, `evalNoResult` the
   `window.lunar` / `window.lunarInternalAccept` shim (section 1.2 or 1.3) and set
   `lunarReady` per host.
8. **Serve.** JS calls `lunarInternalInvoke("requestPayload", name, arg)`; the bus dispatches to
   the provider child; the `@CallbackJS("requestPayload")` handler returns the JSON string;
   `PromiseJS.resolve` delivers it. Reply **unwrapped**.

Minimal Java bus sketch `[INFERRED]` from `FunctionBus.java` + `pzyfxozssldvxr`:

```java
FunctionBus bus = new FunctionBus();
bus.subscribe(new TopLevelBridge());            // setActiveRoute, setActiveOverlay, hideOverlay,
                                                // onClick, openUri, copyToClipboard, getClipboardString,
                                                // playClickSound, setAllowKeybinds, setPickingColor,
                                                // setScreen, invoke, escape, setToastsVisible
bus.registerChild("requestPayload", bus);       // or a dedicated child with @CallbackJS("requestPayload")
for (var e : PROVIDERS.entrySet()) {             // section 6
    FunctionBus child = new FunctionBus();
    child.subscribe(e.getValue());              // scans @CallbackJS methods
    bus.registerChild(e.getKey(), child);
}
browser.bindFunction("lunarInternalInvoke", bus);
```

## 6. Provider registry map

A host registry keyed by wire name. Each entry needs a payload producer (`provide` /
`lhzfvzitffngox` equivalent) and, where listed, callback methods. `[LOCAL]` names from the
catalog; the payload producer is the host's job.

| wire name | JS field | Java class (corpus) | callbacks |
|---|---|---|---|
| `metadata` | `metadata` | `feaxlfwspexwio` | - |
| `language` | `language` | `adgzzuftwmqedr` | selectLanguage, setForceUnicode, setJapaneseGlyphVariants |
| `accounts` | `accounts` | `ztehswvcwjomcb` | addAccount, removeAccount, selectAccount |
| `mods` | `mods` | `fvtevusoeetjfj` (+ `hudModMetadata`, `hudModProperty`) | metadata, properties |
| `settings` | `setting` | `qdwfsmnaudxgys` | setAdvancedMode, update, reset, invokeAction, setEditingKeybind, stopEditingKeybind |
| `skyblock` | `skyblock` | `abwjokbcmmxjkk` | setItemIcons, releaseItemIcons |
| `waypoints` | `waypoint` | registry + `GuiExtension2/4`, `Rewindhandlers` | add/edit/delete/toggle/teleport, enabled |
| `waypointMap` | `waypoint.map` | `remhjjghjshrfu` | setMapDimensions, mapDrag, mapZoomBy, resetMapInteraction(+Zoom), showMap |
| `waypointGroup` | `waypoint.group` | `lbuhbrewgfdvql` | create/delete/update/set |
| `waypointImportExport` | `waypoint.importExport` | `GuiExtension2` | copy/export/import/paste/save |
| `waypointGroupImportExport` | `waypoint.groupImportExport` | `wvlmeslvlmkfpm` | copy/save/paste/import x2/saveImported |
| `waypointModImport` | `waypoint.modImport` | `fwlpqijgyyuucg` | searchForWaypoints |
| `waypointSort` | `waypoint.sort` | `GuiExtension4` | updateWaypointSortIndexes, setActiveSortIndex |
| `waypointUtility` | `waypoint.utility` | `iuxmcafdlhtseg` | requestColor, showAddWaypoint |
| `assetsClient` | `assets` | `vzirppwltzvujz` | - |
| `friends` | `assets.friends` | `FriendRequestManager`, `FriendsGuiExtension` | addFriend, removeFriend, join, ... |
| `hostedWorlds` | `assets.hostedWorld` | hosted-world bridge | inviteFriend, ... |
| `conversations` | `conversation` | `ecywvtrfblplkz` | 31 conversation callbacks |
| `cosmetics` | `cosmetic` | `CosmeticsBridge` | requestData, sync, toggleCosmetic, ... |
| `cosmeticPreview` | `cosmeticPreview` | `indlklfpfmvnro` | exitPreview, openStore, openPreviewModal, checkout, joinWorld |
| `emotes` | `emote` | `EmotesBridge` | emote, selectEmote, showEmoteLocker, unequipAll, remove, add |
| `sprays` | `spray` | `SpraysBridge` | spray, selectSpray, unequipAll, remove, showSprayLocker, add |
| `outfits` | `outfit` | `hvrejofnrtsnoa` | add, delete, setDefault, setFavorite, rename |
| `savedSkins` | `savedSkin` | `gqltuanwwlhfez` | updateSkinType, setFavorite, apply, delete, add, rename, save |
| `badges` | `badges` | `elqjugcomphhae` | equip |
| `styngr` | `styngr` | `nvdckyihxixyzi` | addJam, removeJam, previewJam, stopPreview |
| `lunarPlus` | `lunarPlus` | `lunarPlus` bridge | setColor, hidePlus, setLogoColor |
| `markers` | `markers` | `alqudrqzoboiyi` | mark |
| `chatEmoji` | `chatEmoji` | `juonnqpzkyvcdj` | insert, toggleFavorite, setSearchFocused |
| `screenshotUpload` | `screenshotUpload` | `nqkhpgvegjnpio` | upload |
| `player` | `player` | `pjxnftrvvbbhby` | - |
| `colors` | `color` | `oawxjegerczcdw` | add, remove |
| `promotion` | `promotion` | `adgnzhtnevthad` | playPromotion, refresh, openMedalPromotion, dismissMedalPromotion, claimReward |
| `store` | `store` | `FriendApiLegacy` | setIncomingGiftPrivacy, openGiftGauntlet, listFriendGiftRequests, ... |
| `shaderEditor` | `shaderEditor` | `sqejpymkthcesb` | 13 callbacks |
| `uiState` | `uiState` | `tukrorcfzhcqji` | setWindowState, setScrollbarHovered, setScrollPageSize, setSortState, setQuickNavigationState |
| `serverDiscovery` | `serverDiscovery` | `tbjtlfqqszygrh` | discover/search/load/join/save/open/track |
| `serverPing` | `serverPing` | `wgkqfkbiazldln` | ping |
| `notification` | `notification` | `qvztktrzawnxly` | invokeAction, dismiss, show |
| `homeButtons` | `home` | `eretmucbnjhswd` | - |
| `homeNavigation` | `home.navigation` | `ctcvzqkequydww` | - |
| `homeTheme` | `home.theme` | `libxytmnxtgroc` | selectTheme, selectDefaultTheme, playSound, playSuccessSound, playFailSound, openWrapped, openAdvent, setBalloonHighscore, openStoreCoins |
| `homeRadio` | `home.radio` | `rndfrzbzkbwofh` | mute, setVolume, skip, close |
| `socialMedia` | `home.social` | `qnzigcdbyruthc` | openSocialMedia, unlinkSocial |
| `alerts` | `home.alerts` | `eegtbjgqxtizqb` | dismiss |
| `blogPosts` | `home.blogPosts` | `BlogPostsBridge` | open |
| `route` | (push only) | `rwgqruwaqnxhho` | - |
| `rewind` | `rewind` | `sqyrmjsobwuvaq` | 22 callbacks |
| `rewindTimeline` | `rewind.timeline` | `ifuntfscdkmdro` | 20 |
| `rewindProperties` | `rewind.properties` | `idajnhjrxodeot` | 14 |
| `rewindMedia` | `rewind.media` | `fbjnkbycirinlq` | 7 |
| `rewindTimelinesList` | `rewind.timelinesList` | `wncglpqxrpwxic` | 5 |
| `rewindExport` | `rewind.export` | `pzwrhdvdpynobw` | 12 |
| `rewindEffects` | `rewind.effects` | `fsahqsayhgsjgx` | 1 |
| `rewindsList` | `rewind.list` | `thrtgvvsnsngwm` | 6 |
| `rewindCreateProject` | `rewind.createProject` | `zcsulxxpkplmgq` | 4 |
| `rewindPacks` | `rewind.packs` | `zyvixiydqnxqsw` | 0 |
| `rewindInteraction` | `rewind.interaction` | `fgcgngsmszelps` | 4 |
| `rewindDev` | `rewind.dev` | `sdkeosqgagpynj` | 1 |
| `profiles` | `profile` | `lrnltcxhfvylvz` | - |
| `profileImport` | `profileImport` | `abuzhjdbnjcpcd` | importProfiles, close |
| `profileShare` | `profileShare` | `jkyluhzjuxblpx` | share, list, stopSharing, copyCode, clipboardCode, preview, importShared, close |
| `spiritLeap` | `spiritLeap` | `savumpiqdsgldl` | setMap, sendButtonPress, sendMapPress, settings, close, showMap, setDefault |
| `profitTracker` | `profitTracker` | profit-tracker bridge | - |

Rust host dispatch shape `[INFERRED]`:

```rust
pub fn lunar_internal_invoke(&mut self, provider: &str, method: &str, args: &[String]) -> Option<String> {
    match (provider, method) {
        ("requestPayload", _) => {
            let name = args.first()?;
            let arg = args.get(1).map(String::as_str).unwrap_or("");
            self.providers.get(name).and_then(|p| p.payload(arg)).map(|j| j.to_string())
        }
        ("unregisterPayload", _) => { self.providers.unregister(args.first()?); None }
        (p, m) => self.providers.get_mut(p).and_then(|p| p.call(m, args)),
    }
}
```

`FunctionJS` equivalent: `fn invoke(&mut self, promise: Promise, browser: &Browser, name: &str, args: &[String])`.

---

## 7. Claims ledger

| # | claim | tag | evidence |
|---|---|---|---|
| 1 | The bridge entry is `lunarInternalInvoke`, pushes are `lunarInternalAccept` | LOCAL | `paxshppymnkzlg:112`, `rgzwjsopxlbbvu:834` |
| 2 | In-game shim maps `window.lunar.requestPayload` to `lunarInternalInvoke("requestPayload", ...)` | LOCAL | `fiqkzbejvrojso.oddxiiulnqffam` :59-66 |
| 3 | Main-menu shim maps it to `lunarInternalInvoke(name, "provide", arg)` | LOCAL | `qfzdsprmulbzlx.nicfhoqxtpllwv` |
| 4 | Payload replies are dispatched unwrapped into redux | LOCAL | spike 3.7, `initMetadata` reads `t.payload.lunarInfo` |
| 5 | `mods` payload needs `details` | LOCAL | spike 3.8; `initMods` |
| 6 | 15 payloads are requested at mount | LOCAL | index.js `fB1([...])` at 4,526,760; research/132 4.1 |
| 7 | 39 top-level providers exist on the JS singleton | LOCAL | `class nB1 extends nD1` constructor |
| 8 | The in-game registry is a service-loaded `jffkdndbsimhup` map | LOCAL | `pzyfxozssldvxr.qpoxlovygqcxso` :45-53 |
| 9 | Main-menu providers are the 12 registered in `fnlssyvcnmjeyh.ywmddizibhalam` | LOCAL | `fnlssyvcnmjeyh:62-105` |
| 10 | `route` push is `{route, state}` | LOCAL | `rgzwjsopxlbbvu:536-540`; `rwgqruwaqnxhho` |
| 11 | `uiState.windows` is `{[id]:{x,y,width,height,fullscreen,shown}}` | LOCAL | `bK1` + `initUiState` in index.js |
| 12 | pickedColor is `{hue,saturation,brightness,alpha}` | LOCAL | `zdthopanofqskc:280-284` |
| 13 | The rewind routes need 12 payloads | LOCAL | route deps + subscriptions in index7.js |
| 14 | Exact per-route provider lists are bundle-derived, not runtime-verified | INFERRED | deps resolved via `__vite__mapDeps` |

## 8. Open threads

- Runtime verification: run the spike with a real `requestPayload` registry for one route
  (`/profile_viewer` then `/marker_wheel`) and screenshot the result. The lists here are static
  analysis; no route was rendered with real payloads yet.
- `cosmetics`, `emotes`, `sprays`, `friends`, `hostedWorlds`, `lunarPlus`, `profitTracker` are
  registered by classes the current corpus naming did not link to their registry key. Link them
  by scanning `@AutoService` registrations in a fresh decompile.
- The `assetsClient`/`friends`/`hostedWorlds` payloads are streams (`data:` pushes update them);
  their full nested shapes are in the reducers (`updateAssetsClient`, `updateFriendsList`,
  `updateHostedWorld`) and were not flattened here.
- `uiState.windows` window ids and their component registry are host-chosen; enumerating the
  Lunar window set (`settings`, `friends`, ...) needs a runtime dump of `uiState.windows`.
- The `rewind` family is a full editor (12 providers, 60+ calls); a host integrating it should
  reuse Lunar's own `cvwkenryoxxgqq` package rather than reimplement.

---

## 9. Appendix - callback signatures read directly

Signatures captured while reading the provider classes in this session `[LOCAL]`, for the
smallest routes. Full signatures for every provider are in the Java files named in the catalog.

| provider | callback | signature |
|---|---|---|
| `markers` | `mark` | `static void mark(gpuxhzedmxeuip target, Boolean marked)` |
| `screenshotUpload` | `upload` | `static void upload(nqkhpgvegjnpio.vnouyaeumlsrbu request)` |
| `profileImport` | `importProfiles` | `static String importProfiles(String source, String data)` |
| `profileImport` | `close` | `static void close()` |
| `profileShare` | `share` | `static void share(PromiseJS<String> promise, String profile)` |
| `profileShare` | `list` | `static void list(PromiseJS<JsonObject> promise)` |
| `profileShare` | `stopSharing` | `static void stopSharing(PromiseJS<Void> promise, String code)` |
| `profileShare` | `copyCode` | `static void copyCode(String code)` |
| `profileShare` | `clipboardCode` | `static String clipboardCode()` |
| `profileShare` | `preview` | `static void preview(PromiseJS<JsonObject> promise, String code)` |
| `profileShare` | `importShared` | `static void importShared(PromiseJS<JsonObject> promise, String code, String name, @Nullable String icon)` |
| `profileShare` | `close` | `static void close()` |
| `notification` | `show` | `show(String type, String title, String message)` (JS caller) |
| `notification` | `dismiss` | `dismiss(String id)` (JS caller) |
| `notification` | `invokeAction` | `invokeAction(String id, String action)` (JS caller) |

Argument marshalling: all JS arguments arrive as strings; `FunctionBus` converts them to the
declared Java parameter types by name (`String`, `Boolean`, `int`, ...), and injects
`PromiseJS`/`Browser`/`String[]` where declared. Enum parameters (e.g. `Initiator` in
`openUri`) are converted by enum name. `[LOCAL]` `FunctionBus.buildInvocationParameters`.

