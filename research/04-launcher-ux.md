# 04 — Launcher UX & GUI Engineering

Scope: offline crate availability for a Windows GUI, Lunar Client launcher UX from public sources,
the real Lunar profile/config schemas on this machine (read-only), and a concrete design +
implementation plan for an own-brand GUI inside `ojbs-launch` that keeps the CLI working.

Environment: Windows (`win32`), PowerShell, Rust 1.100.1 toolchain, `cargo --offline` only.
No existing repo files were modified for this report.

---

## 1. Offline crate inventory

### 1.1 Source of truth

- Registry source dir: `C:\Users\jpzan\.cargo\registry\src\index.crates.io-1949cf8c6b5b557f\`
  (100 extracted crates).
- Registry cache: `C:\Users\jpzan\.cargo\registry\cache\index.crates.io-1949cf8c6b5b557f\`
  (100 `.crate` files, same names/versions — every extracted crate also has its archive).
- Workspace `Cargo.lock` resolves `windows 0.58.0`, `windows-core 0.58.0`, `windows-sys 0.52.0`,
  `windows-targets 0.52.6` (+ all `windows_*` 0.52.6 import-lib crates) because `ojbs-hud` already
  depends on `windows 0.58`.

### 1.2 GUI toolkit crates — verdict: NONE cached

Scanned the full registry list for: `egui`, `eframe`, `winit`, `tao`, `wry`, `webview2`,
`webview2-com`, `imgui`, `native-windows-gui`/`nwg`, `fltk`, `slint`, `iced`, `druid`,
`raw-window-handle`, `gtk`, `qt`, `skia`, `crossfont`, `lyon`, `swash`, `ab_glyph`, `rfd`,
`tinyfiledialogs`, `softbuffer`, `pixels`, `direct2d`/`d3d` wrappers, `web-view`, `wxWidgets`.

Result: **zero matches.** None of those crates (any version) exist in the local source tree or
`.crate` cache. Cargo runs `--offline`, so pulling one is not possible.

### 1.3 What IS cached and usable

| Crate | Version | Present in | Use for the launcher |
|---|---|---|---|
| `windows` | 0.58.0 | src + cache + **Cargo.lock** | Recommended. Full typed Win32 bindings; feature-gated, all needed features exist in the cached crate (see §1.4). Add to `ojbs-launch` under `[target.'cfg(windows)'.dependencies]`. No new crates fetched, lock unchanged. |
| `windows-core` / `windows-implement` / `windows-interface` / `windows-strings` / `windows-result` / `windows-targets` | 0.58.0 / 0.52.6 | src + cache + lock | Transitive of `windows`; already locked. |
| `windows-sys` | 0.61.2 (also 0.45.0/0.52.0 in cache/lock) | src + cache | Raw FFI alternative; 0.61.2 is NOT in the workspace lock and needs `windows-link 0.2.1` (cached). Works offline but adds a lock entry; `windows 0.58` is the cleaner path. |
| `fontdue` + `ttf-parser` | 0.9.5 / 0.25.1 | src + cache + lock | If we want HUD-style CPU-rasterised text into a DIB (ojbs-hud `canvas.rs` pattern). Not required if GDI `DrawTextW` is used. |
| `serde`, `serde_derive`, `serde_json` | 1.0.230 / 1.0.157 | lock | Config, profiles, `LaunchRequest` persistence. |
| `ureq` (+ `rustls`, `ring`, `webpki-roots`) | 2.12.1 | lock | Account token refresh, update manifest check (already used by launch/accounts). |
| `base64`, `uuid`, `zeroize`, `flate2`, `sha1` (own impl), `url`, `percent-encoding`, `form_urlencoded`, `walkdir`, `same-file`, `once_cell`, `log`, `thiserror`, `smallvec`, `cc`, `shlex` | see §1.5 | src + cache | Available as needed. `ojbs-launch` already has its own SHA-1 (`src/sha1.rs`) and `flate2` via deps. |

### 1.4 `windows 0.58` features verified in the cached crate

The cached `windows-0.58.0/Cargo.toml` exposes (all feature names confirmed, implementation
modules present in `src/Windows/Win32/...`):

- `Win32_Foundation`
- `Win32_UI_WindowsAndMessaging` (window class, messages, `CreateWindowExW`, `SetTimer`, `PostMessageW`, `TrackMouseEvent`, `SetCapture`, `MessageBoxW`, …)
- `Win32_UI_Controls` (`InitCommonControlsEx`, `SetWindowSubclass`, `DefSubclassProc`; `comctl32`)
- `Win32_UI_Controls_Dialogs`, `Win32_UI_Shell` (`ShellExecuteW`, `SHBrowseForFolderW`, `Shell_NotifyIconW`), `Win32_UI_Shell_Common`
- `Win32_UI_HiDpi` (`SetProcessDpiAwarenessContext`, `GetDpiForWindow`, `AdjustWindowRectExForDpi`)
- `Win32_UI_Input_KeyboardAndMouse`, `Win32_UI_Accessibility`
- `Win32_Graphics_Gdi` (`CreateDIBSection`, `CreateFontW`, `DrawTextW`, `RoundRect`, `CreateRoundRectRgn`, `FillRect`, `SetBkMode`, `BitBlt`, …)
- `Win32_Graphics_Dwm` (`DwmSetWindowAttribute`, `DWMWA_USE_IMMERSIVE_DARK_MODE = 20`, `DWMWA_CAPTION_COLOR = 35`, `DWMWA_BORDER_COLOR = 34`)
- `Win32_Graphics_Direct2D`, `Win32_Graphics_DirectWrite`, `Win32_Graphics_Imaging`, `Win32_Graphics_OpenGL`, `Win32_Graphics_Printing`
- `Win32_System_Com`, `Win32_System_DataExchange` (clipboard: `OpenClipboard`, `SetClipboardData`, `CloseClipboard`), `Win32_System_Ole`
- `Win32_System_LibraryLoader`, `Win32_System_Threading`, `Win32_System_SystemInformation` (`GlobalMemoryStatusEx`), `Win32_System_Memory`, `Win32_System_Power`, `Win32_System_ProcessStatus`, `Win32_System_Time`, `Win32_System_Registry`, `Win32_System_Console`, `Win32_System_Diagnostics_Debug`
- `Win32_Storage_FileSystem`, `Win32_Globalization`

No `windows-sys`/`windows` feature pulls a new crate: `windows 0.58` has only `windows-core`,
`windows-targets` as dependencies, both cached and locked.

### 1.5 Complete cached crate list (name-version)

`adler2-2.0.1, allocator-api2-0.2.22, base64-0.22.1, bytes-1.12.2, cc-1.14.0, cesu8-1.1.0,
cfg-if-1.0.5, combine-4.6.10, core_maths-0.1.1, crc32fast-1.5.6, displaydoc-0.2.7,
equivalent-1.0.3, find-msvc-tools-0.1.18, flate2-1.1.11, foldhash-0.1.5, fontdue-0.9.5,
form_urlencoded-1.2.3, getrandom-0.2.17, getrandom-0.4.4, hashbrown-0.15.5, icu_collections-2.4.0,
icu_locale_core-2.4.0, icu_normalizer-2.4.0, icu_normalizer_data-2.4.0, icu_properties-2.4.0,
icu_properties_data-2.4.0, icu_provider-2.4.0, idna-1.1.0, idna_adapter-1.2.2, itoa-1.0.19,
jni-0.21.1, jni-sys-0.3.1, jni-sys-0.4.1, jni-sys-macros-0.4.1, jvmti-bindings-3.0.2,
libm-0.2.16, litemap-0.8.3, log-0.4.35, memchr-2.8.4, miniz_oxide-0.9.1, once_cell-1.21.4,
percent-encoding-2.3.2, potential_utf-0.1.6, proc-macro2-1.0.107, quote-1.0.47, ring-0.17.14,
rustls-0.23.49, rustls-pki-types-1.16.0, rustls-webpki-0.103.17, same-file-1.0.6,
serde-1.0.230, serde_core-1.0.230, serde_derive-1.0.230, serde_json-1.0.157, shlex-2.0.1,
simd-adler32-0.3.10, smallvec-1.16.6, stable_deref_trait-1.2.1, subtle-2.6.1, syn-2.0.119,
syn-3.0.10, synstructure-0.14.0, thiserror-1.0.69, thiserror-impl-1.0.69, tinystr-0.8.5,
ttf-parser-0.25.1, unicode-ident-1.0.27, untrusted-0.9.0, ureq-2.12.1, url-2.5.9, utf8_iter-1.1.0,
utf_types-1.0.0, uuid-1.29.3, walkdir-2.5.1, webpki-roots-0.26.11, webpki-roots-1.0.12,
winapi-util-0.1.11, windows-0.58.0, windows-core-0.58.0, windows-implement-0.58.0,
windows-interface-0.58.0, windows-link-0.2.1, windows-result-0.2.0, windows-strings-0.1.0,
windows-sys-0.45.0, windows-sys-0.61.2, windows-targets-0.42.2, windows-targets-0.52.6,
windows_aarch64_gnullvm-0.42.2, windows_aarch64_msvc-0.42.2, windows_i686_gnu-0.42.2,
windows_i686_msvc-0.42.2, windows_x86_64_gnu-0.42.2, windows_x86_64_gnullvm-0.42.2,
windows_x86_64_msvc-0.42.2, windows_aarch64_gnullvm-0.52.6, windows_aarch64_msvc-0.52.6,
windows_i686_gnu-0.52.6, windows_i686_msvc-0.52.6, windows_x86_64_gnu-0.52.6,
windows_x86_64_gnullvm-0.52.6, windows_x86_64_msvc-0.52.6, writeable-0.6.4, yoke-0.8.4,
yoke-derive-0.8.4, zerofrom-0.1.8, zerofrom-derive-0.1.8, zeroize-1.9.2, zerotrie-0.2.5,
zerovec-0.11.9, zerovec-derive-0.11.7, zlib-rs-0.6.10, zmij-1.0.23`

(Workspace `Cargo.lock` additionally contains target/wasm-only packages such as `bumpalo`,
`futures-*`, `js-sys`, `wasm-bindgen*`, `wasi`, `libc`, `r-efi`, `rustversion`, `slab`,
`pin-project-lite`, `windows-sys 0.52.0` — none of which are GUI crates.)

### 1.6 Verdict

- **No cached third-party GUI framework exists.** Pure Win32 is the only offline route.
- **Recommended: `windows 0.58` (already workspace-locked via `ojbs-hud`) + Win32/GDI.**
  Reuse `ojbs-hud/src/platform.rs` patterns: `SetProcessDpiAwarenessContext(PER_MONITOR_AWARE_V2)`,
  `RegisterClassW`/`WNDCLASSW`, `CreateWindowExW`, `GetMessageW` loop, `SetTimer`, the
  `CreateDIBSection` top-down 32-bpp surface, `static APP: AtomicPtr<App>` or `GWLP_USERDATA`.
- UI strategy: **custom-painted dark chrome in the client area** (GDI into a double-buffered DIB)
  **+ native child `EDIT` controls** for text inputs (caret, IME, selection, clipboard, Ctrl+A/C/V
  come free; dark colours via `WM_CTLCOLOREDIT`/`WM_CTLCOLORSTATIC`). A multiline read-only
  `EDIT` also serves as the log view (`ES_MULTILINE | ES_READONLY | WS_VSCROLL | ES_AUTOVSCROLL`).
- Skip `comctl32` v6 controls (ListView/Tab/Progress) for the first slice: they need a side-by-side
  application manifest embedded through linker args; custom-drawn lists/tabs/progress avoid that
  and look consistent. If we later want `TaskDialog`/`ListView`, embed a manifest via `build.rs`
  `cargo:rustc-link-arg-bins=/MANIFEST:EMBED` + `/MANIFESTINPUT:<file>` (MSVC linker, no crate).
- Dark title bar: `DwmSetWindowAttribute(hwnd, DWMWA_USE_IMMERSIVE_DARK_MODE (20), &1, 4)` on
  Win10 2004+/Win11; `DWMWA_CAPTION_COLOR (35)` + `DWMWA_BORDER_COLOR (34)` on Win11 only
  (non-fatal if it returns an error on older builds).

---

## 2. Lunar Client launcher UX (public sources)

Status legend: **[V]** verified in a cited public source or in local installed files,
**[A]** assumed / inferred (no public confirmation found).

### 2.1 Sources

| # | URL | What it establishes |
|---|---|---|
| S1 | https://www.lunarclient.com/news/the-new-launcher-is-here | v3 launcher rewrite: guest login page, Click to Login / slide-out account manager, home screen, Servers tab, notifications inbox, system tray app, settings page, Electron 25 |
| S2 | https://www.lunarclient.com/news/how-to-use-the-new-lunar-client-launcher | Discord RPC toggle bottom-left icon, social/friends pane right side, settings icon bottom-left, advanced mode/animations/tooltips/languages, top-right account icon → Add Another Microsoft Account, notification button, version selector sort/grid-list/slideshow |
| S3 | https://www.lunarclient.com/news/getting-started-with-lunar-client | Launch button + green arrow version picker, Versions button on left (puzzle-piece icon), Microsoft login in launcher or in game, in-game mod menu / cosmetic menu entries |
| S4 | https://www.lunarclient.com/news/vanilla-launching-on-lunar-client | Versions tab on the left, Vanilla sub-tab, mod loader choice, Settings tab with mods folder, Launch button |
| S5 | https://www.lunarclient.com/news/how-to-launch-badlion-client-on-lunar-client-step-by-step-guide | Settings button bottom-left, settings search bar, version settings page (memory, resolution, game directory), add-ons tab, "Launch Game" button, Badlion tab |
| S6 | https://support.lunarclient.com/support/solutions/articles/60001498689-memory-related-launch-fail | Settings button at the top, "Allocated Memory" slider, reset button auto-detects recommended RAM, 1–4 GB guidance |
| S7 | https://support.lunarclient.com/solutions/how-to-fix-fps-issues-in-lunar-client | Settings tab memory allocation, allocations per total RAM |
| S8 | https://www.lunarclient.com/news/overhauling-minecraft-performance-boosts-and-custom-features | Gear icon → Allocated Memory slider, **Detect Recommended** button |
| S9 | https://support.lunarclient.com/solutions/how-to-link-your-discord-account | Gear icon bottom-left → **Account** tab in launcher settings, Linked Socials, Link/Unlink opens browser |
| S10 | http://lunarclient.com/news/how-to-get-lunar-client-support | Settings tab bottom-left → **Open Logs** button on right side; game folder for crash logs |
| S11 | https://www.lunarclient.com/news/launcher-insights-elevate-your-gaming-with-lunar-clients-mission-control | **Mission Control**: secondary launcher window, real-time game logs, search/filter logs, Open logs file, session info (username, Minecraft version, module), shortcut into Versions tab, close/relaunch from Mission Control; position setting (second monitor / background / never) |
| S12 | https://lunarclient.dev/deep-links/play + https://lunarclient.dev/deep-links/introduction | `lunarclient://play` deep link with `serverId`, `serverAddress`, `serverPort` (default 25565), `forceRecommendedVersion`; UTM params |
| S13 | https://lunarclient.com/news/how-do-you-login-to-lunar-client-with-a-microsoft-account | Guest home screen with Login with Microsoft Account vs continue as guest; top-right username/avatar → slide-out account pane → Add another Microsoft Account; in-game account list |
| S14 | https://support.lunarclient.com/support/solutions/articles/60001646811-how-to-create-a-lunar-client-profile | **Create Profile** wizard: Name, Description, Minecraft version + loader (Lunar/Vanilla, Fabric/Forge/Vanilla), optional Icon 128×128 and Background 515×232; profiles listed under "Modpacks" tab |
| S15 | https://support.lunarclient.com/solutions/uploading-launcher-logs | Top-left "Lunar Client" dropdown → Upload Logs, notification bottom-right |
| S16 | https://minecraft.pl/en/wiki/launchery/lunar-client | Supported versions 1.7.10, 1.8.9, 1.12.2, 1.16+ incl. 26.x; Fabric on modern, Forge on 1.8.9/1.12.2 profiles, profile/modpack launching |
| S17 | https://github.com/Inefficacy/Lunar-Launcher/blob/main/config-example.json | Third-party reference launcher config shape: `version`, `launch {mode,file,directory}`, `jre {mode,custom}`, `ram`, `arguments[]` with `%ram%`, `%classpath%`, `%version%`, `%assetindex%`, `%gamedir%` placeholders |
| S18 | Local installed files (read-only) | Lunar launcher v3 stores an Electron/web front-end at `%USERPROFILE%\.lunarclient\ui\<sha>\index.html` + `static\index.js` (4.5 MB) + `assets\`, logs under `.lunarclient\logs\launcher\*.log`; config layout in §3 |

### 2.2 Flow and state model

**First run [V S1, S13]:**
- Guest welcome page: *Login with Microsoft Account* or *Continue as guest*.
- A guest sees "Click to Login" top-right; it opens a slide-out account manager where accounts are
  added/managed/s switched. Microsoft sign-in happens in a Microsoft-owned window; the launcher
  stores the tokens returned.

**Home [V S1, S3]:**
- Left rail: Lunar Client menu (top-left) / brand, Home, Versions (puzzle-piece icon), Servers,
  and Settings (cog, bottom-left). The left rail is the primary navigation.
- Top-right: account avatar/username chip (opens account slide-out), notification bell with inbox.
- Center: selected version/profile card, big green **Launch** button with a dropdown arrow to
  change version quickly; a profile/launch-settings page reachable per version (memory, resolution,
  game directory, add-ons).
- Right: social pane (friends list, online state, message icon). Secondary windows for friends
  list and messaging; system tray app can open launcher sections directly. *(Social features are
  out of scope for ojbs v1.)*

**Versions / profiles [V S3, S4, S14, S16]:**
- Versions tab lists supported Minecraft versions (1.7.10 … 1.8.9 … 26.x), filterable by source
  tab (Lunar Client, Vanilla, Badlion, Modpacks per S1/S5/S14), sortable by popularity/newest/
  oldest, grid or list view, each with a feature slideshow.
- Selecting a version lets you pick a loader/add-on (OptiFine on 1.8.9-era, Fabric on 1.16+,
  Forge/Vanilla) and edit per-version settings: allocated memory, resolution, game directory,
  add-ons, mods folder.
- "Create Profile" wizard (S14): name, description, version + loader, optional icon/background;
  also "Import from Filesystem" for Modrinth/CurseForge/exported profiles. Profiles appear in
  the Modpacks tab. In-game, profiles (Default, Arena PvP, Hypixel Skyblock, UHC…) are per-profile
  config folders on disk (see §3) selected at launch; the launcher tracks the last used profile id
  in `settings\cache.json` (`profileSelectHistory`).

**Launch states [V S11, S17; A for exact labels]:** idle → preparing/downloading (assets, libraries,
Java) → launching JVM → running (Mission Control opens: live log stream, session details, close &
relaunch) → exited/crashed (error popup with Copy Info; logs accessible via Settings → Open Logs
or Mission Control). Exact progress wording is not public — treated as **[A]**.

**Servers / quickplay [V S1, S12]:**
- Servers tab: tiles of popular servers from ServerMappings, with player count, online status,
  description/socials popover; clicking a tile launches straight into the server.
- `lunarclient://play?serverId=…` or `?serverAddress=…&serverPort=…&forceRecommendedVersion=…`
  is handled by the running launcher (single-instance) and joins the server, switching to the
  recommended version if asked.

