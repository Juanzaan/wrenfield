# 35 - Lunar Settings UI reverse engineering (1.8.9)

Read-only research. Sources, all on this machine: the decompiled client tree
`%TEMP%\lunar-re` (19,499 classes, decompiled with Vineflower 1.11 under the JRE bundled at
`%USERPROFILE%\.lunarclient\jre\...\zulu17`), the live settings tree
`%USERPROFILE%\.lunarclient\settings\game\`, `lunar-lang.jar` (`lang/lunar/en_US.json`), and the
WebOSR bundle `%USERPROFILE%\.lunarclient\ui\3e187ab146bd641ff6863b1e70fb36ec329ae0d1\`.
`[LOCAL]` = read directly from those artifacts. `[INFERRED]` = deduced from bytecode shape, call
sites or JSON, not directly observed. Obfuscated names are given as-is with a role label.
No file in this repo was modified.

Key structural finding: the settings screen is **not** drawn by Java widgets. Java builds a JSON
option tree; the WebOSR browser renders it with a generic React option container. [LOCAL]
(`jsnjklhfpxdhbs#init` -> `pquyvgkvvqpasx.nsvvldrkjcgnpy`, `rgzwjsopxlbbvu` loads
`file:///index.html`, `option-container.js` renders the tree).

---

## 1. Class map

