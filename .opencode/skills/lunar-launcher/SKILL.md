---
name: lunar-launcher
description: Reverse engineer or extend Lunar's launcher and our Win32 launcher (ojbs-launch) - app.asar extraction, Electron routes and IPC, design tokens, the 71-feature parity matrix and Rust GUI framework choices. Use when working on launcher UI, Lunar launcher internals, launcher assets or launcher parity.
---

# Lunar launcher

Two launchers: Lunar's Electron app (the reference) and ours, a native Win32 + GDI GUI in
`crates/ojbs-launch/src/gui/`. "1:1" means Lunar's screens and behaviour, not Electron.

## Lunar launcher source (reference)

- Installed bundle: `C:\Users\jpzan\AppData\Local\Programs\Lunar Client\resources\app.asar`
  (24,127,994 B; launcher `3.8.9-ow`; Electron 44.10.1, React 19, Panda CSS, Framer Motion,
  zag-js, Slate).
- The asar is **not stock**: a 16-byte pickle header (`04 00 00 00` then three non-length
  words) precedes the JSON. JSON starts at byte 16 (288,245 B long), file data at 288,264
  (`0x46608`, 4-byte aligned). `npx asar extract` mis-parses it - walk the header manually and
  check an extracted file's SHA-256 against its `integrity.hash`. Result: 1,066 files under
  `dist/` (renderer), `dist-electron/` (main + preload), `node_modules/`, `build/`.
- Windows: `main.html` 1300x750 frameless, `satellite.html` 1200x700 (friends/chat),
  `mission-control.html` 1300x750 (logs/notes), `updater.html` 300x400,
  `embedded-browser.html` 565x445, `embedded-checkout.html`, `visualise-resolution.html`.
- Renderer IPC: `contextIsolation: true`; preload exposes `window.lunar` with 30 namespaces,
  each method `ipcRenderer.invoke('<ns>:<method>', payload)` - **434 channels**. Largest:
  profiles 111, modrinth 33, auth 30, profile-share 30, misc 28, conversation 27,
  curseforge 22. Every channel has request/response validators in the main process.
- Routes: launchpad `/`, explore, versions (per-version tabs content/worlds/datapacks/
  servers/options/files/gallery), servers, skin-changer, screenshots, speedrunning, guest.
  Settings is a modal, not a route. The main process owns the route; the renderer calls
  `window.lunar.misc.switchRoute({route, initiator})`.
- The launcher's fonts (DM Sans, Panton, Roboto Mono) live only in the asar.
  `crates/ojbs-launch/assets/lunar-ui/` (657 files) comes from `lunar.jar` (in-game assets),
  not from the launcher.
- The bundle was read statically; nothing was executed. Quote pixel values only where the
  bundle states them, otherwise mark `[INFERRED]`.
- Full screen-by-screen RE: `research/124-lunar-launcher-ui-re.md`.
- Installed versions (Dec 2026): launcher `3.8.9.21618` (build `21618`, commit
  `40815c1c...`, branch `master`, channel `latest-ow`); game `2.23.41-2651` installed
  while `2.23.42-2651` is published. The launcher line is current (`research/144`).
- Recent launcher features worth parity: 3.8.7 Profile Sharing, 3.8.8 favourite
  profiles / pinned versions / `--world`, 3.8.9 shared-mod storage and Draftout wiki.
- The launcher's HTTP/websocket/auth surface is `lunar-network`; this skill owns the
  UI structure and feature matrix.

## Offline launchers and patching (`research/150`)

- Current per-user install path: `%localappdata%\Programs\Lunar Client\Lunar Client.exe`
  (the old lcqt2 path `...\Programs\launcher\...` is stale).
- `dist/assets/changelog.js` in the asar is a renderer only - no changelog entries are
  embedded; the archive comes over the network (`research/149`).
- `phyroosh/LunarClient-off` patches `dist-electron/electron/main.js` inside `app.asar`
  so the launcher accepts an offline account (invalid-flag check, auth short-circuit,
  `offline-jwt`, local refresh), preserving the pickle header and unpacked entries and
  keeping an `app.asar.bak`.
- Celestial (Codeberg) is what the Reddit ecosystem recommends now; its GitHub mirror
  returns HTTP 451 after a Moonsworth DMCA (2025-04-28). Treat GitHub-only mirrors of
  Lunar launchers as unstable.
- Changelog-volume parity gaps (`research/149`): `profiles.manage`, `settings.search`,
  `servers.status`, `accounts.add_ms`, `logs.mission_control` (partial),
  `launch.pre_post_env`, `launch.priority_gpu`.

## Ours

- GUI: `crates/ojbs-launch/src/gui/{app,accounts,profiles,servers,config,theme,render,win32,lunar_assets,launch_options,worker,single_instance,integration}.rs`.
- Backend: `crates/ojbs-launch/src/{launch,profile,accounts_flow,refresh,updater,deeplink,
  packaging,jre}.rs`.
- Assets: `crates/ojbs-launch/assets/lunar-ui/**` (657 files),
  `crates/ojbs-launch/assets/lunar-config/**` (138 files).
- Parity roll-up (`research/85-launcher-parity-matrix.md`, 71 features): **24 parity, 9 better,
  14 partial, 15 missing, 9 dropped**. Biggest P0: adding a Microsoft account from our own
  launcher. Our strengths are native architecture, account import, refresh and single instance.

## Design tokens (from the launcher bundle, `research/124`)

`midnight.1 #0C0D12` (40 px topbar), radii `3/5/10/16/20`, type `4/8/10/12/14/16/20/24/40`,
DM Sans / Panton / Roboto Mono / Minecraft; the full palette is in `lunar-design`. This skill
owns the launcher structure and feature surface.

## If the UI is ever rewritten in Rust

Survey verdict (`research/intel-future-rust-gui.md`):

- **Tauri 2** for maximum Lunar parity: same React/CSS model, WebView2, and a real
  Minecraft-launcher track record (Modrinth App, millida, Axolotl, SJMCL).
- **egui 0.38** for a pure-Rust rewrite: smallest binary and lowest RSS in the benchmark
  corpus; choose the `glow` backend to avoid the Windows wgpu surface failures.
- **Slint** has the best execution-tested accessibility (Narrator) but a GPL-3 /
  royalty-free licence - read it before adopting.
- Avoid Floem, Makepad and GPUI for v1 (broken IME/a11y in execution tests, heavy, pre-1.0).
- On Windows, wgpu-backed frameworks died with `FailedToCreateSurfaceForAnyBackend` unless
  `WGPU_BACKEND=dx12`; prefer a non-wgpu renderer or pin the backend.
- The survey is not the decision: `research/85` and `124` define the feature bar.