**Settings [V S2, S5, S6, S8, S9, S10]:**
- Gear icon bottom-left opens the settings page with a search box and left-hand category tabs
  (confirmed tabs: **Account**, **Badlion**; more exist but names are not all public).
- Known options: Allocated Memory slider (GB) with **Detect Recommended**/reset, notifications,
  hardware acceleration, animations/tooltips toggles, advanced mode, language (20+), Discord Rich
  Presence toggle (bottom-left icon), Use Badlion Services, Mission Control placement,
  Linked Socials (Account tab), **Open Logs** button on the right side.

**Cosmetics / wardrobe [V S3; A for launcher entry]:** Cosmetics, skin changer and wardrobe are
entries on the **in-game** Lunar main menu (bottom row: mod menu, cosmetic menu, skin changer,
Minecraft settings, language, realms). The launcher itself only carries cosmetics-ownership
visibility settings in `settings\launcher.json` (`cosmeticOwnershipVisibility`,
`incomingGiftPrivacy`) and store links; there is no launcher wardrobe panel. We do not replicate
cosmetics; the launcher's "wardrobe-equivalent" entry is the **Profile / Mods summary**.

**Logs [V S10, S11, S15]:** launcher logs under `%USERPROFILE%\.lunarclient\logs\launcher\`
(`main.log`, `auth.log`, `updater.log`, `window.log`, `gameipc.log`, `assetserver.log` observed
locally); game logs under `%USERPROFILE%\.lunarclient\profiles\1.8\logs\latest.log` + rolled
`*.log.gz` + `session-*.jsonl` (observed locally). Settings → Open Logs opens the log folder;
Mission Control streams the live log with search.

### 2.3 What ojbs adopts vs drops

| Lunar element | ojbs decision |
|---|---|
| Guest first-run page + account slide-out | Adopt: first-run card, top-right account chip → slide-out |
| Left nav rail (Home / Versions / Servers / Settings) | Adopt, add **Logs** (Mission Control lite) |
| Big Launch button + dropdown | Adopt (single version 1.8.9; dropdown lists installed versions) |
| Version selector with sources/loaders | Simplify: **Profiles** tab lists Lunar profiles + installed versions; 1.8.9 only executable for now |
| Per-version settings (memory/resolution/gameDir/add-ons) | Adopt as Settings → Game / JVM / Launcher tabs |
| Allocated Memory slider + Detect Recommended | Adopt (slider 512 MB … half physical RAM, step 256; Detect = clamp(total/2, 1024, 6144)) |
| Mission Control (live logs, session info, relaunch) | Adopt as in-window **Logs** tab + status strip; secondary window deferred |
| Server tiles + `lunarclient://play` | Simplify: Servers tab with editable list (`servers.json`), click = launch with `--server/--port`; custom URI scheme deferred |
| Friends/social, notifications inbox, cosmetics, Badlion, Modrinth, 20 languages | Drop for v1 |
| System tray | Defer (optional step 5, `Shell_NotifyIconW`) |
| Open Logs / Upload Logs | Open Logs folder + local log file; no upload |