| Obf name | Role | Evidence |
|---|---|---|
| `fezrnkshcocqyz.ptqluowbnpxkso.jsnjklhfpxdhbs` | Settings screen root. Registers the three tabs, forwards option changes to the JSON model and to the mod-file listener. | [LOCAL] decompiled; `jfrmjhzmxeoqhc` builds `ImmutableMap.of(GENERAL, sgoqurayaastem, PERFORMANCE, kxfmgdpjgwwpnv, CONTROLS, rkvvkvpgbhixig)` |
| `...ptqluowbnpxkso.witpntmnmvjldu.sgoqurayaastem` | General tab page (`general.json`), 67 option fields. | [LOCAL] |
| `...witpntmnmvjldu.kxfmgdpjgwwpnv` | Performance tab page (`performance.json`), 26 fields. | [LOCAL] |
| `...witpntmnmvjldu.rkvvkvpgbhixig` | Controls tab page (`controls.json`): 3 global binds + emote/spray page + module keybind categories. | [LOCAL] |
| `...witpntmnmvjldu.prabrtxcglnrif` | Emote/spray keybind page (`cosmetic-controls.json`), 22 fields. | [LOCAL] |
| `...witpntmnmvjldu.isabrxzubkzdsf` | Cosmetics page (`cosmetics.json`), implements `noskzayixfchmi`; owns emote/spray render options. | [LOCAL] |
| `...witpntmnmvjldu.qkooxqgixkfyvd` | Global `internal.json` store (known cosmetics, plus colours); `cttqhzqzfmpsgh() == true` so its file is at the settings root, not per profile. | [LOCAL] |
| `...fezrnkshcocqyz.wvijravwwsuivj` | Option-page base: holds `Set<gzexorphvgcbmi<?>>`, loads/saves defaults, picks per-profile vs global file. | [LOCAL] |
| `...fezrnkshcocqyz.zzwxaftwjuscdq` | File-backed page with a mirror file (`mods/<ID>.json`) and corruption recovery. | [LOCAL] |
| `...fezrnkshcocqyz.lswegndsayogmp<T,V>` | Tab registry base (`Map<T,V>` from `jfrmjhzmxeoqhc`). | [LOCAL] |
| `...fezrnkshcocqyz.fjjhechvxqsicp` | Contract every tab page/section implements (`veizanziiohddw`, `cttqhzqzfmpsgh`). | [LOCAL] |
| `...fezrnkshcocqyz.rlgophwzdyzdhy` | Feature-manager base, owns `lunar.settings.perFeatureEnabled` (default true). | [LOCAL] |
| `muykmylajrcgzz.emvevqbbdjxfxr.uczitbxybbdvxw.jmmpzniulkuvcy` | Section-tree builder used by every page (`jmmpzniulkuvcy(bwwlncgmvpyilf)`). | [LOCAL] |
| `muykmylajrcgzz.qvtcgaqnqmlldz.pgpbjpscknnthw` | Built-in section enum: `GENERAL, COLOR, SETTINGS, CONTROLS, OTHER, HUD, RENDER, AUDIO, BEHAVIORS, TOGGLES, STOPWATCHES, TIMERS, INVENTORY, CHAT, DUNGEONS, FARMING, MINING, FISHING, SLAYER, CRIMSON_ISLE, END, FORAGING, TAB_WIDGETS, EVENT, LOTUS_ATOLL, SPIDERS_DEN, SKILLS, ITEMS, NOTES`; each has a lang key and a stroke icon. | [LOCAL] |
| `muykmylajrcgzz.gfpdbkoyqoabkd` | Scope enum: `GENERAL, PERFORMANCE, CONTROLS, FEATURE, REWIND` (mirrored in JS as `b7`). | [LOCAL] |
| `...ofrhfjxikaotcn.xjjsgzogutwdlq` | JSON data-provider tree; serialises nested option/section objects. | [LOCAL] |
| `...muykmylajrcgzz.sbhndbamtnwekk.gooqiacbyqpsrm` | Per-option JSON provider: `{id, value, default, isDefault, description?, children, badges?, name, type, isHidden, icon, actionButton}`. | [LOCAL] `provide()` |
| `...sbhndbamtnwekk.qndettmqccxsxu` | Option presentation metadata: widget type, label supplier, icon, visibility predicate, action button. | [LOCAL] |
| `ui.osr.kmhsznsyrakkbi` | Widget type enum: `BUTTON, RANGE, SLIDER, CHECKBOX, TOGGLE, DATE, PASSWORD, RADIO, TEXT, TEXT_AREA, PLAYERS, COLOR_PICKER, DROPDOWN, KEYBIND, MULTI_NUMBER, MODIFIABLE_LIST, PACKS, INVENTORY_SLOTS, CATEGORY, CROSSHAIR_PREVIEW, CROSSHAIR_PRESET_LIST, CROSSHAIR_DRAW, SKY_PREVIEW, UNKNOWN`. | [LOCAL] |
| `...ptqluowbnpxkso.qdwfsmnaudxgys` | Keybind capture bridge (`@CallbackJS setEditingKeybind/stopEditingKeybind`), owns the capture state machine. | [LOCAL] |
| `muykmylajrcgzz.wdsjuweixzradp` | Keybind option backed by a Minecraft `KeyBinding` (`oocxjjxnmtmxjq`); registers a `HashBiMap` of option -> MC key. | [LOCAL] |
| `muykmylajrcgzz.rghasejmfutemn` | Multi-modifier keybind option (`fajrokncsieayj` value); static `Set` of all instances. | [LOCAL] |
| `muykmylajrcgzz.fajrokncsieayj` | Key value: `alt, shift, control, modifier key, value key` + JSON codec. | [LOCAL] |
| `muykmylajrcgzz.cvxzwmhgrlnypq<T>` | Keybind option base: clash set, `isUnique()`, `DUPLICATE_KEY` badge refresh. | [LOCAL] |
| `bhpewoijxhvutg.jerkmdnjhrjkte.dsplnkhucshlpu` | Conflict detector across Lunar + vanilla keybinds. | [LOCAL] |
| `...dsplnkhucshlpu$qisjocjgkvcyvb` | Clash key record `(key, shift, control, alt, modifier)`. | [LOCAL] |
| `...kqsgbmqrcnszsl.rrvzcuthhyqrov.oocxjjxnmtmxjq` | Minecraft `KeyBinding` bridge (`bridge$getKey/setKey/getClashesWith/setClashesWith`...). | [LOCAL] |
| `...ptqluowbnpxkso.witpntmnmvjldu.drmbgffdrptjle` | Keybind-category provider interface (`order()`, `greawpfkshqvjy()`), loaded via `@AutoService`. | [LOCAL] |
| `...bihkrxaujndxqc.taximpmumgoksq` | Category `mod-waypoint`, order 1: waypoint binds. | [LOCAL] |
| `...rlhjpficylpvew.qummfcngvidcdc` | Category `mod-name-tag`, order 0: nametag bind. | [LOCAL] |
| `...kflpdlsnedgziu.wqplyigusdcloy` | Profile manager: load/save `profile_manager.json`, create/delete/switch/reset, max 8. | [LOCAL] |
| `...kflpdlsnedgziu.wfogtbicsdcfjj` | Profile record: `name, displayName, default, active, iconName, server, file, shareCode, shareHash`. | [LOCAL] |
| `...kflpdlsnedgziu.vcgpckbrrqrisb` | Profile API/service interface; constant `cpoayrsjlkyzjl = 8`. | [LOCAL] |
| `...ui.osr.ofrhfjxikaotcn.rcdsqcxfgdihkj.fexhfnhqvgltkl` | Cosmetics Web UI bridge (same pattern as the settings bridge). | [LOCAL] |
| Web assets `option-container.js`, `bridge-option-renderer.js`, `window.js`, `assets/index.css` | The actual settings renderer: window shell, widget components, CSS tokens. | [LOCAL] |

