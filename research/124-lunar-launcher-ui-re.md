# 124 - Lunar launcher renderer UI RE (`app.asar`, launcher 3.8.9-ow)

**Desk:** subagent (swarm). **Date:** 2026-12-19. **Repo:** `C:\Users\jpzan\Downloads\ojbs-lunarclient making` (Windows).
**Sources:** `C:\Users\jpzan\AppData\Local\Programs\Lunar Client\resources\app.asar` (24,127,994 bytes) [LOCAL];
`crates/ojbs-launch/assets/lunar-ui/**` (657 files) [LOCAL]; `research/{04,43,85}` [LOCAL].
**Scratch:** `%TEMP%\swarm\launcherui\` (extracted tree at `asar/`, analysis dumps alongside).
**Evidence key:** `[LOCAL]` read in this checkout / extracted artifact; `[INFERRED]` read from minified code, not run.
The launcher was **not executed**; everything is static evidence from the extracted bundle.

---

## 1. Asar extraction

The archive is Electron's standard asar, but this build prefixes the JSON header with a
**16-byte pickle header** instead of the usual 8:

| bytes | value (LE) | meaning |
|---|---|---|
| 0..3 | `04 00 00 00` | pickle payload size = 4 |
| 4..7 | `0x00046600` | not the JSON length |
| 8..11 | `0x000465fc` | not the JSON length |
| 12..15 | `0x000465f5` | not the JSON length |
| 16.. | `{"files":...` | JSON header starts here |

`[LOCAL]` JSON header: 288,245 bytes; file data starts at 288,264 (`0x46608`, 4-byte aligned),
verified by matching the SHA-256 of an extracted file against its `integrity.hash` in the header.
A stock `npx asar extract` would mis-parse this; a manual header walk is the reliable route.
**Result: 1,066 files extracted.**

Package facts from `package.json` `[LOCAL]`:

| field | value |
|---|---|
| name / version | `lunarclient` / `3.8.9-ow` |
| author | Moonsworth LLC |
| main | `dist-electron/electron/main.js` |
| electron | `44.10.1` |
| branch / commit | `master` / `40815c1c1f7b50aa2e9e0e61eff3b8a7fa843865` |
| product deps | better-sqlite3, chokidar, electron-redux, filtrex, jose, prismarine-nbt, socket.io-client 2.5.0, systeminformation, ws 8, yauzl, 7zip-bin, bsdiff-node |

The tree splits into `dist/` (renderer), `dist-electron/` (main + preload), `node_modules/`
(bundled at runtime), and `build/` (tray icons).

---

## 2. Renderer inventory

### 2.1 HTML documents (7) and their windows `[LOCAL]`

| html | window | default size (from settings defaults) | chrome |
|---|---|---|---|
| `main.html` | main launcher | 1300 x 750 | frameless (`frame:false`), custom topbar |
| `satellite.html` | friends / chat satellite | 1200 x 700 | own topbar |
| `mission-control.html` | logs + notes | 1300 x 750 | own topbar |
| `updater.html` | updater | 300 x 400 | frameless, not resizable |
| `embedded-browser.html` | wiki / embedded web | 565 x 445 | browser view host |
| `embedded-checkout.html` | Tebex / PayNow store | window-sized | `transparent`, `frame:false` on Windows |
| `visualise-resolution.html` | resolution preview | 854 x 480 | `transparent`, frameless, always on top |

`main.html` mounts `#root`, preloads ~70 ES-module chunks, links `consts.css`,
`use-history-navigation.css` and `main.css`, and shows a `#loading-screen` with the Lunar logo
(hidden by a `MutationObserver` once React mounts) `[LOCAL]`.

### 2.2 CSS (4 files) `[LOCAL]`

| file | bytes | content |
|---|---|---|
| `consts.css` | 291,418 | Panda CSS output: `@layer reset, base, tokens, recipes, utilities`; the whole design-token set plus utility classes |
| `main.css` | 3,071 | CMP (ads consent) modal only: `--modal-cmp-bg:#0d0d0d`, radius 8, 36px padding, Lato |
| `use-history-navigation.css` | 1,410 | router/scroll helpers |
| `find-highlight.css` | 214 | find-in-page highlight |

### 2.3 JavaScript (148 chunks) `[LOCAL]`

Vite/Rolldown module output, React 19 (`react.js`, `jsx-runtime.js`), React-Router bundled into
`consts.js`, Panda CSS runtime (`css.js`), Framer Motion (`animate.js`), zag-js UI primitives
(`ui.js`), dayjs, Sentry (`error-trigger.js`), Three.js inside `skin-changer.js`, Slate editor
inside the chat/notes bundles.

Largest bundles: `satellite.js` 1.38 MB, `consts.js` 1.23 MB, `skin-changer.js` 967 KB,
`breadcrumbs.js` 787 KB, `main.js` 668 KB, `use-history-navigation.js` 464 KB,
`embedded-checkout.js` 416 KB, `store.js` 400 KB, `renderer.js` 335 KB,
`use-toast-notifications.js` 330 KB.

### 2.4 Fonts and images `[LOCAL]`

- `DMSans-*.ttf` x18 (Black..Thin, italics) - the `modern` font family.
- `Panton-*Caps.woff2` and `Panton-*italicCaps.woff2` - the `secondary` (display) family.
- `RobotoMono-*.woff2` xseveral - the `mono` family.
- `Minecraft-{Regular,Italic,BoldItalic}.woff2` - the `minecraft` family.
- 21 png / 9 webp / 1 jpeg illustrations (news, cosmetics, boosted frames, partner logos...).

The `lunar-ui` asset set we ship comes from `lunar.jar` (in-game), not from `app.asar`;
it has Raleway/Roboto but no DM Sans/Panton/Roboto Mono. The launcher's own DM Sans TTFs are in
the asar only.

---

## 3. App shell

### 3.1 Chrome and topbar `[LOCAL]`

- Main window is frameless; the renderer draws the whole chrome.
- Topbar: **40 px high** (`height:40, minHeight:40`), background `midnight.1` (`#0C0D12`),
  `padding-left:20px`, `padding-right:6px`, `user-select:none`.
- Left side: optional hamburger, Lunar logo + "Lunar Client" label (12 px DM Sans medium,
  line-height 14) inside an about popover, back/forward history arrows (20x20, radius 6),
  centred breadcrumb trail (12 px, medium, `space.11`), drag region.
- Right side: coins balance, notification bell/inbox, download queue, Lunar FM radio player,
  search trigger, account chip, window controls (minimise / maximise / close).
- Sidebar entries (in order) `[LOCAL]`: launchpad `/`, versions `/versions`, explore `/explore`,
  speedrunning (when enabled), servers `/servers`, satellite window, news (external),
  store (route when embedded store is on, else external URL). Dynamic entries come from
  `metadata.navItems`; promotions can inject one entry.
- Modals are a redux-driven registry (`metadata.modals.<id>.open`): `settings`, `about`,
  `announcement`, `licenses`, `profile-wizard`, `unlink-social`, `change-stream`,
  `execute-deeplink`, `stations`, `search`, plus content prompts
  (`age-verification`, `content-gate`, `family-required`, `free-memory-warning`,
  `hosts-override`, `no-multiplayer`, `shared-game-directory-warning`, `file-permission`,
  `sensitive-import-fields`, `unverified-modpack-files`, `appimage-move`,
  `stale-desktop-entries`, `first-layer-cmp`) `[LOCAL]`.
- "Running instances" pill sits bottom-centre: `position:fixed`, `bottom:0`, `left:50%`,
  `bg:midnight.1`, `border-top-radius:18px`, shadow `0 -4px 20px rgba(0,0,0,.41)` `[LOCAL]`.

### 3.2 Defaults observed in the main process settings store `[LOCAL]`

`launcher-resolution-*` as in §2.1, `language:en_US`, `explore-provider:CurseForge`,
`explore-type:mod`, `views-servers-tab:featured`, `views-versions-sort:popular`,
`show-hidden-settings:false`, `discord-rich-presence-language` unset, `mission-control-*`
wiki display defaults, `profile-groups:[]`, `servers-favorites:[]`.

---

## 4. Routes and screens

### 4.1 Main window (`main.js`) `[LOCAL]`

| route | screen |
|---|---|
| `/` | Launchpad (home): launch card, news, friends pane, quick play |
| `/explore` (+ `?type=mod|modpack|resourcepack|shader|datapack&provider=&profile=&query=`) | Content browser |
| `/versions` | Profile/version library |
| `/versions/lunar/:id`, `/versions/vanilla/:id`, `/versions/badlion/:id`, `/versions/modpacks/:id`, `/versions/user-modpacks/:id`, `/versions/featured` | Version detail |
| `/versions/:id/` + `content`, `mods`, `mods/explore`, `resourcepacks`, `resourcepacks/explore`, `shaders`, `shaders/explore`, `datapacks`, `datapacks/explore`, `worlds`, `servers`, `schematics`, `options`, `files`, `gallery`, `changelog`, `description`, `information`, `versions` | Version detail tabs |
| `/:provider/:projectKind/:id` (`/modrinth/...`, `/curseforge/...`) | Project page |
| `/:provider/organization/:id`, `/:provider/user/:id` | Creator pages |
| `/servers`, `/servers/:tab` (`featured`, `community`, `favorites`) | Server browser |
| `/skin-changer` | Skin / cape / preset editor |
| `/screenshots` | Screenshot manager |
| `/speedrunning/*` | Speedrunning hub |
| `/guest` | Guest welcome (Microsoft login or continue as guest) |
| `/overwolf-test` | Overwolf overlay test |
| `*` | fallback |

The router is a custom history-navigation layer (`use-history-navigation.js`) over
react-router; navigation goes through `window.lunar.misc.switchRoute({route, initiator})`
so the main process owns the window's route and can push `misc:switchRoute` back `[LOCAL]`.

### 4.2 Satellite window (`satellite.js`) `[LOCAL]`

| route | screen |
|---|---|
| `/` | Friends / conversation list, presence, create conversation |
| `/chat/:targetId` | Conversation view: messages, embeds, pins, member popouts |

### 4.3 Mission Control (`mission-control.js`) `[LOCAL]`

| route | screen |
|---|---|
| `/` | default view |
| `/:view/*` | console (logs), notes, and other views |
| `/instance/:launchId/*` | per-instance logs |

### 4.4 Other windows `[LOCAL]`

- Updater: `updater.js` (12 keys; download/restart/admin-required states).
- Embedded checkout: `embedded-checkout.js` (Tebex JS checkout / PayNow).
- Embedded browser: `embedded-browser.js` + history listeners (`windows:wikiBack/Next/Home/Refresh`).
- Resolution preview: `visualise-resolution.js`.

---

## 5. Design system

### 5.1 Theme tokens `[LOCAL]` (from `consts.css`)

Base palette (dark theme is the only shipped theme, `<html class="dark">`):

| token | value |
|---|---|
| `space.1` | `#13141A` |
| `space.2` | `#1A1B21` |
| `space.3` | `#22232C` |
| `space.10` | `#797B87` |
| `space.11` | `#B1B3C0` |
| `space.12` | `#EDEEF3` |
| `midnight.1` | `#0C0D12` |

Radii: `launcherRadiusXs 3`, `Sm 5`, `Md 10`, `Lg 16`, `Xl 20`, `Circle 50%`.
Launcher font sizes: `xs 4`, `sm 8`, `sd 10`, `md 12`, `ld 14`, `lg 16`, `xl 20`, `xxl 24`,
`5xl 40` (px).
Fonts: `modern` = DM Sans, `secondary` = Panton, `mono` = Roboto Mono, `minecraft` = Minecraft
(all with `"Noto Sans"` fallback).
Brand colours: `launcherColors.launcherBackground` `linear-gradient(250deg,#202128,#07090d)`,
blue `#3b96be`/hover `#42a8d3`, green `#3bbe54`/hover `#47d060`, red `#db4040`,
purple `#b83de6`, orange `#e6913d`, status online/away/do-not-disturb/invisible
`#07d35c` / `#f9b623` / `#ff4d4f` / `#07d35c`, chat backgrounds `#15161c`, `#0D0C12`,
context-menu `#252629` hover `#303137`, notification `#202128`.

Named keyframes (`consts.css`): `collapse-in/out`, `dialog-in/out`, `fadeIn/out`,
`fadeOutRejected`, `lcButtonHighlight`, `luckyChroma`, `ping`, `popover-in/out`,
`profileCardSlideInFromLeft/Right`, `progressFill`, `pulseApplying`, `pulseKeep`, `radioWave`,
`skeletonPulse/pulse/Shine`, `slide-in/out(+left/right)`, `spin`, `statusIconGlow(Rest)`.

### 5.2 Component library `[LOCAL]`

`ui.js` wraps zag-js primitives with Panda recipes: buttons, icon buttons, dialogs/popovers,
dropdown menus, context menus, tooltips, tabs, switches, checkboxes, radio groups, sliders,
date pickers, avatars, skeletons, progress bars, scroll areas, toasts, select fields, badges,
chips, search fields. Layout primitives (`Box`, `Flex`, `Grid`, `Text`) come from the same
styled-system layer; everything is token-driven, no raw hex in feature code except legacy
`launcherColors.*`.

### 5.3 Recovered layout values `[LOCAL]`

| element | value |
|---|---|
| topbar | 40 px, `midnight.1`, padding 20/6 |
| launch button | 325 x 75 px inside a fit-content container |
| news hero card | height 315 px, radius 16 px |
| hero/home split | image `calc(100% - 500px)` + panel 500 px |
| profile row | `min-height:46px`, radius 8, gap 12 |
| account avatar strip | height 42 px, `gap:10px`, `padding:0 6px` |
| sidebar icon button | 28 x 28 (topbar controls use the same size), radius 8 |
| rail/icon buttons | 30 x 30 icon chip in lists |
| card grids | versions/explore: 1/2/3 columns at 1024/1536 px; screenshots `auto-fill minmax(300px,1fr)`; skin presets `minmax(150px,1fr)`; explore page `minmax(170px,1fr)` |
| scrollbar | 6 px in launcher scroll areas, 16 px track in lists |
| tooltip/popover offset | placement right, `mainAxis:24` for sidebar popovers |

Exact sidebar rail width was **not recovered** from the bundle `[INFERRED]`: the rail is
icon-only with 28 px buttons and tooltips; treat the width as a design choice to measure from a
running instance, not as a recovered constant.

---

## 6. Screen-by-screen

All screens are React function components styled with Panda recipes; "sections" below are the
i18n namespaces and visible strings found in each chunk `[LOCAL]`.

### 6.1 Launchpad `/` (`main.js`)

- **Structure:** page header (greeting + profile selector) -> big launch card (selected profile art,
  play button 325x75 + dropdown, cancel/launching states) -> right column (friends pane,
  "add friend") -> "Latest news" feed (hero post 315 px, post cards with badges, context menu:
  mark read/unread, open link, mark all read) -> quick-play server carousel (prev/next) ->
  shortcuts to global/profile settings.
- **Data from main:** `metadata.announcements`, `metadata.posts` (read state in redux),
  `profiles.profiles`, `friends`, `servers` favourites, `settings.options`.
- **States:** no profile, launching (phase + progress), running (running-instances pill),
  offline/online, unread posts badge.

### 6.2 Versions `/versions` (`layout3.js`, `versions2.js`, `version-profile-card.js`, `featured.js`)

- **Structure:** left content with tab header (Lunar / Vanilla / Badlion / Modpacks / Featured),
  search field, sort dropdown (popular, released-oldest/newest, name asc/desc, last-played,
  time-played, mod-count, world-count), grid of profile cards, "New Profile" button.
- **Card:** icon/art, name, game version + loader chips, favourite star, mod/world counts,
  context menu (duplicate/loads/superseded badges, uninstall), running indicator.
- **Detail page (`layout.js`):** back-to-profiles, banner, tab bar:
  Content (mods), Worlds, Datapacks, Servers, Options, Files, Gallery, Profile Share.
  Version settings (memory, resolution, JVM args...) live in the Options tab and the
  settings modal.
- **Data:** `metadata.versions`, `metadata.vanillaVersions`, `metadata.badlionVersions`,
  `profiles.*` redux slice; actions go through `window.lunar.profiles.*`.

### 6.3 Explore `/explore` (`explore.js`, `catalog.js`, `creator.js`, `modpacks.js`)

- **Structure:** search bar, provider switch (CurseForge default / Modrinth), type tabs
  (mod, modpack, resource pack, shader, datapack), filter panel (features, resolutions,
  performance impact, loaders, environment, game versions, categories), "lucky" random pick,
  results grid, project page with description, gallery, changelog, files, dependencies,
  install-to-profile bar and "send to friend" dialog.
- **Data:** provider APIs via main (`curseforge:*`, `modrinth:*`), selected profile
  (`explore.tooltips.switch-profile`), install state (`use-explore-install-state.js`).

### 6.4 Servers `/servers` (`servers.js`, `servers2.js`)

- **Structure:** toolbar (directory link, sort, search with placeholder count), tabs
  Featured / Community / Favorites, filters (region, gamemode), grid/list toggle,
  server cards/tiles with icon, MOTD, ping bar, player count (`n/max`), favourites star,
  context menu (view info/statistics, play, play with profile, copy IP, add/remove favourite),
  Apex hosting promo card.
- **Data:** `window.lunar.servers.fetchServers({community, search, minecraftVersion, region,
  gameType, sort, showFilters, persist})`, `pingServer({address})`,
  `getProfileServerSummaries`, `getDatServers` for the versions server-management tab.

### 6.5 Skin changer `/skin-changer` (`skin-changer.js`, Three.js)

- **Structure:** 3D character preview, tabs Skin / Cape / Preset, skin file/URL/username lookup,
  variant (classic/slim), cape cards (incl. none), elytra show/hide, nametag badge and
  Lunar Plus/logo colour editor, presets grid (`auto-fill 150px`) with save/rename/delete/reorder.
- **Data:** `window.lunar.skin.*` -> `auth:*skin*` IPC (history, presets, capes,
  `uploadSkin({skin|skinUrl, variant})`).

### 6.6 Screenshots `/screenshots` (`screenshots.js`, `screenshot-editor.js`, `gallery*.js`)

- Grid `auto-fill minmax(300px,1fr)`, favourites, rename/delete/copy/open-folder,
  editor with a 7-column tool strip, upload with privacy setting
  (`default-screenshot-upload-privacy`: private/public/unlisted).
- **Data:** `window.lunar.screenshots.*` + `screenshots:onChanged` push event.

### 6.7 Settings (modal, not a route)

- 100 setting sections `[LOCAL]`: general/launcher (language, keybinds, animations, tooltips,
  notifications, tray/startup, updates), account & social visibility, game (memory, resolution,
  JVM args, GC, priority, GPU, game directory, snapshots), performance (download concurrency,
  speed limit, timeout, hardware acceleration), ads & data, Badlion, speedrunning, storage
  overview (directory breakdown, clean cache/leftover profiles), advanced-mode extras,
  and reset-all.
- Rendered in the modal with a searchable sidebar; each setting is `settings:set({id, input,
  initiator})` `[LOCAL]`.

### 6.8 Profile wizard (`profile-wizard.*`, 138 keys)

Step flow: choose path (wizard / install modpack / filesystem import / external import) ->
name + icon -> game version / loader -> content -> review -> create. Import paths:
`profiles:import`, `importMods`, `importPackwiz`, `importMmcZip`, `importDawnpack`,
`externalImport:scan/import` `[LOCAL]`.

### 6.9 Store / checkout (`store.js`, `store2.js`, `embedded-checkout.js`)

- Store view inside satellite/main plus two checkout backends: Tebex JS and PayNow,
  each in its own transparent frameless window. `store:getEmbedUrl`, `store:openCheckoutHandoff`,
  `store:onSessionReset`, `store:refreshGiftGauntlet` `[LOCAL]`.

### 6.10 Satellite window (friends / chat)

- Conversation list with presence, search; chat view with message groups, invites,
  link cards (server / project / profile-share embeds), pinned messages, member list popouts,
  add-members search, emoji picker, context menu (pin, delete, copy), gif search.
- Data: `window.lunar.friends.*` and `window.lunar.conversation.*` (27 conversation channels,
  10 friend channels) `[LOCAL]`.

### 6.11 Mission Control

- Console: live logs per instance, log types toggles, search with find/filter modes,
  density (cozy/compact), font size, dividers, sensitive mode, hide IP addresses,
  copy/save/upload logs, open folder, crash reports list with reveal, delete log.
- Notes: Slate-based editor with folders, search, lock, rename, move, backup/restore,
  conflict/unsaved status.
- Data: `window.lunar.logs.*` (17 channels) and `window.lunar.notes.*` (13 channels) `[LOCAL]`.

### 6.12 Guest `/guest`

- Left: Lunar logo, welcome copy, "Continue as guest" or "Login with Microsoft account",
  "login with code" (device-code flow). Right: rotating promo art.
- Data: `auth:addAccount`, `auth:startDeviceCodeLogin`, `auth:openDeviceCodeUrl`.

### 6.13 Speedrunning `/speedrunning/*`

- Stats views (MCSR, draftout), open profile, prepare modpack; `speedrunning:*` IPC.

---

## 7. Main-process IPC surface

### 7.1 Bridge mechanics `[LOCAL]` (`dist-electron/preload/launcher/index.js`)

- `contextIsolation: true`, `sandbox: false`. Preload exposes:
  - `window.electron`: `ipcRenderer` (only an **allowlist** of listeners:
    `auth:endUsernameFlow`, `auth:startUsernameFlow`, `metadata:set-language`,
    `misc:crashRenderer`, `misc:switchRoute`, `notifications:dismissToast`,
    `notifications:showToast`), `clipboard.readText/writeText`, `isPackaged`, `isOverwolf`,
    `redux.getStoreState`, `webUtils.getPathForFile`.
  - `window.lunar`: 30 namespaces, each method = `ipcRenderer.invoke('<namespace>:<method>', payload)`.
- Redux state is mirrored from the main process with **electron-redux**:
  `ipcRenderer.sendSync('electron-redux.INIT_STATE')`,
  `invoke('electron-redux.INIT_STATE_ASYNC')`, `send('electron-redux.ACTION', action)`,
  `on('electron-redux.ACTION')`, `sendSync('redux:getStoreState')`.
- Push events used by the renderer: `launch:onProgress`, `launch:onRepairProgress`,
  `logs:onLive`, `screenshots:onChanged`, `store:onSessionReset`,
  `windows:onDisplayStateChange`, `windows:onHistoryUpdate`,
  `notifications:showToast/dismissToast`, `misc:switchRoute`, `metadata:set-language`,
  `misc:applyFixAllProgress`.

### 7.2 Namespaces exposed to the renderer `[LOCAL]`

analytics, auth, badge, badlion, cache, conversation, cosmetic, curseforge, externalImport,
friends, installs, launch, logs, misc, modrinth, notes, notifications, profileFiles,
profileShare, profileSync, profiles, promotions, screenshots, servers, settings, skin, socials,
speedrunning, store, styngr, windows, worlds.

### 7.3 Channel count by namespace `[LOCAL]` (schema map in `dist-electron/electron/main.js`)

| ns | n | ns | n | ns | n |
|---|---|---|---|---|---|
| profiles | 111 | modrinth | 33 | auth | 30 |
| profile-share | 30 | misc | 28 | conversation | 27 |
| curseforge | 22 | worlds | 15 | windows | 15 |
| servers | 14 | cache | 13 | notes | 13 |
| friends | 10 | screenshots | 10 | metadata | 9 |
| styngr | 7 | notifications | 6 | launch | 6 |
| promotions | 5 | profile-files | 5 | settings | 4 |
| installs | 4 | profile-sync | 4 | cosmetic | 2 |
| store | 2 | electron | 2 | speedrunning | 2 |
| externalImport | 2 | cmp | 1 | badlion | 1 |
| badge | 1 | | | | |

**434 channels total.** Every channel is declared with a request and response validator in the
main process, e.g. `"auth:switchAccount":{request:Srt,response:t.Kt()}`.

### 7.4 Recovered payload shapes `[LOCAL]`

Validators are valibot-style objects; optional fields are `t.Fn(...)`.

```text
launch:launchGame        { initiator, bypassFabricCheck?, quickJoin?, showToast?, showWindow?,
                           navigateHome?, profileId?, launchAnother?, branch?, ram?, version?,
                           subVersion?, module? }
launch:downloadGameFiles { profileId, queueItemId }
launch:repairProfile     { profileId }         launch:cancelRepair { profileId }
launch:respondMemoryWarning ["cancel" | "recommended" | "continue"]
misc:switchRoute         { id?, route?, focus?, initiator?, currentRoute?, reuseInstance? }
misc:openExternalLink    { url, toast?{title,subtitle}, initiator?,
                           openType? (unspecified|force-embedded|force-external), launchId?, forceTokenAppend? }
profiles:select          { id, init?, gameVersion?, module? }
profiles:create          { profile, isolated? }
profiles:clone           { id, keepPlayTime? }        profiles:delete { id }
profiles:setAllocatedMemory { allocatedMemory?, forcedProfile?, recommended?, onlyIfOverridden? }
profiles:setGameResolution  { gameResolution?, forcedProfile? }
profiles:import          { path, isolated? }
servers:fetchServers     { community?, search?(0..128), minecraftVersion?, region?, gameType?,
                           sort?, showFilters?, persist? }
servers:pingServer       { address (1..256) }
windows:open / close     { id }
auth:switchAccount / removeAccount { uuid }
auth:setUsername         { username?, remoteId }
auth:uploadSkin          { skin?ArrayBuffer | skinUrl?, variant }
auth:saveSkin            { textureUrl, type, name }
settings:set             SetSettingProps { id, input, initiator? }   (discriminated union per setting)
```

Response envelope for every channel is `t.Kt()` - a result wrapper (ok/error), so renderer calls
return `{ ...data }` or `{ error }` and are handled per call site `[INFERRED]`.

---

## 8. Delta against our Win32 GUI (`crates/ojbs-launch/src/gui/*`)

Cross-checked with `research/85` (71-feature matrix: 24 parity, 9 better, 14 partial,
15 missing, 9 dropped) `[LOCAL]`. Our GUI is native Win32 + GDI (`win32.rs`, `render.rs`,
`theme.rs`, `app.rs` 462 KB), not Electron.

### 8.1 Screen coverage

| Lunar screen / surface | ours | delta |
|---|---|---|
| Main shell + rail | **have** (`app.rs:48-78`, `:2382-2500`) but rail is a wide labelled rail (200 DIP design in 04) vs Lunar's narrow icon rail | layout differs; no breadcrumbs, no history arrows |
| Frameless chrome + 40 px topbar | **lack** - native `WS_OVERLAPPEDWINDOW` caption + in-client topbar (`win32.rs:406-436`, `app.rs:2258`) | 85 rates `partial` |
| Launchpad home | **partial**: hero launch card, version dropdown, progress (`app.rs:2634-2960`, `3508`, `3285`) | no news feed, no friends pane, no quick-play carousel |
| Versions library | **partial**: read-only profile summaries (`profiles.rs`, `app.rs:3594-4004`) | no wizard, no per-version tabs, no mod/content management |
| Explore / mod browser | **lack** | `dropped` in 85 |
| Servers | **partial**: editable saved list (`servers.rs:69-258`) | no tiles, ping, MOTD, player counts, tabs |
| Skin changer | **lack** | no cosmetic surface |
| Screenshots | **lack** | no manager |
| Settings | **partial**: GAME/UPDATES/LAUNCHER/ABOUT sections (`app.rs:4656-5038`) | no search, no 100-section breadth, no modal layout |
| Profile wizard | **lack** | read-only profiles |
| Accounts drawer | **have/parity**: right drawer 340 DIP (`app.rs:41`, `4276-4656`) | no add-account flow (85 P0 #1) |
| Mission Control | **partial**: in-window Logs tab (`app.rs:3346-3448`) | no separate window, no search, no notes |
| Satellite / friends chat | **lack** | dropped |
| Store / checkout | **lack** | dropped |
| Guest / first-run | **partial**: offline name + Lunar accounts | no `/guest` style welcome |
| Speedrunning | **lack** | n/a |
| Notifications / inbox | **lack** | dropped |
| Tray | **have/parity** (`win32.rs:286-373`) | - |
| Single instance / deeplinks | **have/better** (`single_instance.rs`) | - |

### 8.2 What a 1:1 port of one screen needs

For each screen the port has three layers:

1. **Asset layer** - DM Sans (regular/medium/semibold/bold at minimum), Panton for headings,
   Roboto Mono for logs, the SVG icon set (icons are inline React components in the bundle;
   they must be extracted path-by-path), panoramas/splash (already in `lunar-ui`), and the
   nine-slice widget art (`ui/widgets-*` in `lunar-ui`, currently unused).
2. **Layout layer** - token table from §5.1, topbar 40 px, rail/icon sizing, card radii
   (5/10/16/20), grid breakpoints (1/2/3 columns at 1024/1536), spacing scale.
3. **Behaviour layer** - route + breadcrumb history, modal registry, hover/active/focus states,
   push events, and the data contract (`window.lunar.*` equivalents in `worker.rs`).

Our renderer is GDI immediate-mode; it can draw all of this, but every widget is hand-drawn
(`render.rs`), so visual parity is a drawing/asset problem, not a framework problem.

---

## 9. Top-10 improvements, ranked (effort S/M/L)

Ranked by visual + functional impact on a 1:1 launcher port, blending this RE with 85's P0/P1 list.

| # | Improvement | Why | Effort |
|---|---|---|---|
| 1 | Frameless window chrome + 40 px custom topbar (logo/about, history arrows, breadcrumbs, window controls) | The single largest visual difference; every screen sits inside it | M |
| 2 | Port the design tokens into `gui/theme.rs` (space palette, midnight, radii 3/5/10/16/20, type scale 4-40, DM Sans/Panton/Roboto Mono) | Everything else inherits correctness from the token layer | S |
3 | Microsoft sign-in / add-account flow | 85's P0 #1; without it a fresh machine cannot play | L |
| 4 | Profile write management (create wizard, clone, rename, delete, import) | 85's P0 #2; turns read-only list into a launcher | M |
| 5 | Server browser status: ping, MOTD, player counts, tiles, Featured/Community/Favorites | 85's P0 #3; the servers screen is currently a flat list | M |
| 6 | Settings modal breadth + search (100 Lunar sections, ours has 4 groups) | Most of our config is invisible in the UI today | M |
| 7 | Versions screen layout: 1/2/3-column cards, sort menu, per-version tab bar (content/worlds/datapacks/servers/options/files/gallery) | Brings the biggest screen to Lunar's information architecture | M |
| 8 | Mission Control as a separate window with log search, filters, crash reports, notes | 85 P1; improves the debugging loop | M |
| 9 | Account chip + inbox + install-queue controls in the topbar | Completes the shell; small widgets, high visibility | S |
| 10 | Screenshot manager (grid `minmax(300px,1fr)`, editor, upload privacy) | Missing surface, self-contained | M |

Deferred but high value: explore/mod browser (L), skin changer (M), satellite chat (L),
store checkout (L), i18n (L).

---

## 10. Method and limits

- The asar was extracted with a purpose-built header walker because the archive has a non-standard
  16-byte prefix; extracted file hashes were validated against the archive's integrity table.
- All JS is minified production output with no source maps. Component trees were reconstructed
  from i18n key order, styled-component definitions, route strings and the preload/main schema maps,
  not from source.
- Exact pixel values are quoted only where recovered verbatim from the bundle; values marked
  `[INFERRED]` or "not recovered" were not guessed.
- The launcher was not run, so hover/focus/animation timing and the rail width remain to be
  measured against a live instance.
- Lunar-derived assets are private-use extracts (see `crates/ojbs-launch/assets/lunar-ui/MANIFEST.txt`);
  keep that constraint in mind before shipping anything derived from them.