---

## 3. Lunar config & profile schemas (real files on this machine)

All files below were read from `%USERPROFILE%\.lunarclient\` and `%APPDATA%\` only; nothing was
modified. Observed Lunar format version marker: `"version": 44`, `"coreVersion": 4`
(`settings\game\version` contains `44`).

### 3.1 Directory layout observed

```text
%USERPROFILE%\.lunarclient\
  settings\launcher.json                      launcher-wide settings (§3.2)
  settings\cache.json                         profile select history, terms, misc
  settings\game.lock                          empty lock file
  settings\game\                              "game settings" root
    profile_manager.json                      profile list (§3.3)
    accounts.json                             accounts (§3.7)
    global_options.json  features.json  internal.json  rewind.json
    main_menu_theme_manager.json  saved_skins.json  waypoints.json  statistics.json
    version  migrator-hash  metadata_fallback.json  jams.json
    mods\                                     (global mods folder)
    <Profile Name>\                           one dir per profile:
      general.json  controls.json  performance.json  mods.json        (§3.4)
      cosmetics.json  cosmetic-controls.json  staff_mods.json         (Default only)
      killsounds\  mods\<MOD_ID>.json + .monolithic-sha256  profanity_filter.txt  sound_settings.txt
  settings\game-backup\, game-backups\        Lunar backups
  logs\launcher\*.log                         launcher logs (main/auth/updater/window/gameipc/…)
  profiles\1.8\logs\latest.log, *.log.gz, session-*.jsonl, config.xml   game logs
  profiles\1.8\mods\                          game profile mods
  ui\<sha>\index.html + static\ + assets\     embedded web UI bundle
  jre\<zulu17 …>\                             bundled JRE
  shared\assets\  offline\  db\  jit\  launcher-cache\  mx-cache\  licenses\  sounds\  textures\
```

### 3.2 `settings\launcher.json` (820 bytes)

```json
{
  "settings": {
    "allocatedMemory": 3072,
    "language": "en_US",
    "afterLaunchAction": "HIDE",
    "advancedMode": false,
    "gameDirectory": "C:\\Users\\jpzan\\AppData\\Roaming\\.minecraft",
    "gameBranch": "master",
    "discordRichPresence": { "enabled": true, "hideWhenIdle": true },
    "computerStartup": "DOCKED",
    "gameProfile": "8b7ce1d4-f436-4629-80aa-44ece57249be",
    "cosmeticOwnershipVisibility": 1,
    "allowFriendRequests": true,
    "lastSeenVisibility": 1,
    "radio": { "playingVisibility": 1 },
    "socialsVisibility": 1,
    "defaultScreenshotUploadPrivacy": 2,
    "incomingGiftPrivacy": 1,
    "wrappedLeaderboardVisibility": 1
  },
  "trackingIds": { "ga4": "" },
  "__internal__": { "migrations": { "version": "3.8.9-ow" } },
  "migrationImportPending": [],
  "migrationImportSeeded": true
}
```

| Key | Type | Observed value / notes |
|---|---|---|
| `settings.allocatedMemory` | int (MB) | `3072`; already consumed as `-Xmx` by `profile.rs` |
| `settings.language` | string | `"en_US"` |
| `settings.afterLaunchAction` | enum string | `"HIDE"` (others assumed: minimize/keep/close) |
| `settings.advancedMode` | bool | `false` |
| `settings.gameDirectory` | string path | `C:\Users\jpzan\AppData\Roaming\.minecraft`; used by `profile.rs` |
| `settings.gameBranch` | string | `"master"` |
| `settings.discordRichPresence` | object | `{ enabled: bool, hideWhenIdle: bool }` |
| `settings.computerStartup` | enum string | `"DOCKED"` |
| `settings.gameProfile` | uuid string | selected profile id (not the profile name) |
| `settings.cosmeticOwnershipVisibility` | int | `1` |
| `settings.allowFriendRequests` | bool | `true` |
| `settings.lastSeenVisibility` | int | `1` |
| `settings.radio.playingVisibility` | int | `1` |
| `settings.socialsVisibility` | int | `1` |
| `settings.defaultScreenshotUploadPrivacy` | int | `2` |
| `settings.incomingGiftPrivacy` | int | `1` |
| `settings.wrappedLeaderboardVisibility` | int | `1` |
| `trackingIds.ga4` | string | `""` |
| `__internal__.migrations.version` | string | `"3.8.9-ow"` |
| `migrationImportPending` | array | `[]` |
| `migrationImportSeeded` | bool | `true` |

### 3.3 `settings\game\profile_manager.json` (439 bytes) — complete

```json
[
  {"name":"Default","displayName":"Default","default":true,"active":true,"iconName":"","server":""},
  {"name":"Arena PvP","displayName":"Arena PvP","default":false,"active":false,"iconName":"crossed-swords","server":""},
  {"name":"Hypixel Skyblock","displayName":"Hypixel Skyblock","default":false,"active":false,"iconName":"hypixel","server":""},
  {"name":"UHC","displayName":"UHC","default":false,"active":false,"iconName":"apple","server":""}
]
```

| Key | Type | Notes |
|---|---|---|
| (root) | **array** of objects | order = display order |
| `name` | string | folder name under `settings\game\`, e.g. `"Arena PvP"`, `"Default"` |
| `displayName` | string | shown name |
| `default` | bool | exactly one `true` (Default) |
| `active` | bool | exactly one `true` (currently Default) |
| `iconName` | string | `""`, `"crossed-swords"`, `"hypixel"`, `"apple"` — icon slug, not a path |
| `server` | string | `""` — optional server hint |

### 3.4 Per-profile files (observed across `Default`, `Arena PvP`, `Hypixel Skyblock`, `UHC`)

Files present per profile: `general.json`, `controls.json`, `performance.json`, `mods.json`
(Default also: `cosmetics.json`, `cosmetic-controls.json`, `staff_mods.json`, `mods/`,
`killsounds/`, `profanity_filter.txt`, `sound_settings.txt`). **All keys are optional**:
`Default` files carry `version`/`coreVersion` (44/4) while the other three profiles have no
version header and `performance.json` is `{}`; `general.json` in Hypixel Skyblock is `{}`.
Therefore parse every file as a tolerant map (`serde_json::Value`), never a strict struct.

#### `general.json`

| Key | Type | Seen values | Notes |
|---|---|---|---|
| `version` | int | `44` | Default only |
| `coreVersion` | int | `4` | Default only |
| `mainMenuMuted` | bool | `false` | |
| `pollingRateWarning` | bool | `false` | |
| `rawMouseInput` | bool | `true` | |
| `background` | bool | `false` | |
| `apolloButtonCommandWhitelist` | string[] | `["astralmc.cc /fc","astralmc.cc *"]` | |
| `renderEmoteParticles` | bool | `false` | also duplicated in `cosmetics.json` |
| `showHeadwearui` | bool | `false` | spelling as observed |
| `showBodywearui` | bool | `false` | |
| `achievements` | bool | `false` | Arena PvP / UHC |
| `showInF5` | bool | `false` | |
| `nametag` | bool | `true` | |
| `stackMessages` | bool | `true` | |
| `chatHeight` | bool | `true` | |
| `transparentBackground` | bool | `true` | Arena PvP only |
| `redString` | bool | `true` | |
| `variableZoom` | bool | `true` | UHC only |
| `clearGlass` | enum string | `"REGULAR"` | Arena PvP only |
| `backgroundColor` | object | `{"value":1543767044,"chroma":true}` | `value` = signed int32 (ARGB), `chroma` bool |

#### `controls.json`

| Key | Type | Seen values |
|---|---|---|
| `addWaypoint` | key string | `"KEY_NONE"` |
| `waypointsKeybind` | key string | `"KEY_NONE"` (Default) |
| `emoteWheelKeybind` | key string | `"KEY_G"` (Arena PvP / UHC) |
| `toggleChat` | key string | `"KEY_H"` |
| `toggleChatShift` | bool | `false` |
| `toggleChatControl` | bool | `false` |
| `toggleChatAlt` | bool | `false` |

#### `performance.json`

| Key | Type | Seen values |
|---|---|---|
| `version` | int | `44` |
| `coreVersion` | int | `4` |
| `hideEndportals` | enum string | `"Skyblock Only"` (UHC) |
| `lazyChunkLoading` | enum string | `"highest"` (UHC) |

(Values are stored as strings even for numbers in mod options; performance/enum options are
strings too.)

#### `mods.json`

Top-level object: `MOD_ID` → mod entry object. 100+ mods present on this machine (e.g. `FPS`,
`CPS`, `KEYSTROKES`, `COORDINATES`, `ARMORSTATUS`, `POTION_EFFECTS`, `WAYPOINTS`, `F3_DISPLAY`,
`ZOOM`, `FREELOOK`, `AUTO_TEXT_HOTKEY`, `PACK_DISPLAY`, `OVERLAY_MOD`, `MEDIA_PLAYER`, `WAILA`,
`HYPIXEL_STATS`…). Special top-level keys may appear at the end (`version`, `coreVersion`).

Mod entry keys (union of everything observed):

| Key | Type | Notes / example |
|---|---|---|
| `panelIndex` | int | 0..95; position in the in-game mod menu panel |
| `enabled` | bool | optional; absent means default |
| `seen` | bool | tutorial/"new" marker |
| `lastModified` | int (ms epoch) | e.g. `1797013060422` |
| `x`, `y` | number (float) | anchor offset, e.g. `51.679993`, `-0.099999905`, `0.5`, `-96.0` |
| `position` | enum string | `"topLeft"`, `"topRight"`, `"bottomRight"`, `"bottomLeft"`, `"middle_left"` seen |
| `options` | object | heterogeneous typed option map, see below |
| `<MOD>_<CHILD>` | object | child HUD/mod sub-entry, same shape: `{ "options": {…}, "enabled"?, "x"?, "y"?, "position"?, "excludedItems": [], "tabs": [], "lockedSlots": [], "bindings": {}, "actions": [], "individualConfigs": {"global":{},"emptyArms":{}}, "modules": […] }` |
| `actions` | array | `AUTO_TEXT_ACTIONS`: `[]` |
| `tabs` | array | `CHAT_TABS_CHILD.CHAT_TAB_CUSTOM.tabs[]` |
| `excludedItems` | array | `HYPIXEL_BEDWARS_UPGRADE_DISPLAY_CHILD.excludedItems` |
| `modules` | string[] | `F3_DISPLAY.modules` — ordered child ids |
| `addedDefaultModules` | bool | `F3_DISPLAY.addedDefaultModules: true` |

`options` value types observed:

| Shape | Example keys |
|---|---|
| bool | `background`, `textShadow`, `rightClick`, `showAxisLabels`, `showDirection`, `crosshairOutline`, `useLegacyStyle`, `skyblockOnly`, `coloredPotions`, `blockOverlay`, `itemDamage`, `armorDamage`, `hideUnbreakableDurability`, `clearGlass`, `coloredString`, `showDuration`, `showMediaControls`, `roundedCorners`, `resetEveryStart`, `autoGG`, `levelHead` |
| number (float) | `scale` (`1.09`, `1.05`, `0.78`) |
| string (number as text) | `flyBoostAmount: "8"`, `crosshairSize: "3.0"`, `crosshairGap: "2.0"`, `value: "3"`, `backgroundHeight: "18"`, `timeChangerTime: "-6000"`, `horizonYLevel: "0"`, `blockOutlineWidth: "1.17"`, `goldIngotScale: "2.5"` |
| enum / key text | `mode: "vertical"`, `zoomKeybind: "KEY_LMENU"`, `waypointsKeybind: "KEY_NONE"`, `toggleWaypoints: "KEY_RBRACKET"`, `addWaypoint: "KEY_NONE"`, `name: "Game Info"`, `elements: ["fps","minecraft_version","server_info"]` |
| colour object | `{"value": <signed int32 ARGB>, "chroma": bool}` — `backgroundColor`, `backgroundPressedColor`, `lineColor`, `labelColor`, `valueColor`, `blockOutlineColor`, `positionOneColor`, `positionTwoColor` |
| nested option object | `AUTO_TEXT_HOTKEY`: `{"1hotkey":{"value":"/f rally","1hotkey":{"value":"KEY_MOUSE5"}},"2hotkey":{…}}` |
| array | `elements: [...]`; `F3_DISPLAY` children carry `"name"`, `"labelColor"`, `"valueColor"`, `"elements"` in `options` |

#### `mods\<MOD_ID>.json` (per-mod override files, 30–1420 bytes each)

Same schema as a `mods.json` entry plus the file header keys:

```json
{"version":44,"coreVersion":4,"enabled":true,
 "options":{"scale":1.09,"textShadow":false,"background":false},
 "x":51.679993,"y":27.82,"position":"topLeft","seen":true,"panelIndex":2}