---

## 2. Layout and visual constants

All web values are from `option-container.js`, `bridge-option-renderer.js`, `window.js` and
`assets/index.css` in the WebOSR bundle above. [LOCAL]

### Window shell

| Thing | Value |
|---|---|
| Settings window default | `900 x 700`, centred, draggable, resizable |
| Small variant (`modal-sm`) | initial `475 x 700`, min `375 x 300`, docks `left-start` |
| Sidebar | `width: 300px`, `min 300`, `max 350`, full height, column, gap 16 |
| Content column | flex column, gap 24 (`lg`), 16 (`md`), 12 (`sm`); padding 24 |
| Row wrap | `display:flex; flex-wrap:wrap; gap:24px` |
| Half row | `width: calc(50% - 24px / 2)` = `calc(50% - 12px)`; only a toggle with no description goes half, everything else full width |
| Row internals | column, gap 8; header row gap 8; title/description `14px`, weight 450 |
| Page/category title | `24px`, weight 700, colour `space-12` |
| Section header | `18px`, weight 500, chevron `21x20`, collapsible with 200 ms height animation |
| Sidebar entry icon | `16x16` |
| Search | `Search N settings...`, icon `14x14`, stretches in modal; `100x14` per `research/13` (from doc 08) |
| Advanced-mode shield | `18x18`, toggles `PI_SHIELD_SOLID` / `PI_SHIELD_CHECK_SOLID` |

### Widgets

| Type | Metric |
|---|---|
| Toggle track | `sm 32x16`, `md 40x20`, `lg 48x24`; padding 4; knob `10/12/14` circle; on = `emerald-green-11` text on `emerald-green-alpha-4`, off = `space-11` |
| Checkbox | rebrand checkbox, row click toggles |
| Slider | track component with `min/max/step`, `forceMin/forceMax` default true, value debounce 30 ms, title + labels shown |
| Dropdown | `sm` unless the option has a description, then `md`; options `{label, value, description?}`; selected item = 20x20 ring with 10x10 dot |
| Radio group | vertical, 20x20 ring, "Recommended" badge on the default choice |
| Text field | `md`, `lg` when described; inline error state |
| Keybind chip | `min-width:200px`, padding `8px 12px`, gap 4, radius 8; icon `18x18`; shows `?` while capturing; modifier chips and a `+` divider |
| Colour picker | `color-picker-option.js` (37 KB): swatch grid + full picker panel; `FULL` style |
| Badges | `13x13` icon inside a small pill; `ADVANCED` (shield) and `DUPLICATE_KEY` (alert triangle, tooltip "This key is assigned to another setting...") |
| Scrollbar | track 16 px wide; thumb `space-alpha-3`, 5 px transparent border with `background-clip:content-box` (6 px visible), radius 16, min 36 px |

### Colour tokens (`assets/index.css`) [LOCAL]

- Neutrals: `space-1 #13141A`, `space-2 #1A1B21`, `space-3 #22232C`, `space-5 #2F313B`,
  `space-7 #464752`, `space-11 #B1B3C0`, `space-12 #EDEEF3`.
- Accent green (`emerald`): `9/10/11` ≈ `#00FF65`/`#08F361`/`#07F361`, `alpha-4 = rgba(3 253 21 / .18)`.
- Accent red (`redstone`): `9 #FF4D4F`, `11 #FF8F88`, `alpha-3 = rgba(253 0 0 / .19)`.
- Keybind chip: normal `background: space-alpha-3`, text `space-11`; hover `space-5` / `space-12`;
  editing `space-5` / `space-12`; conflict `redstone-alpha-3` / `redstone-11`.
- Toggle on-state text `emerald-11`; badge warning uses `shinny-gold`, error `redstone`.

---

## 3. Option inventory