```

- Smallest files (30 bytes) are exactly `{"version":44,"coreVersion":4}` (no override).
- `mods\.monolithic-sha256` (313 bytes) is a hash manifest of the mods folder.
- Every key in `mods\<MOD>.json` is optional; `mods.json` holds the aggregated state and the
  per-mod files hold the same entries.

### 3.5 Other game-level files (brief)

| File | Schema observed |
|---|---|
| `global_options.json` | `{ "version": int, "coreVersion": int, "allowAnalyticsCollection": bool }` |
| `features.json`, `rewind.json` | `{ "version": int, "coreVersion": int }` |
| `internal.json` | `{ "version": int, "coreVersion": int, "lunarPlusColor": { "<int32 as string>": int } }` |
| `main_menu_theme_manager.json` | `{ "selected": string, "automatic": string }` (`""`, `"christmas"`) |
| `saved_skins.json` | map texture-URL → `{ "type": "slim"\|"classic", "name": string }` |
| `waypoints.json` | `{ version, coreVersion, totalDeaths:int, sortIndex:int, groups: { uuid: { id, addedAtMs, name, server:"mp:astralmc.cc", world, dimension:int (-999 wildcard), sortIndex, visible:bool, isDefault:bool, renderOptionsOverrideMembers:bool, renderConfig:{showBeam,showText,showDistance,highlightBlock,icon:"PI_MAP_PIN_SOLID"}, type:"death"\|… } }, waypoints: { "<server>": { "<world>": { "<uuid>": { id, name, addedAtMs, icon, location:{x,y,z f64}, dimension:int, isLegacyWaypoint:bool, groupId:uuid, isSkyBlockWaypoint:bool, skyBlockLocation:string, sortIndex:int, … } } } } }` |
| `statistics.json` | `{ "daily_stats": [ { "melee_accuracy":{successes,failures}, "hits_taken":{count}, "longest_combo":{record}, "wtap_accuracy":{successes,failures}, "lost_health":{value}, "recovered_health":{value}, "gapples_used":{count}, "potions_used":{count}, "hunger_replenished":{value}, "bow_accuracy":{}, "rod_accuracy":{successes,failures}, "eggs_and_snowballs_used":{}, "pearls_used":{count}, "total_pearl_distance":{}, "date":"YYYY-MM-DD" } ] }` |
| `settings\cache.json` | `{ profileSelectHistory: { lunar: [{time:ms, version:"1.8.9", module:"lunar", profileId:uuid}], modrinth:[], vanilla:[], user-modpack:[], curseforge:[], explore:[], badlion:[] }, __internal__:{migrations:{version}}, relaunchAfterUpdate:bool, relaunchHidden:bool, terms:{privacy:{updatedAt,hash,acceptedAt},terms:{…}}, owaeh:{hash:{sha1,sha256,md5}}, guestViewed:bool, posts:[string] }` |

### 3.6 `accounts.json` (structure only; tokens redacted)

```json
{
  "activeAccountLocalId": "<32 hex>",
  "accounts": {
    "<32 hex localId>": {
      "accessToken": "eyJraWQ…",                // Minecraft JWT (~1072 chars)
      "accessTokenExpiresAt": "2026-12-18T05:36:38.503Z",
      "eligibleForMigration": false,
      "hasMultipleProfiles": false,
      "legacy": false,
      "persistent": true,
      "localId": "<32 hex>",
      "refreshToken": "M.C502_B…",               // MS refresh token (~393 chars)
      "minecraftProfile": { "id": "<32 hex>", "name": "<player>" },
      "remoteId": "<xuid string>",
      "type": "Xbox",
      "username": "<account username>"
    }
  }
}
```

Two Xbox accounts present (`7acy`, `feelm`); `ojbs_accounts::lunar::LunarStore` already reads and
atomically writes this shape with `.ojbs.bak` backups — the GUI must go through `LunarStore`,
never hand-edit this file.

### 3.7 Parity notes for our model

1. Read Lunar data **tolerantly** (every key optional). Do not reject files lacking
   `version`/`coreVersion`.
2. Keep `mods.json` / `general.json` / `controls.json` / `performance.json` as
   `serde_json::Value` (round-trip preserves unknown keys) just like `accounts.json` handling.
3. Write only on explicit user action; before any write to Lunar files, copy to `.ojbs.bak`,
   write `.ojbs.tmp` + `sync_all`, rename over the original (`write_json_with_backup` pattern in
   `crates/ojbs-accounts/src/lunar.rs`). Setting a profile active in `profile_manager.json` means
   flipping `active`/`default` consistently across all entries.
4. Our own launcher settings live in `%APPDATA%\ojbs\launcher.json` (schema in §4.7); Lunar's
   `settings\launcher.json` is read-only for defaults (`allocatedMemory`, `gameDirectory`,
   `language`) unless the user enables "Mirror settings to Lunar".

---

## 4. ojbs launcher GUI design

Binary: `ojbs-launch-gui.exe` (new `[[bin]]` in `ojbs-launch`) plus `ojbs-launch gui` subcommand
alias. Existing `plan`/`launch` CLI stays untouched.

### 4.1 Visual language / theme

Dark, flat, slight blue cast matching the HUD palette (`ojbs/core`/hud default accent
`[78,150,255,240]`). 8 px spacing grid, DIPs scaled by `dpi/96`.

| Token | Hex / ARGB | Use |
|---|---|---|
| `bg` | `#0B0D12` (RGB 11,13,18) | window client background |
| `panel` | `#12151D` | sidebar, cards, drawer |
| `raised` | `#1A1E29` | input fields, list rows, buttons |
| `hover` | `#222838` | hovered rows/buttons |
| `border` | `#262B38` | 1 px card borders, separators |
| `accent` | `#4E96FF` | primary action (Play/Launch), active tab, slider fill, focus ring |
| `accentHover` | `#6AA8FF` | hover |
| `accentPressed` | `#3C7FE0` | pressed |
| `success` | `#3DDC97` | running, token valid, up-to-date |
| `warning` | `#F5A524` | token expiring soon, update available |
| `danger` | `#FF5C5C` | launch failed, expired account |
| `text` | `#FFFFFF` | primary text |
| `textDim` | `#A8B2C4` | labels, secondary |
| `textMuted` | `#6C7689` | disabled, hints |
| `logBg` | `#07090D` | log view background |
| `logFg` | `#C9D1E0` | log text |

Fonts: `CreateFontW` `"Segoe UI"` (regular 14 px / semibold 14 / bold 22 for headings, 12 for
captions), `"Consolas"` 13 px for log lines. Radius 8 px cards, 6 px buttons, 999 px pills.
No animations in slice 1 except a 33 ms pulse on indeterminate progress and hover transitions
(optional).

### 4.2 Window

- Default 1120×720 DIP, min 940×620 DIP; size persisted in `%APPDATA%\ojbs\launcher.json`.
- `WS_OVERLAPPEDWINDOW`; dark title bar via DWM; icon from embedded resource or default
  `IDI_APPLICATION` (`LoadIconW(None, IDI_APPLICATION)`).
- Single instance: named mutex `Local\ojbs-launcher-gui` at startup (`CreateMutexW`); if already
  exists, optionally forward args and exit. (Deferred to step 5.)

### 4.3 Wireframes (1120×720 DIP)

**Home**
```text
+------------------------------------------------------------------------------------+
| [ojbs]                                         ( bell )  ( [face] 7acy  v )       |  48px top bar
+---------------+--------------------------------------------------------------------+
|  Home         |                                                                    |
|  Profiles     |   +------------------------------------------------------------+   |
|  Servers      |   |  LAUNCHING                                                  |   |
|  Logs         |   |  Default · Minecraft 1.8.9 · Agent on                       |   |
|               |   |  Heap 3072 MB  ·  1280×720 windowed                          |   |
|               |   |  [        PLAY        ]   [ v 1.8.9        ]  [Settings]   |   |
|               |   +------------------------------------------------------------+   |
|               |                                                                    |
|               |   +----------------------------------------------------------------+|
|               |   | Status: Idle / Preparing assets 1240/2042  [====------]  62%   ||
|  - - - - - -  |   | Last log line: assets: 1240/2042 checked, 12 downloaded       ||
|  Settings     |   +----------------------------------------------------------------+|
|  ?  About     |                                                                    |
+---------------+--------------------------------------------------------------------+
```
- Play button states: **PLAY** (accent), **PREPARING…** + progress bar (disabled Play → Cancel),
  **RUNNING · 00:42** (Play replaced by **STOP** + secondary **Relaunch**), **PLAY AGAIN** after
  exit/failure. Dropdown chip next to Play lists installed version ids from
  `%APPDATA%\.minecraft\versions\*` (only `1.8.9` here) and repeats last error summary.
- Bottom of Home: collapsible "Recent log" strip (last 4 lines, monospace).

**Profiles**
```text
+---------------------------+--------------------------------------------------------+
| list (profile_manager)    |  Arena PvP                                  [Use] [★]  |
|  ● Default          active|  folder: settings\game\Arena PvP | icon: crossed-swords|
|    Arena PvP              |  Mods enabled: 21 / 40   (from mods.json + mods\*.json) |
|    Hypixel Skyblock       |  General: 9 keys · Controls: 5 bindings · Perf: {}     |
|    UHC                    |  +---------------------------------------------------+ |
|                           |  | FPS enabled  · CPS enabled · COORDINATES disabled | |
| [+ New from Default]      |  +---------------------------------------------------+ |
|                           |  Game version: 1.8.9 (only executable)                 |
+---------------------------+--------------------------------------------------------+
```
- Reads `profile_manager.json` and summarizes each profile's `general.json`, `controls.json`,
  `performance.json`, `mods.json`, `mods\*.json` read-only.
- `[Use]` sets our launcher's `profileName` (and optionally mirrors `active` to Lunar after a
  confirmation prompt; backup first). `[+ New from Default]` / Duplicate / Rename / Delete are
  step-5 stretch goals; delete always asks and backs up.

**Settings** (left sub-nav inside content: Game · JVM · Launcher · About)
```text
+------------------------------------------------------------------------------------+
| Game                                                                               |
|  Allocated memory             [========o---------------]  3072 MB   [Detect Recommended] |
|  Resolution                   Width [1280]  Height [ 720]   [x] Fullscreen          |
|  Game directory               [C:\Users\...\AppData\Roaming\.minecraft ] [Browse][Open] |
|  Version                      [1.8.9 v]                                             |
|  Assets directory             ( ) Default (.minecraft\assets) ( ) Lunar shared\assets |
|                                                                                    |
| JVM                                                                                |
|  Java executable              [ (auto)                               ] [Browse]    |
|  [x] Auto-install Mojang jre-legacy (Java 8) when missing                          |
|  Extra JVM arguments          (one per line, multi-line box)                       |
|  [x] Load ojbs agent           DLL [ ojbs_agent.dll           ] [Browse]           |
|  Agent options                [ hooks=chat\|payload\|send                                 ] |
|                                                                                    |
| Launcher                                                                           |
|  After launch                 ( ) Hide  ( ) Minimize  ( ) Keep open                |
|  [x] Check for updates on start   Channel [ stable v ]   [Check now]  status text |
|  [Open logs folder] [Open data folder] [Open .lunarclient folder]                  |
|  [ ] Mirror settings to Lunar launcher.json (writes with backup)                   |
|                                                                                    |
| About                                                                              |
|  ojbs-launch v0.1.0 · agent present/missing · JRE jre-legacy present/missing ·   |
|  Lunar dir found · accounts found: 2 · last update check: never                    |
+------------------------------------------------------------------------------------+
```

**Account slide-out** (right-side overlay panel 340 DIP, opened by clicking top-right chip)
```text
+---------------------------------------------+
| Accounts                               [x]  |
| [face] 7acy        Xbox · active     [Use]  |
|         token valid until 2026-12-18 05:36  |
| [face] feelm       Xbox               [Use]  |
|         token expires 2026-12-17 22:04 (!)  |
|         [Refresh token]                     |
| ------------------------------------------- |
| Offline name  [ Player            ] [Use]   |
| [Import from Lunar accounts.json]           |
| [Sign in with Microsoft]  (browser OAuth — later) |
+---------------------------------------------+
```

**Logs (Mission Control lite)**
```text
+------------------------------------------------------------------------------------+
| Session: 7acy · 1.8.9 · Default · pid 12345 · running 00:42        [Copy info] [Stop] |
| Filter [____________]                        [Open latest.log] [Open logs folder]  |
| +--------------------------------------------------------------------------------+ |
| | [14:22:01] [main/INFO]: Setting user: 7acy                                      | |
| | [14:22:02] [Client thread/INFO]: LWJGL Version: 2.9.4                           | |
| | ... multiline read-only EDIT, native scroll, Ctrl+C/Ctrl+A supported ...        | |
| +--------------------------------------------------------------------------------+ |
| launcher log: %APPDATA%\ojbs\logs\launcher-20261217-142201.log                      |
+------------------------------------------------------------------------------------+
```

**First run (no Lunar accounts and no offline name saved)**: Home Play card is replaced by a
welcome card: "No Microsoft account connected — Use offline name [Player] [Play offline], or
Import accounts from Lunar Client". Not a blocking page; the rest of the UI is visible.

### 4.4 Account flow

1. **Source of Lunar accounts**: `LunarStore::load(accounts_path(&default_lunar_dir()))`.
   List `store.accounts()` → username/`profile_name`, `type`, expiry via
   `refresh::account_expiry` or `access_token_expires_at`. Never display token material.
2. **Switch**: `store.set_active(query)?; store.save()?` (backs up `.ojbs.bak`; if
   `ojbs_accounts::lunar::running_pids` is non-empty show the existing "restart Lunar" note).
   Switching only flips Lunar's active marker; our launch always passes an explicit account.
3. **Refresh now**: `refresh::evaluate(&account, now, REFRESH_MARGIN_SECS, &mut |rt| auth::profile_from_refresh_token(rt))`
   → on `Refreshed(profile)`: `refresh::apply_profile(&mut store, &account, &profile)` then
   `store.save()`. Run on worker thread (network); emit log lines.
4. **Auto refresh before launch**: same logic as `main.rs::lunar_account()` — GUI always refreshes
   (equivalent to CLI without `--no-refresh`), `FailedStillValid` = warning banner + continue,
   `FailedExpired` = error card with "Use offline" / "Retry refresh".
5. **Import from Lunar** (if our store diverges): v1 just reads Lunar directly; no copy step
   needed. Later Microsoft OAuth (`ojbs-accounts` already implements device-code-free refresh
   flows; browser + `http://localhost:<port>/callback` loopback listener is the planned flow,
   stubbed behind an "Add Microsoft account" button).
6. **Offline fallback**: mode `offline`, name validated 1–16 chars; `Account::offline(name)`
   (uuid all-zero, token "0", user_type legacy). Stored in our `launcher.json`.
7. **Resolution order at launch** (mirrors `main.rs::resolve_account`): explicit offline mode →
   `Account::offline(name)`; `lunar` mode → active (or `lunar:<query>`) account with refresh;
   if Lunar file missing or empty → fall back to offline `Player` with a visible warning chip.

UI state: `Accounts { lunar: Vec<AccountRow>, active_id: Option<String>, offline_name: String,
mode: AccountMode, refreshing: Option<String>, last_error: Option<String> }`.

### 4.5 Profile / version model