Each page builds its tree in `dpebzdzpjxjraz(jmmpzniulkuvcy)`. A section is created with
`kwrhtbniqnwxla("<id>", ...)` (named header) or `fyneerotcsixph(pgpbjpscknnthw.X, ...)`
(built-in header + icon). Defaults below are the literal defaults in the decompiled page when
non-obvious; a plain boolean with no note defaults to **false**, a toggle created with
`vehsviagshylel(true)` defaults to **true**. [LOCAL]

### General tab (`sgoqurayaastem`, `general.json`) - 67 fields + 12 inline global-style options

| Section | Options (default when true/non-zero) |
|---|---|
| General (main) | `advancedMode`; `enableAnniversary` (true); `enableAprilFools` (true); `borderlessFullscreen` -> `borderlessCompatibilityMode` (non-Windows); `rawMouseInput` (platform-dependent); `smartDisconnect` -> `autoReconnect` -> `autoReconnectDelay` (5, 5..60), `autoReconnectMaxAttempts` (3, 1..10); `dragToReorderServers`; `modernKeybindHandling`; `keepInventoryCentered` (true); `inventoryKeyboardNavigation` (true); `fastReloadScreen` (true); `disableHotbarScrolling`; `vanillaLanguageMenu`; `mainMenuStyle` (LUNAR); `lunarSoundsVolume` (100, 0..100) |
| HUD Display Options (`hudOptions`) | `showHudInDebug`; `showHudInShiftTab`; `squareConnectedHudCorners` (true) -> `connectedHudSeparators` -> `[connectedHudSeparatorCustomColor, connectedHudSeparatorColor (-1)]` (colour hidden while custom colour is off); `friendsMenu` (true); `showInF5` (true); `useMinecraftScale` (AUTO); `highDPIScale` (true) |
| Notification Options (`notificationOptions`) | `achievements` (true); `tutorialHints` (true); `unsecureServer` (true); `popupLocation` (TOP_RIGHT); `friendOnlineStatus` (true); `apolloNotifications` (true) |
| Reminders (`reminders`) | `modToggleNotification` (true); `streamerModeNotification` (true); `apolloNotifications` (true); `pollingRateWarning` (true); `reducedDebugInfoWarning` (true); `legacyLightingWarning` (true); `fullbrightDisabledNotice` (true) |
| Resource Pack Options (`resourcePackOptions`) | `transparentBackground`; `packPreviews` (true); `sneakAnimationSpeed` (1.0, 0..2) |
| Mod Options (`modOptions`) | `sortingOptions` (CUSTOM); `searchOptions` (true); `lockMods`; `modMenuKeybind` (KEY_RSHIFT) |
| Cosmetic Options (`cosmeticOptions`, icon T-SHIRT) | 25 fields: `renderCosmeticParticles` (true), `renderSprays` (true), `renderClothCloaks` (true), `renderEmotes` (true), `renderEmoteParticles` (true), `pairedEmoteJoinRadius` (true), `pairedEmoteJoinRadiusColor` (-1144290), `groupEmoteJoinRadius` (true), `groupEmoteJoinRadiusColor` (-23248), `useSimpleEmoteModels` (true), `tabLogo`/`tabBadge`/`nametagLogo`/`nametagBadge` (true), `showNewBubbles` (true), `playJams` (true), `ownJamsVolume` (0.5), `jamsOthersVolume` (0.3), `showCloakOnElytra` (true), `scaleHatWithSkinLayer` (true), `scaleHatOverSkinLayer`, `cosmeticRenderMode` (EVERYONE), `hideLockedCosmetics`, `emoteRenderMode` (EVERYONE), `sprayRenderMode` (EVERYONE) |
| Emote Options (`emoteOptions`, icon USER) | 6 fields from `noskzayixfchmi`: show/play/jams toggles + two volumes + join-radius colour |
| Spray Options (`sprayOptions`, icon PAINT BRUSH) | `renderSprays`, `sprayRenderMode` |
| Interface Options (`interfaceOptions`, icon MONITOR) | `ingameUiTransparency` (true); `uiScrollSpeed` (100, 1..300); `uiScrollMomentum`; `showUICursors` (true); `streamerMode` (true) -> `streamerModeBehaviour` (AUTOMATIC) |
| Privacy Options (`privacyOptions`, icon SHIELD) | account-privacy toggle from `qlmthogrrxjnyu` |
| Global Color Options | `hudLayoutColor` (-1); `textColor` (-1); `borderColor` (-1); `bracketColor` (-1); `backgroundColor` (1862270976 = `0x6F000000`) |
| Global Background Options | `backgroundHeight` (18, 10..24); `backgroundWidth` (56, 40..72); `borderThickness` (0.5, 0.5..3) |
| Global Boolean Options | `background` (true); `brackets` (true); `border`; `roundedCorners`; `textShadow` (true) |
| Server Safety Settings (`serverSafetySettings`) | `verifyTransfers` (true); `promptOnApolloLinkOpens` (true); `showServerInventoryButtons` (true); `showServerChatButtons` (true); `maliciousServerIpWhitelist`; `maliciousUrlWhitelist`; `apolloButtonCommandWhitelist`; `apolloButtonUrlWhitelist`; `serverCommandPermissionWhitelist`; `serverCommandPermissionBlacklist` |