```rust
// gui/config.rs (new, does not change existing files)
pub struct ProfileEntry { name, display_name, default, active, icon_name, server } // §3.3
pub struct ProfileSummary {           // read-only view for Profiles tab
    pub entry: ProfileEntry,
    pub has_general: bool, pub general_keys: usize,
    pub control_bindings: usize,
    pub performance_keys: usize,
    pub mods_enabled: usize, pub mods_total: usize,
    pub mod_overrides: usize,          // files in mods\*.json not just header
}
pub struct InstalledVersions(Vec<String>); // %APPDATA%\.minecraft\versions\* dirs containing <id>.json
```
- `profile_manager.json` parsed as `Vec<ProfileEntry>` tolerantly (unknown keys ignored on read,
  preserved via `serde_json::Value` on write).
- Version picker = installed versions under `.minecraft\versions`; `1.8.9` only on this machine.
  Lunar profile dirs are labelled by profile, not by MC version; our `LaunchRequest.version_id`
  stays `"1.8.9"` (configurable in Settings → Game → Version, validated by the manifest file
  existing).
- `profileName` in our config is passed only as metadata/log label for now; profile-specific
  game settings (mods/controls) are not consumed by the Rust client yet (ROADMAP M3 shared config).

### 4.6 Launch progress & log streaming

Existing `launch::build_plan(req, &mut log)` accepts `&mut dyn FnMut(&str)` and logs progress.
Worker thread:

```rust
enum Stage { Account, Libraries, Natives, Assets, Java, Plan, Spawn }
enum WorkerEvent {
    Stage(Stage),
    Log(String),                     // timestamped text for the log view + file
    Spawned { pid: u32, java: String },
    GameLine { stream: Stream, line: String }, // stdout/stderr of child
    Exited { code: Option<i32>, secs: f32 },
    Failed { stage: Stage, message: String },
}
```

- Channel: `std::sync::mpsc::channel::<WorkerEvent>()`; `Sender` cloned into worker, reader
  threads, and the `log` closure. Each send is followed by
  `PostMessageW(hwnd, WM_APP_WAKE, 0, 0)` (coalesced by Windows; UI drains `try_recv` in a loop).
- The `log` closure parses known prefixes to drive progress: `"libraries: N resolved, …"`,
  `"natives: …"`, `"assets: index … (N objects)"`, `"assets: done/total checked, d downloaded"`
  (determinate bar = done/total), `"java: …"` (sub-status: "Installing Java 8 (jre-legacy)…").
  Before the first numeric line the bar is indeterminate (timer-driven pulse).
- Spawn: new `spawn_with_pipes(plan)` (in `gui/worker.rs`): `Command::new(&plan.java).args(&plan.args).current_dir(&plan.cwd).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped()).creation_flags(CREATE_NO_WINDOW)`; append quickplay args (`--server <host> --port <port>`) to a cloned `plan.args` when joining from the Servers tab (`LaunchPlan.args` is `pub`); two reader threads `BufReader::new(pipe).lines()` send `GameLine`; tee every line into `%APPDATA%\ojbs\logs\game-YYYYMMDD-HHMMSS.log` and launcher log; a waiter polls `child.try_wait()` every 100 ms so the Stop button can `child.kill()`/`child.wait()`.
- Log caps: keep last 5,000 lines in the UI (`VecDeque<String>`), trim the read-only EDIT to
  1 MB (`EM_SETSEL` + `EM_REPLACESEL` or re-set text), file written unbounded with rotation by
  timestamp.
- Cancel/Stop: `Arc<AtomicBool> cancel`; checked in `log` closure (sets stage to "cancelling"),
  between stages, before spawn, and in the waiter loop. `build_plan` itself cannot be aborted
  mid-HTTP in v1 — document as limitation; a later `build_plan_cancellable` can take
  `&AtomicBool` in `download.rs`.

### 4.7 Settings fields → `LaunchRequest` + persistence

`%APPDATA%\ojbs\launcher.json`:

```json
{
  "version": 1,
  "profileName": "Default",
  "versionId": "1.8.9",
  "memoryMb": 3072,
  "resolution": { "width": 1280, "height": 720, "fullscreen": false, "apply": true },
  "gameDir": "",
  "assetsMode": "default",
  "account": { "mode": "lunar", "query": "", "offlineName": "Player" },
  "java": { "path": "", "autoDownload": true, "extraArgs": [],
            "agentEnabled": true, "agentDll": "", "agentOptions": "hooks=chat|payload|send" },
  "afterLaunch": "hide",
  "autoUpdate": true,
  "updateChannel": "stable",
  "mirrorToLunar": false,
  "window": { "width": 1120, "height": 720 }
}
```

| GUI control | Field | `LaunchRequest` mapping | Default source |
|---|---|---|---|
| Allocated memory slider (512…half RAM, step 256) + Detect Recommended | `memoryMb` | `xmx = "{memoryMb}M"` | Lunar `launcher.json` `allocatedMemory` (3072) → own file → 2048 |
| Resolution width / height (edit, 0 = game default), Fullscreen checkbox | `resolution.*` | `width/height/fullscreen` (0 → `None`) | 0/0/false (Lunar 1.8.9 uses in-game options) |
| Game directory + Browse + Open | `gameDir` | `game_dir` (empty → `%APPDATA%\.minecraft`) | Lunar `gameDirectory` → default `.minecraft` |
| Version | `versionId` | `version_id` | `1.8.9` |
| Assets: Default / Lunar shared / custom | `assetsMode` | `assets_dir` (Lunar → `%USERPROFILE%\.lunarclient\shared\assets` if complete else `None`) | default |
| Java executable + Browse | `java.path` | `java` (empty → `None`) | auto |
| Auto-install Java 8 | `java.autoDownload` | `auto_download_java` | true |
| Extra JVM args (one per line) | `java.extraArgs` | `extra_jvm_args` (trim, drop empties) | `[]` |
| Load agent + DLL + options | `java.agentEnabled/agentDll/agentOptions` | `agent_path` (default: `ojbs_agent.dll` next to exe if present), `agent_options` | enabled if DLL found |
| After launch | `afterLaunch` | UI action only: on `Spawned`, Hide (`SW_HIDE`/`ShowWindow(SW_MINIMIZE)`), Minimize, or keep | `"hide"` (Lunar `afterLaunchAction: "HIDE"`) |
| Auto check updates / channel / Check now | `autoUpdate`, `updateChannel` | none (update module) | true / stable |
| Mirror to Lunar | `mirrorToLunar` | on save, writes `allocatedMemory`/`gameDirectory` into Lunar `launcher.json` with `.ojbs.bak` | false |

`mc_root` stays `%APPDATA%\.minecraft` (no setting in v1; advanced JVM arg not needed). `Account`
resolved as §4.4. `xmx` format matches `profile.rs::xmx()`.

### 4.8 Update / status area

- `gui/update.rs`: `check_for_update(current_version, channel, manifest_url) -> Result<UpdateInfo>`
  where manifest is a small JSON (`{ "channel": "stable", "version": "0.2.0", "url": "https://…/ojbs-launch-gui.exe", "sha256": "…", "notes": "…" }`). URL from env `OJBS_UPDATE_URL` or
  constant `UPDATE_MANIFEST_URL` (FILL at release time). Uses `ureq` with a 5 s timeout on the
  worker thread; compare dotted semver; show `Up to date` / `Update 0.2.0 available [Download]`.
- v1 skeleton: check + status text only; **Download** saves to `%APPDATA%\ojbs\updates\<file>.part`,
  verifies sha256 if present, then a `[Install on exit]` flag replaces the exe on next start via a
  `.bat`/rename dance (step 5, optional). No update server exists yet: `FILL: UPDATE_MANIFEST_URL`.
- Status strip also shows: Lunar dir found/missing, account count, JRE `jre-legacy` installed or
  will download (~143 MB), agent DLL found/missing.

### 4.9 UI state machine

```text
                 +--------------------------------------------------------------+
                 v                                                              |
  [Boot] --> [Idle] --Play--> [Preparing(Account)] --> [Preparing(Libraries)]   |
               ^  ^                 |                          |                |
               |  |                 v                          v                |
               |  |           [Preparing(Natives)] --> [Preparing(Assets)]      |
               |  |                                            |                |
               |  |                                            v                |
               |  |                                     [Preparing(Java)]       |
               |  |                                            |                |
               |  |                                            v                |
               |  |                                     [Preparing(Plan)]       |
               |  |                                            |                |
               |  |                                        [Launching]           |
               |  |                                            |                |
               |  |                                            v                |
               |  |                                        [Running] --Stop-> [Exiting]
               |  |                                            |                |
               |  |                                         (exit)              |
               |  |                                            v                |
               |  +-------- Play again -------- [Exited] <-----+                |
               |                                 |                               |
               |                                 +----(non-zero or spawn fail)--> [Failed] --Retry--+
               +--------------------------------- Cancel ---------------------------------------+
```
- `Screen` (Home, Profiles, Servers, Logs, Settings) is orthogonal to `LaunchState`; navigation
  stays enabled while preparing/running; Play is disabled unless `LaunchState == Idle | Exited | Failed`.
- `Preparing` keeps `Stage` + `progress: Option<(u64,u64)>` + `started: Instant`.
- `Failed { stage, message, detail_tail: Vec<String> }` shows an inline error card on Home:
  message, `[Copy info]` (builds the classic block: ojbs version, stage, OS, version id, profile,
  heap, error text, last 15 log lines — clipboard via `OpenClipboard/GlobalAlloc/SetClipboardData`),
  `[Open logs]`, `[Retry]`.
- On `Exited` non-zero: state `Exited` with warning styling + `[Play again]`; zero exit = neutral
  "Game closed (12:34)".
- Hover/press/focus are per-widget fields in `App::ui` (hit-test rectangles computed each paint
  or cached on layout).

### 4.10 Threading model

| Thread | Owns | Talks via |
|---|---|---|
| UI thread | `HWND`, `App` (render, widgets, state), child `EDIT` controls, timers (`SetTimer` id 1 = 33 ms while busy, id 2 = 1000 ms for elapsed clock) | `WM_APP_WAKE` (drains worker channel), `WM_COMMAND` (edits), mouse/kb messages |
| Launcher worker (one at a time) | `LaunchRequest` assembly, `build_plan`, child process, reader threads, log file | `Sender<WorkerEvent>` + `PostMessageW(hwnd, WM_APP_WAKE, 0, 0)`; `Arc<AtomicBool>` cancel |
| Reader threads (2 per game run) | stdout / stderr pipes | same channel |
| Account refresh (short-lived worker) | refresh flow + `LunarStore` save | same channel (`Log`, `AccountsChanged`) |

No shared mutable state across threads except `AtomicBool` cancel and the channel. `App` is a
`Box<App>` stored in `GWLP_USERDATA` (`SetWindowLongPtrW(hwnd, GWLP_USERDATA, ptr)`) or the
`static APP: AtomicPtr<App>` pattern from `ojbs-hud/src/platform.rs` (single UI thread). Handle
`WM_DESTROY`: set cancel, join worker (bounded wait; kill child if running?), close channel,
`PostQuitMessage(0)`, drop `App`.

---

## 5. Implementation plan (pure Win32 via `windows 0.58`)

### 5.1 New/changed files

| File | Contents |
|---|---|
| `crates/ojbs-launch/Cargo.toml` (edit) | add `[[bin]] name = "ojbs-launch-gui" path = "src/bin/ojbs-launch-gui.rs"`; add `[target.'cfg(windows)'.dependencies] windows = { version = "0.58", features = ["Win32_Foundation","Win32_UI_WindowsAndMessaging","Win32_UI_Controls","Win32_UI_Shell","Win32_UI_HiDpi","Win32_UI_Input_KeyboardAndMouse","Win32_Graphics_Gdi","Win32_Graphics_Dwm","Win32_System_LibraryLoader","Win32_System_Threading","Win32_System_SystemInformation","Win32_System_DataExchange","Win32_System_Com"] }` |
| `src/bin/ojbs-launch-gui.rs` | `#![cfg_attr(windows, windows_subsystem = "windows")]` + `ojbs_launch::gui::run()`; on error show `MessageBoxW` |
| `src/gui/mod.rs` | `pub fn run() -> Result<(), String>`; module wiring; CLI hook `ojbs-launch gui` |
| `src/gui/theme.rs` | palette, metrics, `scale(dpi)`, colour constants (RGB→COLORREF macro `rgb(r,g,b) = r | g<<8 | b<<16`) |
| `src/gui/win32.rs` | DPI awareness, window class, `CreateWindowExW`, message loop, `WM_APP_WAKE`, DWM dark title bar, clipboard, `ShellExecuteW("open", path)`, folder picker (`SHBrowseForFolderW` + `BROWSEINFOW` callback or `IFileOpenDialog`), single-instance mutex (step 5) |
| `src/gui/render.rs` | `Canvas { mem_dc, bitmap, old, bits, w, h }` (lift from `ojbs-hud/src/platform.rs` DIB code); GDI primitives: `fill_rect`, `fill_round_rect`, `stroke_round_rect`, `draw_text(DT_*)`, `draw_scrollbar`; font cache (`HFONT` per role/size) |
| `src/gui/widgets.rs` | `Ui` hit-region registry rebuilt per paint pass: button, toggle, slider (drag with `SetCapture`), segmented tabs, list row (hover/selected/scroll), chip, dropdown, progress bar, edit-host rects; keyboard focus ring; cursor via `WM_SETCURSOR`/`SetCursor(LoadCursorW(IDC_HAND/IDC_ARROW/IDC_IBEAM))` |
| `src/gui/app.rs` | `App` struct, `Screen`, `LaunchState`, `WorkerEvent` handling, layout constants, actions (`Play`, `Cancel`, `Stop`, `UseAccount`, …), timers |
| `src/gui/config.rs` | `GuiConfig` (serde, `%APPDATA%\ojbs\launcher.json`), read Lunar `launcher.json` defaults, `ProfileEntry`/`ProfileSummary` readers (§3.3–3.4), atomic save helper |
| `src/gui/accounts.rs` | Lunar account list/switch/refresh/import wrappers around `ojbs_accounts::lunar` + `ojbs_launch::refresh`; offline mode |
| `src/gui/worker.rs` | `spawn_launch(hwnd, request, cancel, tx)`, `build_plan` log parsing, `spawn_with_pipes` (`CREATE_NO_WINDOW`), reader/waiter threads, log file tee, `WorkerEvent` |
| `src/gui/update.rs` | update manifest fetch/compare + status (skeleton) |
| `src/gui/screens/{home,profiles,servers,logs,settings,accounts_drawer}.rs` (optional split) | per-screen `fn draw(&mut Ui, &mut App)` + `fn on_action(...)` |
| `src/lib.rs` (edit) | `#[cfg(windows)] pub mod gui;` |
| `src/main.rs` (edit) | optional `gui` subcommand → `ojbs_launch::gui::run()` |

Reuse verbatim: `ojbs_accounts::lunar::{LunarStore, accounts_path, default_lunar_dir}`,
`ojbs_launch::refresh`, `ojbs_launch::launch::{LaunchRequest, LaunchPlan, build_plan, Account}`,
`ojbs_launch::profile`. No changes to those files are required for the first slice except
optional new helper `launch::spawn_piped` (can live in `gui/worker.rs` instead).

### 5.2 Win32 APIs / messages per concern

| Concern | APIs / messages |
|---|---|
| Window | `SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2)`, `GetModuleHandleW(None)`, `RegisterClassW(WNDCLASSW{ lpfnWndProc, hCursor: LoadCursorW(None, IDC_ARROW), hbrBackground: CreateSolidBrush(bg), lpszClassName })`, `CreateWindowExW(0, class, "ojbs", WS_OVERLAPPEDWINDOW, UseDefault, …, hInstance, null)`, `AdjustWindowRectExForDpi` or `AdjustWindowRect`, `ShowWindow(SW_SHOW)`, `UpdateWindow`; `WM_SIZE` (relayout), `WM_PAINT` (`BeginPaint`, `BitBlt` from DIB, `EndPaint`), `WM_ERASEBKGND` → return 1, `WM_GETMINMAXINFO` (min size scaled by DPI), `WM_DPICHANGED` (resize to suggested rect, rebuild fonts), `WM_DESTROY`, `WM_CLOSE` (confirm if game running), `DefWindowProcW` |
| Input | `WM_MOUSEMOVE` (hover regions), `WM_LBUTTONDOWN/UP` (click, slider drag), `WM_MOUSEWHEEL` (list/log scroll), `WM_SETCURSOR`, `WM_KEYDOWN` (Esc closes drawer, Ctrl+Enter launches, Tab focus), `WM_CHAR` unused (edits are child HWNDs) |
| Timers / worker wake | `SetTimer(hwnd, 1, 33, None)` while busy, `KillTimer`; `WM_TIMER`; `PostMessageW(hwnd, WM_APP+1, 0, 0)`; `WM_APP` = `0x8000` |
| Child edits | `CreateWindowExW(WS_EX_CLIENTEDGE? or 0, w!("EDIT"), …)` with `WS_CHILD | WS_VISIBLE | WS_TABSTOP | ES_AUTOHSCROLL` (single-line) or `ES_MULTILINE | ES_READONLY | ES_AUTOVSCROLL | WS_VSCROLL | ES_NOHIDESEL` (log view); `SetWindowLongPtrW`/subclass for dark colours; `WM_CTLCOLOREDIT` / `WM_CTLCOLORSTATIC` → `SetTextColor`, `SetBkColor`, return `HBRUSH` from `CreateSolidBrush(logBg/raised)`; `WM_COMMAND` `EN_CHANGE`/`EN_KILLFOCUS`; `EM_SETLIMITTEXT`, `EM_SETSEL`, `EM_REPLACESEL`, `WM_SETFONT` (`CreateFontW`), `ShowWindow`/`EnableWindow`/`SetWindowPos` to move with layout; `SetFocus` |
| Rendering | `CreateCompatibleDC(None)` + `CreateDIBSection(… biHeight: -h, 32bpp BI_RGB)` (recreate on `WM_SIZE`), `SelectObject`, `CreateSolidBrush`, `FillRect`, `RoundRect`/`CreateRoundRectRgn`+`FillRgn`, `CreatePen`/`LineTo`/`MoveToEx`, `SetBkMode(TRANSPARENT)`, `SetTextColor`, `DrawTextW(DT_LEFT|DT_VCENTER|DT_SINGLELINE|DT_END_ELLIPSIS)`, `CreateFontW(-px, …, "Segoe UI"/"Consolas")`, `BitBlt` to `BeginPaint` HDC |
| Theme | `DwmSetWindowAttribute(DWMWA_USE_IMMERSIVE_DARK_MODE=20, &BOOL(1), 4)`, `DWMWA_CAPTION_COLOR=35` (`COLORREF(0x00120D0B)` BGR), `DWMWA_BORDER_COLOR=34` (Win11 only, ignore failure) |
| System info | `GlobalMemoryStatusEx` (`MEMORYSTATUSEX { dwLength }`) → `ullTotalPhys`, `ullAvailPhys` for RAM slider max and Detect Recommended; `GetSystemMetrics(SM_CXSCREEN/SM_CYSCREEN)` |
| Files | `ShellExecuteW(hwnd, "open", path, None, None, SW_SHOWNORMAL)` opens folders/logs/URLs; `SHBrowseForFolderW` + `SHGetPathFromIDListW` (`Win32_UI_Shell`) for folder pick; plain `std::fs` for read/write; `%APPDATA%` via `env::var("APPDATA")` |
| Clipboard | `OpenClipboard(hwnd)`, `EmptyClipboard`, `GlobalAlloc(GMEM_MOVEABLE, bytes)`, `GlobalLock`/copy/`GlobalUnlock`, `SetClipboardData(CF_UNICODETEXT=13, handle)`, `CloseClipboard` |
| Process | `std::process::Command` + `std::os::windows::process::CommandExt::creation_flags(CREATE_NO_WINDOW = 0x0800_0000)`, `Child::try_wait/kill/wait` |
| Tray (step 5, optional) | `Shell_NotifyIconW(NIM_ADD, NOTIFYICONDATAW{…})`, `WM_APP+2` callback, `TrackPopupMenu`, `DestroyIcon`; icon via `LoadIconW`/`CreateIcon` |

### 5.3 DPI / layout rules

- Call `SetProcessDpiAwarenessContext(PER_MONITOR_AWARE_V2)` before any window (exact call used in
  `ojbs-hud/src/platform.rs:607`); on failure ignore and continue DPI-unaware.