Also persisted but **not surfaced** in the General tree: `compactMenu`, `noxesiumCustomRenderType`
(added with `xvroqulxgxkdfd(() -> true)`), and gated items hidden by version/platform predicates.
[LOCAL] `sgoqurayaastem` fields vs `dpebzdzpjxjraz`; [INFERRED] for the "hidden" reading.

### Performance tab (`kxfmgdpjgwwpnv`, `performance.json`) - 26 fields

| Section | Options |
|---|---|
| Turbo Options (`turboOptions`) | `turboBoost` (true); `turboEntityMode` (true) -> `turboEntityRate` (2, 2..20); `turboBlockEntityMode` (true) -> `turboBlockEntityRate` (2, 2..20), `turboBlockEntityFar` |
| General (main) | `fasterPackLoading` (true); `terrainAtlasMinLod` (0.0, 0..4); `renderRegions` (true); `lazyChunkLoading` (MEDIUM); `hudCaching` (true); `shouldLimitUnfocusedFps` (true); `limitFps` (30, 15..300); `limitMenuFps`; `menuFpsLimit` (120, 30..500); `webUiSamples` (OFF); `previewAntiAliasing` (true); `particlePhysics`; `fixF3AllocationTracker` (true); `noErrorContext` (true); `disableRetinaResolution` (macOS only) |
| Entity Options (`entityOptions`) | `fastEntityState` (true); `entities` (48, 16..256); `tileEntities` (48, 16..256) |

### Controls tab (`rkvvkvpgbhixig`, `controls.json`)

| Section | Options |
|---|---|
| Top-level (unnamed) | `modMenu` (KEY_RSHIFT, registered as a real MC keybind); `dropStack` (CTRL modifier, no value); `friendMenuKey` (SHIFT + TAB) |
| Emote Keys (`emoteKeys`) | `emoteWheelKeybind` (KEY_B); `joinEmoteKeybind` (KEY_H); `emote1Keybind` .. `emote8Keybind` (all KEY_NONE by default) |
| Spray Keys (`sprayKeys`) | `sprayWheelKeybind` (KEY_Y); `spray1Keybind` .. `spray8Keybind` (KEY_NONE); `removeSprayKeybind` (KEY_NONE); `spraySnapKeybind` (only when `sprayAlwaysSnap`); `sprayAlwaysSnap` (true) |
| Module categories | One section per `drmbgffdrptjle` provider, sorted by `order()`: `mod-name-tag` (0), `mod-waypoint` (1). Waypoint contributes 3 binds, nametag 1. [LOCAL] |

The same emote/spray list is also rendered inside the cosmetics settings and persisted to
`cosmetic-controls.json`; the Controls tab reads it through `noskzayixfchmi.qqdlikphkgetyc()`.
[LOCAL]

### In-game vs launcher-only

- In-game pages cover exactly the three tabs above plus feature/mod settings (`FEATURE`) and
  Rewind (`REWIND`) scopes. [LOCAL] `gfpdbkoyqoabkd`, `b7`.
- The launcher speaks a separate settings service: `com.lunarclient.websocket.setting.v1`
  has parallel `LauncherSetting` and `ClientSetting` messages, both `{id, value, defaultValue,
  changedValue}` with string ids resolved at runtime. So launcher-only settings are the ids
  served through `LauncherSetting`, not any of the option ids in this document. [LOCAL] proto
  classes; [INFERRED] split.

---

## 4. Keybind system

- **Two option shapes.** Single-key binds are `wdsjuweixzradp` (value is a `qpfgpgrqdtskzu`
  enum, e.g. `KEY_B`) and are mirrored into a real Minecraft `KeyBinding` through a
  `HashBiMap<option, oocxjjxnmtmxjq>`. Multi-modifier binds are `rghasejmfutemn` (value is
  `fajrokncsieayj`). Both extend `cvxzwmhgrlnypq`. [LOCAL]
- **Value model (`fajrokncsieayj`).** `{alt:bool, shift:bool, control:bool, modifier:KEY_NONE,
  value:KEY}`; JSON codec fields are exactly `alt`, `shift`, `control`, `modifier`, `value`.
  Display string is `CTRL + ALT + SHIFT + <modifier> + <value>` (control, alt, shift order).
  Equality and hashCode use all five components. [LOCAL]
- **Capture state machine (`qdwfsmnaudxgys#fcscwdpuucnqtj`).**
  - `setEditingKeybind` stores the option and sets `dvrqlycmoiurbq.sxpfbirrzirxjo = true` (game input suppressed); `stopEditingKeybind` clears both.
  - `Esc` with button 0 clears the bind to `KEY_NONE` and stops.
  - Left mouse (button 1) on a normal key assigns immediately.
  - F1..F25 are treated as *modifiers*: the press is stored (`qrnlpcapwcydrs`, plus the modifier bitmask), and the bind is committed on release of that F-key.
  - Shift/Ctrl/Alt never commit alone; they are read from the event modifier mask: bit 0 = shift, bit 1 = control, bit 2 = alt.
- **Conflict detection (`dsplnkhucshlpu`).**
  - One clash key per option: `(value name, shift, control, alt, modifier name)`; single-key options use just the key name. [LOCAL] `qisjocjgkvcyvb`.
  - Sources are tagged `LUNAR` (`esuxubzwcoaysa.LUNAR`, id = option id, label = option name) or `MINECRAFT` (id = untranslated key description, label = key description).
  - Every Lunar option, every registered MC keybind, and every vanilla `KeyBinding` is fed in; `KEY_NONE` never clashes.
  - Options can opt out (`bdhyowqhqhxtci`, `lvorslrmczpgwy`) and whole categories are skipped when their feature module is disabled (`ymcojylhbgyccw#xzamxzrnibvfxv`).
  - Clash sets propagate to both Lunar options (`zorqjutgeeympm` -> `DUPLICATE_KEY` badge) and MC keybinds (`bridge$setClashesWith`). Updates are deferred during profile switches (`deferKeyBindUpdates` / `runDeferredKeyBindUpdates`).
  - Assignment is still allowed when clashing; UI only shows the red chip and "Clashes with: <name>[, <name>]" tooltip. [LOCAL] `bridge-option-renderer.js`; matches `research/13`.
- **Reset.** Each option has a `reset()`; the UI callback `reset(scope, id, featureId)` calls it. Esc-in-capture is the separate "clear" path. [LOCAL]
- **Persistence.** Global controls page -> `controls.json`; emote/spray -> `cosmetic-controls.json`; per-module keybinds -> `mods/<MOD_ID>.json` under `options.<optionId>` (e.g. `ZOOZ.json {"options":{"zoomKeybind":"KEY_LMENU"}}`, `FREELOOK.json {"options":{"freelook":"KEY_V"}}`). Values are enum names; multi-modifier values are the five-field JSON object. Only non-default values are written. [LOCAL] on-disk files + `wvijravwwsuivj#djjzrttvgwvcss`.

---

## 5. Profiles

[LOCAL] `wqplyigusdcloy`, `wfogtbicsdcfjj`, `vcgpckbrrqrisb`, `profile_manager.json`.

- **Storage.** Each profile is a directory under `settings/game/<ProfileName>/` containing
  `general.json`, `performance.json`, `controls.json`, `cosmetic-controls.json`, `mods.json`,
  `cosmetics.json`, `sound_settings.txt` and a `mods/` folder of per-mod files. The index is
  `settings/game/profile_manager.json`. [LOCAL] directory listing + manager `save()`.
- **Index format.** Array of `{name, displayName, default, active, iconName, server,
  shareCode, shareHash}`. Live file: `Default` (default, active), `Arena PvP`
  (`crossed-swords`), `Hypixel Skyblock` (`hypixel`), `UHC` (`apple`). Icons resolve to
  `assets/lunar/icons/profiles/<iconName>.png`. [LOCAL]