- `dpi = GetDpiForWindow(hwnd).max(96) as f32 / 96.0`; all metrics in `theme.rs` multiplied by
  `dpi`; fonts recreated on `WM_DPICHANGED`; `WM_GETMINMAXINFO` uses scaled minimum.
- Window placement persisted in physical pixels? Store DIPs (`width/dpi`) and restore scaled to
  the monitor of the primary work area.
- Layout: top bar 48 DIP; rail 200 DIP; content padded 24 DIP; card padding 16 DIP; row height
  36 DIP; control height 32 DIP.

### 5.4 Ordered steps (≈3–5 days)

**Day 1 — Window + paint skeleton**
1. Add `windows 0.58` features + `ojbs-launch-gui` bin to `Cargo.toml`; verify
   `cargo build --offline -p ojbs-launch` (no lock changes expected).
2. `gui/theme.rs`, `gui/render.rs` (DIB + GDI helpers, font cache), `gui/win32.rs` (register
   class, create window, message loop, dark titlebar, `WM_SIZE`/`WM_PAINT`/`WM_DPICHANGED`).
3. `gui/app.rs` with `Screen`/`LaunchState` enums and static layout: top bar, left rail
   (Home/Profiles/Servers/Logs + Settings bottom), placeholder content card. 33 ms timer off.
4. Acceptance: window opens 1120×720, black-client no flicker (double buffer), rail tabs switch,
   hover highlights, crisp at 100/125/150/200% DPI, `cargo build --offline` clean with no new
   crates in `Cargo.lock`.

**Day 2 — Widgets, Home, Settings, config persistence**
5. `gui/widgets.rs`: button (primary/secondary/disabled), toggle, slider (drag), segmented tabs,
   list rows, chips, progress bar, dropdown-lite, scroll container; hit regions.
6. Child `EDIT` plumbing: create/move/style/font/colour, `EN_CHANGE` → `App::edits`, focus ring;
   multiline read-only log `EDIT` (dark).
7. `gui/config.rs`: `GuiConfig` load/save `%APPDATA%\ojbs\launcher.json`, defaults from Lunar
   `settings\launcher.json` via `ojbs_launch::profile::load`; Lunar dir discovery.
8. Home screen (account chip, profile card, Play button, status strip) + Settings → Game/JVM/
   Launcher/About panels bound to `GuiConfig`; memory slider max from `GlobalMemoryStatusEx`,
   Detect Recommended.
9. Acceptance: edits persist across restart; defaults equal Lunar's 3072 MB + gameDirectory when
   no own config exists; no writes to `.lunarclient` files yet.

**Day 3 — Launch worker, progress, logs, account resolution**
10. `gui/worker.rs`: assemble `LaunchRequest` from `GuiConfig`; resolve account with refresh
    (port `main.rs::lunar_account` logic; emit `Log` events); call `build_plan` with log callback
    → `Stage`/`Log`/progress parse; `spawn_with_pipes`; stdout/stderr reader threads; waiter
    thread; cancel flag.
11. Wire `Play` → `Preparing` → `Launching` → `Running(pid)` → `Exited`/`Failed`; progress bar
    (indeterminate pulse vs determinate), elapsed clock timer, Stop (kill), Play again.
12. Logs tab: populate from events, filter box (case-insensitive substring, re-render EDIT text on
    change), Copy info, Open logs folder; write `%APPDATA%\ojbs\logs\launcher-*.log` and
    `game-*.log`.
13. Acceptance: real smoke `launch` through the GUI on this machine: shows asset check lines,
    starts `jre-legacy` java, streams Minecraft log, Running state with elapsed time, Stop kills,
    clean exit shows Exited; a forced bad game dir shows Failed card with Copy info.

**Day 4 — Accounts drawer, Profiles tab, Servers tab**
14. `gui/accounts.rs` + account slide-out: list Lunar accounts (redacted), Use (`set_active` +
    save with backup), Refresh now (worker), offline name, Import info; top-right chip shows
    active account/offline; token-expiry warning chip.
15. Profiles tab: read `profile_manager.json` + summaries; Use profile; show mod enabled counts;
    read-only detail card. Installed versions scan; version dropdown next to Play.
16. Servers tab: `%APPDATA%\ojbs\servers.json` default rows (e.g. Hypixel `mc.hypixel.net`,
    `astralmc.cc`), add/remove, click = launch with quickplay args appended to `plan.args`.
17. Acceptance: switch account changes Play's account; expiry warning appears; profiles list shows
    4 Lunar profiles with counts; server click launches with `--server`.

**Day 5 — Errors/polish, update skeleton, QA**
18. Failed-state polish (stage names, retry, copy), close-while-running confirmation, window
    size persistence, keyboard shortcuts (Ctrl+Enter play, Ctrl+L logs, Esc closes drawer),
    after-launch action (hide/minimize/keep), single-instance mutex, first-run welcome card.
19. `gui/update.rs`: manifest check (env/const URL), status line, "up to date / available";
    download/install deferred behind feature flag.
20. Tests: unit tests for config defaults/round-trip, profile summary parsing against fixture
    JSON (copies of observed shapes, no live tokens), log-line progress parser, update semver
    compare; run `cargo test --offline -p ojbs-launch`; manual DPI + smoke run.
21. Optional if time: tray icon (`Shell_NotifyIconW`), double-click log line copy, dark scrollbar
    polish.

### 5.5 Verification checklist

- `cargo build --offline` (workspace) clean, `Cargo.lock` only gains the `ojbs-launch-gui` bin
  target (no new packages).
- `cargo test --offline -p ojbs-launch` passes existing 29 tests + new ones.
- CLI unchanged: `ojbs-launch plan --account lunar` still prints the same output.
- GUI manual: 100% / 150% DPI, minimize/restore, resize to min, long paths in edits (ellipsis),
  Lunar dir absent (graceful), Lunar accounts file empty (offline fallback), missing agent DLL
  (toggle disabled + note), Java missing (auto-install path logs), network failure during asset
  check (Failed card, Retry).

### 5.6 Risks & mitigations

| Risk | Impact | Mitigation |
|---|---|---|
| `windows 0.58` feature names/signatures differ slightly from memory | compile churn | features verified in cached `Cargo.toml` (§1.4); copy call patterns from `ojbs-hud/src/platform.rs`; add features one compile at a time |
| `build_plan` blocks and is not cancellable mid-download | Cancel feels laggy during slow downloads | Cancel flag checked between stages and before spawn; button label "Cancelling…"; later add cancellable download callback |
| Game log volume (Minecraft 1.8.9 can spam) | UI slow if EDIT grows unbounded | ring-buffer `VecDeque` 5k lines + cap EDIT text at 1 MB / 2k lines, batch `try_recv` per `WM_APP_WAKE` |
| GDI text clipping / DPI rounding | ugly layout on scaled displays | DIP helper `px(v) = (v * dpi).round() as i32`; measure with `DrawTextW(DT_CALCRECT)`; test 125/150% |
| Child `EDIT` dark theming flashes white | visual glitch | handle `WM_CTLCOLOREDIT`/`WM_CTLCOLORSTATIC` in main wndproc (child sends to parent) and return brush; set colours before `ShowWindow` |
| Refresh token rotation on real accounts | could invalidate tokens if buggy | reuse `refresh::evaluate/apply_profile` + `LunarStore::save` exactly as `main.rs` (backup kept); refresh only on explicit click or launch; never log token fields |
| `LunarStore::save` while Lunar Client running | Lunar overwrites later / warns | show existing `running_pids` note after switching; never write accounts.json unless user clicked Use/Refresh |
| `lunarclient://` scheme registration / single instance | scope creep | out of v1; single-instance mutex only (step 5) |
| Update manifest URL doesn't exist yet | dead button | env override `OJBS_UPDATE_URL` + "Update check not configured" status; FILL constant at release |

---

## 6. Open fills

- `FILL: UPDATE_MANIFEST_URL` — release-time constant in `gui/update.rs` (plus sha256 per artifact).
- `FILL: brand name / icon` — `ojbs` placeholders per README rename note; window title uses
  `concat!("ojbs launcher ", env!("CARGO_PKG_VERSION"))` and a single `BRAND` const.
- `FILL: Microsoft OAuth client id + redirect` — deferred feature; `ojbs-accounts` already has
  refresh flow; browser OAuth loopback listener not implemented.

---

## 7. Sources

1. https://www.lunarclient.com/news/the-new-launcher-is-here
2. https://www.lunarclient.com/news/how-to-use-the-new-lunar-client-launcher
3. https://www.lunarclient.com/news/getting-started-with-lunar-client
4. https://www.lunarclient.com/news/vanilla-launching-on-lunar-client
5. https://www.lunarclient.com/news/how-to-launch-badlion-client-on-lunar-client-step-by-step-guide
6. https://www.lunarclient.com/news/overhauling-minecraft-performance-boosts-and-custom-features
7. https://www.lunarclient.com/news/how-do-you-login-to-lunar-client-with-a-microsoft-account
8. https://www.lunarclient.com/news/launcher-insights-elevate-your-gaming-with-lunar-clients-mission-control
9. https://support.lunarclient.com/support/solutions/articles/60001498689-memory-related-launch-fail
10. https://support.lunarclient.com/solutions/how-to-fix-fps-issues-in-lunar-client
11. https://support.lunarclient.com/solutions/how-to-link-your-discord-account
12. https://support.lunarclient.com/solutions/uploading-launcher-logs
13. https://support.lunarclient.com/support/solutions/articles/60001646811-how-to-create-a-lunar-client-profile
14. http://lunarclient.com/news/how-to-get-lunar-client-support
15. https://lunarclient.dev/deep-links/introduction
16. https://lunarclient.dev/deep-links/play
17. https://github.com/Inefficacy/Lunar-Launcher/blob/main/config-example.json
18. https://minecraft.pl/en/wiki/launchery/lunar-client
19. Local read-only inspection: `%USERPROFILE%\.lunarclient\settings\launcher.json`,
    `settings\game\*` (profile schemas), `logs\launcher\*`, `profiles\1.8\logs\*`,
    `settings\cache.json`; `%USERPROFILE%\.cargo\registry\*`; workspace `Cargo.lock`.