- **Create = clone.** `kehuirftdomfkc(name)` copies the *current* profile directory to the new
  name and immediately switches to it; there is no blank-profile path and no separate clone
  action. Limit is 8 (`cpoayrsjlkyzjl`). [LOCAL]
- **Switch.** `izzkxeudczofbr(profile)` closes the settings/mod managers, flushes every option
  manager (`eqmtygwjnmswyu#save`), defers keybind updates, loads the new profile's files,
  re-inits, then runs the deferred conflict refresh. [LOCAL]
- **Delete.** `infmyetfabzxkl(profile)` removes it from the list and deletes its directory.
  The UI path first marks it with `wcmjccnhgstllm`; deletion then runs on the next world-load
  event (`npaeszlzqdoncz`), not immediately. [LOCAL] ctor + `wqplyigusdcloy` lines 127-139.
- **Reset default profiles.** `ysrxileplwncbp(profile)` only works for the three shipped names
  (`nqakfksoaalmzz = [Arena PvP, Hypixel Skyblock, UHC]`): it switches away if active, deletes
  the directory and recopies the shipped asset at the same list index. [LOCAL]
- **Rename.** No method on `vcgpckbrrqrisb` changes a profile name, and displayName is written
  from the directory name, so renaming in-game is not supported by this build. [INFERRED]
- **Per-profile vs global.** Everything routed through `wvijravwwsuivj.file()` is per profile;
  `internal.json` (`qkooxqgixkfyvd`, `cttqhzqzfmpsgh() == true`) and `profile_manager.json`
  live at the settings root. Global files observed: `accounts.json`, `features.json`,
  `global_options.json`, `internal.json`, `jams.json`, `main_menu_theme_manager.json`,
  `metadata_fallback.json`, `profile_manager.json`, `rewind.json`, `saved_skins.json`,
  `statistics.json`, `waypoints.json`, `migrator-hash`, `version`. [LOCAL]
- **Versioning.** Every settings JSON carries `version` 44 and `coreVersion` 4 in this install;
  `slibzgqdetljpd` migrates older objects on load and writes the current header on save.
  [LOCAL]

---

## 6. Match-it list for `OjbsScreen` Settings tab

1. Use a three-scope model `GENERAL / PERFORMANCE / CONTROLS` with a `FEATURE` scope for
   per-mod options, and a left category rail fed by section headers rather than a flat list.
   [LOCAL] `gfpdbkoyqoabkd`, `option-container.js`.
2. Window 900x700 with a 300-350 px sidebar, 24 px content padding, 24 px row gap. [LOCAL]
3. Two-column rows only for plain toggles; any option with a description spans full width
   (`calc(50% - 12px)` rule). [LOCAL]
4. Section headers are collapsible, 18 px weight 500, with a 16 px stroke icon and a 21x20
   chevron; the page title is 24 px weight 700. [LOCAL]
5. Toggle: 40x20 track, 12 px knob, on = `#07F361` on `rgba(3 253 21/.18)`, off = `#B1B3C0`.
6. Keybind chip: min 200 px wide, `?` while capturing, modifier chips, red chip + "Clashes
   with:" tooltip on conflict, Esc clears, F-keys become modifiers. [LOCAL]
7. Slider: title and min/max labels, step from the option, value debounced ~30 ms before
   writing; dropdowns get `md` only when described. [LOCAL]
8. Put Advanced-only options behind a shield toggle (18x18) instead of a separate page.
   [LOCAL]
9. Persistence split: global `controls.json` for menu/wheel binds, `mods/<MOD>.json` for
   per-mod binds, `profile_manager.json` for the profile index. [LOCAL]
10. Profile actions: create-by-cloning the active profile, switch (reload everything), delete
    on next world load, restore-default for shipped profiles, cap 8. [LOCAL]

---

## 7. Limits

- The WebOSR React source is minified; component names like `option-container` come from the
  module filenames and imports, not source maps. `[INFERRED]` where a role is inferred from
  usage.
- Exact per-tab pixel rows were not measured at runtime; constants above are the literal CSS
  and inline styles, which is what the renderer uses. `[LOCAL]` for values,
  `[INFERRED]` for how they compose on a given screen size.
- `research/13-mod-menu-visual-spec.md` numbers (search 100x14, 4 px visible scrollbar,
  15 px indent) come from its own doc-08 evidence; the CSS here shows a 16 px scrollbar track
  with a 6 px visible thumb, so treat the "4 px" line as the older observation.
