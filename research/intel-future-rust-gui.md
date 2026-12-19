# intel-future-rust-gui — Rust GUI frameworks for the Lunar One launcher and overlay config tool

Date: 2026-12-19. Web-intel desk, read-only. Scope: survey of the Rust native GUI frameworks
(egui, iced, Slint, Dioxus, Tauri, Floem, GPUI, Xilem/Masonry, Makepad, plus Freya as the
OneLauncher outlier) and the chart / table / text-editor crates around them, sized against two
future targets: a native Lunar One launcher replacement and an in-game overlay config tool.

Prior art read first: `99-intel-rust-ecosystem.md` (crate survey baseline: repo already pins
`windows 0.58`, `fontdue 0.9`; no `wgpu`/`winit`/`glow`), `122-rust-port-architecture.md`,
`124-lunar-launcher-ui-re.md` (Lunar launcher = Electron 44.10.1 + React 19 + Panda CSS +
Framer Motion + zag-js + Slate; our launcher = pure Win32+GDI in
`crates/ojbs-launch/src/gui/{win32,render,theme,app}.rs`), `85-launcher-parity-matrix.md`
(71-feature matrix). Those cover the ecosystem and Lunar's UI; this file covers framework choice.

**Tagging.** `[WEB]` = read from a public source this session (URL given). `[WEB, third-party]` =
a third-party survey / benchmark, quoted as-is, not independently re-measured. `[LOCAL]` = read
from an artifact in this repo. `[INFERRED]` = reasoned from sourced facts, not directly observed.
`no-data` = searched, nothing authoritative found. Versions and dates are crates.io metadata
fetched 2026-12-19.

**Method.** crates.io API (`/api/v1/crates/<name>` and `/api/v1/crates/<name>/<version>`) for
version, date, license, MSRV and feature lists; raw.githubusercontent.com for READMEs, Cargo.toml
and changelogs at the tagged release; docs.rs for API surface; three independent third-party
surveys and one benchmark corpus for execution-tested behaviour. GitHub REST API was rate-limited
from the shared IP for most of the session (reset epoch 1797722069); stars and push dates quoted
below are from earlier calls in this session where available, otherwise `no-data`.

---

## 0. Verdict

| Question | Answer |
|---|---|
| Best launcher parity play | **Tauri 2.13.1** — the only stack with a production Minecraft-launcher track record (Modrinth App, millida, Axolotl, SJMCL) and a direct match to Lunar's Electron+React+CSS UI model. Cost: WebView2 runtime on Win10 1803+/Win11, IPC boundary, Rust↔JS split. [WEB] |
| Best pure-Rust launcher rewrite | **egui 0.38.1 / eframe** — smallest binary of the serious set (5.51 MiB), lowest RSS in the benchmark corpus (94.72 MiB), immediate-mode fits a settings-heavy launcher, glow backend avoids the wgpu/DX surface failures seen on Windows. [WEB, third-party] |
| Best pure-Rust declarative UI | **Slint 1.19.1** — best accessibility result in the 2025 Windows survey (Narrator perfect), good IME, live preview; licence is **not** MIT/Apache (GPL-3.0-only OR Slint Royalty-free 2.0 OR Slint Software 3.0) — read before adopting. [WEB] |
| Best for the in-game overlay config tool | **egui**, either embedded via the existing `DarkClient` precedent (egui 0.29 inside a 1.8.9 client, `research/99`) or as a separate always-on-top external overlay window (eframe + glow). Immediate mode, no retained tree to sync with game state, tiny binary. [WEB] |
| Avoid for v1 | **Floem** (crates.io release from 2024-11, execution-tested IME and screen reader broken), **Makepad** (352 MiB RSS, no accessibility tree, partial IME, AI/Studio repositioning), **GPUI** (pre-1.0, no built-in text input in 2026 survey, 44.93 ms frame-gap p95 in benchmark, no stdlib). [WEB, third-party] |
| Watch list | **iced 0.15-dev** (defaults moved to wgpu + vello-cpu, table widget, time-travel debug, but latest stable is a year old and accessibility is still not integrated), **Dioxus 0.8** (Blitz native renderer still alpha; desktop still WebView), **Xilem/Masonry 0.5** (experimental, AccessKit + Parley, but no CJK text-input font path in Xilem). [WEB] |

---

## 1. Evidence base and caveats

| Source | URL | What it is | Caveat |
|---|---|---|---|
| areweactuallyguiyet | https://areweactuallyguiyet.mespin.me/ | Feature matrix, binary sizes, benchmark corpus | Linux x86_64 only; "Windows" and non-Linux platform columns are **source-reviewed, not execution-validated**; single-run benchmarks; commits reviewed 2026-11-06/10. [WEB, third-party] |
| areweactuallyguiyet data | https://areweactuallyguiyet.mespin.me/data/binary-sizes.json , https://areweactuallyguiyet.mespin.me/data/benchmarks.json | Raw numbers behind the site | binary sizes collected 2026-11-11 (`--profile production`, LTO, 1 codegen unit, stripped); benchmarks collected 2026-11-10 release, Linux Ryzen 5 5600X + AMD 9060XT 16GB, single run. [WEB, third-party] |
| boringcactus 2025 survey | https://www.boringcactus.com/2025/04/13/2025-survey-of-rust-gui-libraries.html | Windows, Narrator, Japanese IME, label+input task | 2025 state; frameworks have moved since. [WEB, third-party] |
| wybxc 2026 survey | https://blog.wybxc.cc/blog/rust-gui-survey-2026 | macOS + some Windows VM, QR-code generator task | macOS-primary; Windows notes are partial. [WEB, third-party] |
| GoldStrikeArch report | https://github.com/GoldStrikeArch/rust-gui-desktop-ecosystem-state | Windows launch reality, text/i18n, data grid | Report `21-windows-reality-results.md`: 16 default-env launch deaths, 14 identical `FailedToCreateSurfaceForAnyBackend` from wgpu with empty per-backend error map (egui/xilem/floem apps); `WGPU_BACKEND=dx12` rescued all 14; intermittent. [WEB, third-party] |

**Read the sources together, not alone.** The feature matrix says Floem IME "Yes" (source-reviewed)
while both execution-tested surveys say Floem IME does not work. Where they disagree, the
execution-tested result is the one to trust for a Windows target. Same for GPUI IME: matrix
"Partially", 2026 survey "basically works but panics after type-delete-type".

---

## 2. Framework cards

Each card: version, license, maturity, renderer, text input, images, custom widgets,
accessibility, binary size, performance, 1.8.9 / Win10/11 constraints, value for our Win32 GDI
launcher, migration cost, Minecraft-adjacent examples.

### 2.1 egui / eframe 0.38.1

| Field | Value | Evidence |
|---|---|---|
| Version | egui 0.38.1, eframe 0.38.1, released 2026-12-15 | `[WEB]` https://crates.io/crates/egui , https://crates.io/crates/eframe |
| License | MIT OR Apache-2.0 | `[WEB]` crates.io |
| MSRV | 1.95 | `[WEB]` crates.io |
| Repo | https://github.com/emilk/egui — 32,932 stars, 1,304 open issues (session read) | `[WEB]` GitHub API earlier in session |
| Maturity | Very high: 37.7M all-time downloads, 13.7M recent; immediate-mode, pure Rust, no `unsafe` in egui itself; runs web/native/game-engine | `[WEB]` README, crates.io |
| Renderer | eframe default features now include `wgpu`; `glow` is an optional feature. eframe comment: "Switching from wgpu (the default) to glow can significantly reduce your binary size (see emilk/egui#5889)". `egui_glow` 0.38.1, `egui-wgpu` 0.38.1 | `[WEB]` crates.io eframe features; README |
| Text input | `TextEdit::singleline` / `multiline`, `hint_text`, `password`, `char_limit` (default `usize::MAX`), `return_key` (default Enter for multiline), `layouter`, `desired_rows` (default 4), `lock_focus`, `code_editor` (monospace + lock_focus true); `Ui::text_edit_singleline` / `text_edit_multiline`. IME types `EventFilter`, `IMEPurpose`, `ImeEvent`, `Event::Ime`. Undo/redo is **built in**: `TextEditState` holds `TextEditUndoer = util::undoer::Undoer<(CCursorRange, String)>` with `undoer()`, `set_undoer()`, `clear_undoer()` | `[WEB]` https://raw.githubusercontent.com/emilk/egui/0.38.1/crates/egui/src/widgets/text_edit/builder.rs , https://raw.githubusercontent.com/emilk/egui/0.38.1/crates/egui/src/widgets/text_edit/state.rs |
| Images | `egui_extras` 0.38.1 with `all_loaders` (ehttp/file/image/svg/gif/webp); `egui_extras` also has `TableBuilder`/`Column` with `resizable`, `striped`, `animate_scrolling`, `stick_to_bottom`, `max_scroll_height`, and 0.38 adds `TableStyle`/`GridStyle`/rounded table lines | `[WEB]` crates.io egui_extras; https://docs.rs/egui_extras/0.38.1/egui_extras/struct.TableBuilder.html |
| Custom widgets | Trivial — paint directly via `Painter`, no retained tree. Feature matrix: custom drawing Yes, custom shaders Yes, clipping/transforms Partially, pixel snapping Yes | `[WEB]` feature matrix |
| Accessibility | AccessKit via eframe default feature `accesskit` → `egui-winit/accesskit`. Matrix: semantic tree Yes, keyboard navigation/focus Yes, assistive tech **Partially**. 2025 survey: Narrator sees text but field focus janky. 2026 survey: screen reader works on macOS | `[WEB]` crates.io eframe features; surveys |
| IME | Matrix Yes; 2025 survey: composer works, Tab press stolen from converter after manually loading system font; default font lacks CJK | `[WEB]` surveys |
| Binary size | **5.51 MiB** (smallest in corpus) | `[WEB, third-party]` binary-sizes.json |
| Performance | Dashboard RSS mean 94.72 MiB (lowest); renderer 135.92 FPS; frame gap p95 8.27 ms; dashboard present p95 2.76 ms (lowest) | `[WEB, third-party]` benchmarks.json |
| Windows / wgpu caveat | GoldStrikeArch: egui apps died with `FailedToCreateSurfaceForAnyBackend` on default backend; `WGPU_BACKEND=dx12` fixed. Choosing `glow` instead of default `wgpu` avoids the wgpu surface path entirely and shrinks the binary | `[WEB, third-party]` report 21; eframe comment |
| Extras | `egui::EmbeddedView` + `egui_webview` crate new in 0.38 (chromium embedded, WKWebView/WebView2 backend WIP); `persistence` feature (ron/serde); `egui_kittest` 0.38.1 headless testing; `egui_tiles` 0.19.0, `egui_dock` 0.23.0, `egui_plot` 0.39.0, `egui_code_editor` 0.5.1, `egui_notify` 0.24.0, `egui-toast` 0.23.0, `egui-modal` 0.6.0, `egui-file` 0.30.0 | `[WEB]` changelog, crates.io |
| Value for our launcher | **High.** Settings/profile/config-heavy UI is exactly egui's strength; small binary; immediate mode means our 15-file `gui/` state structs map onto `update()` without a widget-tree rewrite; glow path is GDI-adjacent (OpenGL, no DXGI swapchain) | `[INFERRED]` |
| Migration cost | Medium: rewrite `render.rs` + `app.rs` draw/event dispatch (app.rs alone 481,781 bytes) into an `eframe::App`; keep `accounts.rs`, `profiles.rs`, `servers.rs`, `config.rs`, `versions.rs`, `worker.rs` untouched behind the existing data types. Estimate 4–8 dev-weeks for parity of the 71-feature matrix [INFERRED] | `[LOCAL]` file sizes; `research/85` |
| Minecraft-adjacent | `brksfrb/arctic-launcher` (46 stars, GPL-3.0, eframe 0.36.2, default-features=false + accesskit/glow/links/wayland/x11 + egui_extras + egui_commonmark 0.25; glow chosen over wgpu for binary size); `DemonZ-Development/Monoryx` (eframe 0.32, glow); `SturdyFool10/vertexlauncher`; `TheDarkSword/DarkClient` (1.8.9 injection client, egui 0.29 + eframe 0.29 + jni 0.21, per `research/99`); `star-ges/omacraft`, `dkjsiogu/cairn`, `WangSimiao2000/MiaoMinecraftLauncher`, `bemegaaaa/astucy` | `[WEB]` GitHub |

### 2.2 iced 0.14.0

| Field | Value | Evidence |
|---|---|---|
| Version | 0.14.0 released 2025-12-07 (latest stable, a year old); master = 0.15.0-dev, edition 2024, rust-version 1.93 | `[WEB]` crates.io, https://raw.githubusercontent.com/iced-rs/iced/master/Cargo.toml |
| License | MIT | `[WEB]` crates.io |
| MSRV | 1.88 (0.14.0) | `[WEB]` crates.io |
| Repo | https://github.com/iced-rs/iced — 32,332 stars (session read) | `[WEB]` GitHub API earlier in session |
| Maturity | "Iced is currently experimental software" — README disclaimer; Elm architecture (Message/update/view), docs say it will not hold your hand | `[WEB]` README, https://docs.rs/iced/0.14.0/iced/ |
| Renderer | Renderer-agnostic: `iced_wgpu` 0.14.0 (Vulkan/Metal/DX12) and `iced_tiny_skia` 0.14.1 (software fallback). Master default features now `wgpu`, `vello-cpu`, `crisp`, `web-colors`, `thread-pool` | `[WEB]` README, master Cargo.toml |
| Text input | `text_input` and `text_editor` widgets; 0.14 changelog: `text_editor` `LineEnding`, indent/unindent, custom key bindings, id, width, Ctrl+A select-all, variable text size for preedit IME window, cursor-size awareness for input methods; IME fixes #2785/#2793/#2806 | `[WEB]` https://raw.githubusercontent.com/iced-rs/iced/0.14.0/CHANGELOG.md |
| Images | First-class: concurrent image decode/upload #3092, image scale #2755, floating images #2903, `image-without-codecs` #2244, canvas image/svg #2537; features `image`, `svg`, `canvas`, `markdown`, `highlighter`, `advanced-shaping`, `debug`, `time-travel`, `tester` | `[WEB]` CHANGELOG, crates.io |
| Custom widgets | Supported (custom State/Widget/Element chapter in docs); feature matrix: custom drawing Yes, custom shaders Yes, clipping/transforms Yes, pixel snapping Yes; **virtualization Partially** | `[WEB]` docs.rs; feature matrix |
| Accessibility | **No.** Issue #552 open ~4.5 years; RFC 0021; draft PR #3111 "Add AccessKit integration foundation" (Nov 2025); no `accesskit` dependency in 0.14.0 workspace. Matrix: semantic tree **No**, assistive tech **No**. Both surveys: screen reader cannot recognize content | `[WEB]` surveys, feature matrix |
| IME | Matrix Yes; 2025 survey: "IME won't switch active"; 2026 survey: works fine | `[WEB]` surveys |
| Binary size | **8.17 MiB** | `[WEB, third-party]` binary-sizes.json |
| Performance | RSS 121.17 MiB; 142.83 FPS; frame gap p95 7.83 ms; present p95 4.35 ms | `[WEB, third-party]` benchmarks.json |
| Extras | 0.14 added table widget #3018, markdown + image support #2786, headless mode #2857, time-travel debugging #2910, `wgpu-bare` #2828; `iced_aw` 0.14.1, `iced_table` 0.14.0, `iced_plot` 0.6.0 (GPU plotting) | `[WEB]` CHANGELOG, crates.io |
| Value for our launcher | Medium-high. Elm architecture maps cleanly onto our config/state structs; GPU renderer is overkill for a launcher; accessibility gap is the blocker for a shipping consumer launcher | `[INFERRED]` |
| Migration cost | Medium-high: `update()`/`view()` split is a real rewrite of `app.rs` event handling; renderer + tiny-skia choice, `auto_update` not built in (QuantumLauncher brings its own). 6–10 dev-weeks [INFERRED] | `[LOCAL]` file sizes |
| Minecraft-adjacent | `Mrmayman/quantumlauncher` (197 stars, GPL-3.0, iced 0.13 features `wgpu`, `tiny_skia`, `auto_update`; release profile opt-level "s", lto, strip, panic abort); `swiftforyou/SwiftLauncher` (29 stars, iced =0.13.1 features advanced/svg/tokio/image/lazy/markdown/highlighter) | `[WEB]` GitHub |

### 2.3 Slint 1.19.1

| Field | Value | Evidence |
|---|---|---|
| Version | 1.19.1 released 2026-11-24; `slint-build`, `slint-viewer` 1.19.1 | `[WEB]` crates.io |
| License | **GPL-3.0-only OR LicenseRef-Slint-Royalty-free-2.0 OR LicenseRef-Slint-Software-3.0** | `[WEB]` crates.io |
| MSRV | 1.95 | `[WEB]` crates.io |
| Repo | https://github.com/slint-ui/slint — 25,056 stars (session read) | `[WEB]` GitHub API earlier in session |
| Maturity | High; 1.19 release adds project file, blur effects, animated images, TypeScript as first-class binding | `[WEB]` https://slint.dev/blog/slint-1.19-released |
| Model | Declarative `.slint` DSL compiled to machine code; Rust/C++/JS/Python bindings; desktop/mobile/embedded; live previewer; Figma plugin; VS Code extension | `[WEB]` README, 2026 survey |
| Renderer | Default features `std`, `backend-default`, `renderer-femtovg` (OpenGL), `renderer-software`, `accessibility`, `compat-1-2`, `system-tray`. Optional Skia renderer (`skia-safe`) with OpenGL/Metal/Vulkan/Direct3D, heavier footprint | `[WEB]` crates.io features, README |
| Text input | `TextInput` (lower-level) and `TextEdit`; `TextInput` docs recommend the higher-level widget; accessibility guidance says set `accessible-role: none` on inner `TextInput` when wrapped. Matrix: selection/editing Yes, IME Yes, virtualization Yes, custom drawing **Partially**, pixel snapping **Partially** | `[WEB]` https://docs.slint.dev/latest/docs/slint/reference/keyboard-input/textinput ; feature matrix |
| Images | Yes (image + SVG per matrix; animated images in 1.19) | `[WEB]` feature matrix, 1.19 blog |
| Widgets | `StandardTableView`, `TabWidget`, `TextEdit`, `ListView`, `ScrollView`, `ComboBox`, `Spinner`, `ProgressIndicator`, `Button`, `Slider`, `CheckBox` | `[WEB]` https://docs.slint.dev/latest/docs/slint/reference/overview/ ; https://github.com/slint-ui/slint/blob/0917b6cd/internal/compiler/widgets/material/std-widgets.slint |
| Accessibility | AccessKit; feature matrix: semantic tree Yes, assistive tech **Yes**; 2025 survey: **Narrator perfect** (best of the set); 2026 survey: screen reader works properly | `[WEB]` feature matrix, surveys |
| IME | Matrix Yes; 2025 survey: provisional states tofu/missing glyphs, final kanji displays; 2026 survey: works properly | `[WEB]` surveys |
| Binary size | **11.42 MiB** | `[WEB, third-party]` binary-sizes.json |
| Performance | RSS 101.34 MiB (2nd lowest); 143.67 FPS (highest); frame gap p95 7.19 ms; present p95 6.48 ms | `[WEB, third-party]` benchmarks.json |
| Extras | `slint-build` (compile DSL), `slint-viewer`, system tray, live preview (no CJK in previewer per 2026 survey) | `[WEB]` crates.io, survey |
| Value for our launcher | High if licence is acceptable: declarative UI matches Lunar's React-ish component model better than immediate mode; best accessibility; software renderer fallback is GDI-adjacent | `[INFERRED]` |
| Migration cost | Medium: new `.slint` files for each screen, Rust callbacks bridge to existing `accounts/profiles/servers/config` modules; build script (`slint-build`) added to `ojbs-launch`. 5–9 dev-weeks [INFERRED] | `[LOCAL]` file sizes |
| Minecraft-adjacent | `hensito701/espectral-client` (6 stars, GPL-3.0), `CrabMCC/CrabMC`, `BYlbyshik/ImLauncher`, `NeutrinoMCL/Neutrino-Minecraft-Launcher`, `xwwerz/horizon-offline-launcher`, `neerajsunil/axi-launcher`, `b3nzobash/altherra-launcher`, `WuLiangXY/Daybreak-Craft-Launcher` | `[WEB]` GitHub |

### 2.4 Dioxus 0.8.0-alpha.4 (stable 0.7.10)

| Field | Value | Evidence |
|---|---|---|
| Version | 0.8.0-alpha.4 released 2026-11-27; latest stable **0.7.10** released 2026-07-30 | `[WEB]` crates.io |
| License | MIT OR Apache-2.0 | `[WEB]` crates.io |
| MSRV | 1.85 (0.8 alpha), 1.83 (0.7.10) | `[WEB]` crates.io |
| Repo | https://github.com/DioxusLabs/dioxus — 40,204 stars (session read) | `[WEB]` GitHub API earlier in session |
| Maturity | Desktop = WebView renderer (`dioxus-desktop`: "WebView renderer for Dioxus"); native renderer = `dioxus-native` 0.8.0-alpha.4 "Native renderer for Dioxus based on blitz" — still alpha. 2026 survey: dev pace slowed, focus shifted to Blitz | `[WEB]` crates.io descriptions; 2026 survey |
| Renderer | Desktop: system WebView (wry/WebView2 on Windows). Native: Blitz (Vello/wgpu) alpha | `[WEB]` crates.io |
| Text input | WebView: browser-grade (IME perfect in 2025 survey via WebView2; Narrator sees text as "Web content region"). Native alpha: matrix IME Yes, assistive tech Partially, drag-and-drop No | `[WEB]` 2025 survey, feature matrix |
| Images / custom | HTML/CSS on desktop (full web capabilities); native alpha custom drawing Partially, virtualisation Unknown, spring animation Unknown | `[WEB]` feature matrix |
| Accessibility | WebView: Narrator yes (clumsy grouping); native alpha Partially | `[WEB]` 2025 survey, feature matrix |
| Binary size | Dioxus Native 17.55 MiB; Dioxus Native Vello Hybrid 18.67 MiB (desktop WebView not measured — runtime is WebView2) | `[WEB, third-party]` binary-sizes.json |
| Performance | Dioxus Native RSS 188.83 MiB, 142.67 FPS, frame gap p95 8.03 ms; Vello Hybrid 195.49 MiB, 143.25 FPS, 7.86 ms | `[WEB, third-party]` benchmarks.json |
| 1.8.9 / Win constraint | Desktop path is WebView2 (same runtime dependency as Tauri but with fewer production launchers); Blitz alpha is not a v1 target | `[WEB]` |
| Value for our launcher | Medium: RSX/components feel like React, but the mature path is still WebView — at which point Tauri is the safer WebView wrapper; native path is alpha | `[INFERRED]` |
| Migration cost | Medium-high if WebView (JS/CSS frontend to write), very high if Blitz alpha [INFERRED] | — |
| Minecraft-adjacent | GitHub search rate-limited during this session — **no-data** for a direct Dioxus-desktop MC launcher. Nearest: Polyfrost OneLauncher 2.16.0 (444 stars, GPL-3.0-only) uses `freya 0.5.4`, and Freya was historically built on Dioxus (now its own model since 0.6-alpha) | `[WEB]` OneLauncher Cargo.toml; 2026 survey |

### 2.5 Tauri 2.13.1

| Field | Value | Evidence |
|---|---|---|
| Version | 2.13.1 released 2026-12-12 (stable); 3.0.0-alpha.7 released 2026-12-13; `tauri-runtime-wry` 2.14.0 | `[WEB]` crates.io |
| License | Apache-2.0 OR MIT | `[WEB]` crates.io |
| MSRV | 1.92 | `[WEB]` crates.io |
| Repo | https://github.com/tauri-apps/tauri — 113,882 stars (session read) | `[WEB]` GitHub API earlier in session |
| Maturity | Production; used by Modrinth App and several large MC launchers | `[WEB]` GitHub |
| Renderer | System WebView: **WebView2** on Windows 10 1803+ / Win11, WKWebView macOS, WebKitGTK Linux; Rust core (`tao` 0.38.0 + `wry` 0.58.2), no localhost HTTP server; frontend is your own HTML/CSS/JS (React/Vue/Svelte/Next) | `[WEB]` https://v2.tauri.app/concept/architecture/ ; crates.io |
| Text input / images / custom widgets | Browser-grade (WebView2): IME perfect, Narrator yes (2025 survey); any CSS/SVG/Canvas/WebGL UI | `[WEB]` 2025 survey |
| Accessibility | WebView2 native accessibility (Narrator yes); matrix rows for Tauri not in the compared 8 | `[WEB]` 2025 survey |
| Binary size | Not in areweactuallyguiyet corpus. Third-party hello-world claims 2.5–4.2 MB vs Electron 85–156 MB; WebView2 runtime is a system component (installer may bootstrap it) | `[WEB, third-party]` https://v2.tauri.app/concept/size/ and third-party summaries |
| Performance | Memory is WebView2-bound; one third-party Reddit report ~1 GB with many tabs, another benchmark ~46–48 MB idle — treat as third-party, varies by frontend. 2026 survey: small binary, high memory + IPC/cross-language friction | `[WEB, third-party]` |
| Extras | Bundler NSIS/MSI, updater (`tauri-plugin-updater` 3.0.0-alpha.3), single-instance, tray, deep-link, dialog, fs, http, opener, os, window-state, notifications; `tauri-specta` for typed IPC | `[WEB]` crates.io, GitHub manifests |
| Value for our launcher | **Highest parity**: Lunar's launcher is Electron 44.10.1 + React 19 + Panda CSS + Framer Motion + zag-js + Slate (`research/124`). Tauri keeps the React/CSS mental model and the existing `crates/ojbs-launch` Rust backend becomes the Tauri command layer. We already have 657 extracted Lunar UI assets under `crates/ojbs-launch/assets/lunar-ui/` | `[LOCAL]` `research/124`; `[WEB]` |
| Migration cost | High if we move to React/CSS frontend: new frontend project (TS/React), Tauri command bridge over existing Rust modules, bundling. 8–14 dev-weeks for full 71-feature parity [INFERRED]. Lower if only the launcher shell is Tauri and Rust modules stay as-is | `[LOCAL]` `research/85` |
| Minecraft-adjacent | `modrinth/code` apps/app (Modrinth App, Tauri script, `@tauri-apps/cli` 2.12.0); `millida/launcher` (1,232 stars, Tauri 2 + React 19 + Vite 8); `Axolotl-Launcher/Axolotl` (1,011 stars, tauri 2.8.5 + deep-link/dialog/fs/http/opener/os/single-instance/updater/window-state); `UNIkeEN/SJMCL` (856 stars, `@tauri-apps/api` ^2.12.2 + Next 16.3); `louis-e/arnis` (19,098 stars, MC world generator); `CesarGarza55/OpenLauncher` (React + Tauri 2); `SoulFireClient` (142 stars); `MegalithOfficial/basalt-launcher` (105 stars) | `[WEB]` GitHub |

### 2.6 Floem 0.2.0

| Field | Value | Evidence |
|---|---|---|
| Version | crates.io 0.2.0 released **2024-11-14**; master Cargo.toml still `version = "0.2.0"`, rust-version 1.96, edition 2024; repo pushed 2026-12-19 | `[WEB]` crates.io, https://raw.githubusercontent.com/lapce/floem/master/Cargo.toml |
| License | MIT | `[WEB]` crates.io |
| MSRV | 1.80 (crates.io), 1.96 (master) | `[WEB]` crates.io, master Cargo.toml |
| Repo | https://github.com/lapce/floem — 4,386 stars (session read); README: "project is still maturing... occasional breaking changes" | `[WEB]` GitHub API, README |
| Maturity | Low for shipping: no crates.io release in ~2 years; 2026 survey: Lapce repo last commit 4 months ago, last release 7 months ago | `[WEB]` 2026 survey |
| Renderer | wgpu + vger/vello, or AnyRender Skia; tiny-skia CPU fallback; features default `editor`, `default-image-formats`, `vger`, `serde`; `skia`, `vello`, `accessibility` (= `accesskit_xplat`) | `[WEB]` master Cargo.toml, README |
| Text input | Has text input (`TextInput`); built-in code editor via `editor` feature (lapce-xi-rope). **Execution-tested: IME won't start** (2025 survey); matrix says IME Yes (source-reviewed) — conflict | `[WEB]` surveys, feature matrix |
| Custom / layout | Taffy layout; custom drawing Yes; custom shaders Unknown; pixel snapping No; virtualization Yes | `[WEB]` feature matrix |
| Accessibility | Matrix: semantic tree Unknown, assistive tech Unknown, keyboard nav Yes; **both surveys: screen reader cannot recognize content** | `[WEB]` surveys |
| Binary size | **12.74 MiB** | `[WEB, third-party]` binary-sizes.json |
| Performance | RSS 216.22 MiB (2nd highest); 132.33 FPS; frame gap p95 9.78 ms; present p95 4.02 ms | `[WEB, third-party]` benchmarks.json |
| Windows caveat | GoldStrikeArch: floem apps among the 14 wgpu surface deaths, rescued by `WGPU_BACKEND=dx12`; one floem app survived default in a later phase | `[WEB, third-party]` report 21 |
| Value for our launcher | Low for v1: stale release, broken IME/a11y in execution tests, heavier than egui | `[INFERRED]` |
| Migration cost | High (retained reactive signals, new widget set, no stable release cadence) [INFERRED] | — |
| Minecraft-adjacent | **no-data** — GitHub search "minecraft floem" total 0; used by Lapce editor | `[WEB]` GitHub search |

### 2.7 GPUI 0.3.0

| Field | Value | Evidence |
|---|---|---|
| Version | 0.3.0 released 2026-12-09 | `[WEB]` crates.io |
| License | Apache-2.0 (crates.io); GitHub repo license field NOASSERTION (Zed monorepo) | `[WEB]` crates.io, GitHub API earlier |
| MSRV | none (tracks latest stable) | `[WEB]` crates.io |
| Repo | https://github.com/zed-industries/zed/tree/main/crates/gpui — 7,989 stars; crates/gpui/README.md on main returned 404 this session | `[WEB]` GitHub API, raw fetch |
| Maturity | Pre-1.0, README warns of breaking changes; no built-in text input widget as of the 2026 survey (780-line example had API drift vs crates.io); repo lives in Zed subtree so tags map to Zed versions, hard to match crates.io | `[WEB]` README summary, 2026 survey |
| Renderer | Metal / DirectX 11 / wgpu / WebAssembly at 120 fps (README); `gpui_platform` crate 0.3.0; default features `font-kit`, `wayland`, `x11`, `image`; deps `accesskit`, `image`, `resvg`, `usvg`, `skrifa`, `taffy` | `[WEB]` crates.io, README summary |
| Text input | Not in stdlib; examples include a text input, AccessKit, virtualized lists; 2026 survey: still no built-in text input, IME basically works but panics out-of-bounds after type-delete-type in composer | `[WEB]` 2026 survey, README summary |
| Custom / layout | Taffy layout; custom drawing Yes; custom shaders Unknown; pixel snapping Yes; virtualization Yes; menus/tables/trees Partially; selection/editing Partially; dialogs Yes | `[WEB]` feature matrix |
| Accessibility | AccessKit dep; matrix semantic tree Yes, assistive tech Partially; both surveys: screen reader cannot access content | `[WEB]` surveys |
| Binary size | **12.94 MiB** (GPUI Fast 21.02 MiB) | `[WEB, third-party]` binary-sizes.json |
| Performance | RSS 176.61 MiB (Fast); **FPS 51.59** (Fast 108.17); frame gap p95 **44.93 ms** (Fast 12.51 ms); present p95 15.25 ms (Fast) | `[WEB, third-party]` benchmarks.json |
| Windows caveat | README: DirectX 11 backend on Windows; some transitive deps need `[patch.crates-io]` (calloop, khronos-egl, windows-capture, wasm_thread) | `[WEB]` README summary |
| Value for our launcher | Low-medium: attractive perf claims, but pre-1.0 churn, no text input, poor benchmark numbers and survey results | `[INFERRED]` |
| Migration cost | High: GPUI's entity/element model is a full rewrite, and we would vendor/own a text input widget [INFERRED] | — |
| Minecraft-adjacent | `EdwinZhanCN/LumilioCL` (19 stars, AGPL-3.0, gpui = package `gpui-pre` =0.3.7 + gpui-component 0.7.0 + gpui-kit 0.7.0; comment: GPUI does layout/text shaping/painting on CPU every frame — 20-row Discover page 76 ms/frame unoptimized vs 6 ms optimized); `Profiidev/proton` (gpui-kit 0.8.0, version 0.3.3); `Chlna6666/Better-Minecraft-Bedrock-Launcher` (migrated from Tauri/React to GPUI); `BX-Team/Riven`; `QuadrantMC/quadrant-gpui` (experimental.7); `OmarAfet/Redstonium`, `ChroloxPC/RustxCraft`, `oreyard/oreyard`, `Guibi-dev/Nylium`, `SwiftServers-org/companion`. Ecosystem: `gpui-component` 1.0.0 (60+ components, longbridge/gpui-kit), `gpui-ce` fork 0.3.0 (1,791 stars) | `[WEB]` GitHub |

### 2.8 Xilem / Masonry 0.5.0

| Field | Value | Evidence |
|---|---|---|
| Version | xilem 0.5.0, masonry 0.5.0, xilem_core 0.5.0, released 2026-12-03 | `[WEB]` crates.io |
| License | Apache-2.0 | `[WEB]` crates.io |
| MSRV | 1.100 on crates.io; README says MSRV 1.96 (mismatch — flag) | `[WEB]` crates.io, README |
| Repo | https://github.com/linebender/xilem — 5,648 stars (session read) | `[WEB]` GitHub API earlier in session |
| Maturity | **Experimental** (README); 2026 survey calls it early investment | `[WEB]` README |
| Renderer | winit + Vello + wgpu + Parley/Fontique + AccessKit; `masonry_winit`; `imaging_vello` 0.0.4 (2026-12-14) | `[WEB]` README, crates.io |
| Text input | Masonry has text input; 2025 survey: IME works with tofu in provisional states, Narrator sees text field but wrong position; 2026 survey: Xilem does not expose Masonry's font interface for text input, so **CJK cannot display correctly**; `Option<T>` in `ViewSequence` | `[WEB]` surveys |
| Custom / layout | Masonry retained widget tree (low-level), Xilem high-level reactive layer on top; docs: "if unsure use Xilem" | `[WEB]` README |
| Accessibility | AccessKit; 2026 survey: screen reader available; 2025: sees text but wrong position | `[WEB]` surveys |
| Binary size | Not listed in binary-sizes.json (no entry) | `[WEB, third-party]` binary-sizes.json |
| Performance | Not listed in benchmarks.json (no entry) | `[WEB, third-party]` benchmarks.json |
| Windows caveat | GoldStrikeArch: xilem apps among the 14 wgpu surface deaths; `WGPU_BACKEND=dx12` rescued | `[WEB, third-party]` report 21 |
| Value for our launcher | Low for v1; high if we want to grow the UI from Masonry primitives and track a linebender stack (Vello/Parley/AccessKit) | `[INFERRED]` |
| Migration cost | Very high (experimental API churn + low-level widget authoring) [INFERRED] | — |
| Minecraft-adjacent | GitHub search rate-limited; web search found none — **no-data** | `[WEB]` |

### 2.9 Makepad / makepad-widgets 1.0.0

| Field | Value | Evidence |
|---|---|---|
| Version | makepad-widgets 1.0.0 released 2025-05-13; repo pushed 2026-12-18 | `[WEB]` crates.io, GitHub API earlier |
| License | MIT OR Apache-2.0 | `[WEB]` crates.io |
| Repo | https://github.com/makepad/makepad — 7,662 stars | `[WEB]` GitHub API earlier in session |
| Maturity | 1.0 tagged; README repositions as "AI-accelerated app/game dev environment" with Studio and LLM backends; 2026 survey: no docs, examples mismatch crates.io, crate/tag confusion (`makepad` placeholder vs `makepad-widgets`), tags `1.0.0` / `Last1.0` | `[WEB]` README, 2026 survey |
| Renderer | Custom GPU 2D/3D renderer: Metal / DX11 / OpenGL / WebGL; live-editable DSL `live_design!`; GPU 2D/3D, glTF, maps, Quest | `[WEB]` README |
| Text input | `TextInputEvent { input, replace_last, was_paste }`, `Hit::ImeAction` / `TextRangeReplace`; IME supported on desktop, web lacks IME; cursor area not passed to OS (Makepad 1.0 blog); 2025 survey: IME composer opens in corner with own wrapper, kanji enters correctly; 2026 survey: receives text, no composer display | `[WEB]` surveys, Makepad 1.0 blog |
| Custom / layout | Custom layout model; custom drawing Yes; pixel snapping Partially; virtualization Yes; menus/tables/trees Partially | `[WEB]` feature matrix |
| Accessibility | **No accessibility tree** — screen readers see an opaque window (third-party `buiy` docs; 2025 survey: Narrator can't see even window buttons) | `[WEB]` third-party |
| Binary size | **5.81 MiB** | `[WEB, third-party]` binary-sizes.json |
| Performance | RSS **352.30 MiB** (highest by ~136 MiB); 80.08 FPS; frame gap p95 **35.14 ms**; present p95 11.14 ms | `[WEB, third-party]` benchmarks.json |
| Value for our launcher | Low: no accessibility, poor measured memory/latency, docs and AI-studio drift | `[INFERRED]` |
| Migration cost | High (DSL + custom widget model, thin docs) [INFERRED] | — |
| Minecraft-adjacent | GitHub search rate-limited; web search found none — **no-data** | `[WEB]` |

### 2.10 Freya 0.6.0-alpha.5 (stable 0.5.4) — bonus card

| Field | Value | Evidence |
|---|---|---|
| Version | 0.6.0-alpha.5 released 2026-12-13; stable 0.5.4 released 2026-11-22 | `[WEB]` crates.io |
| License | MIT | `[WEB]` crates.io |
| Renderer | Skia (`skia-safe`); 0.6-alpha is its own GUI model (broke away from Dioxus) | `[WEB]` crates.io, 2026 survey |
| Text input / a11y | IME works; screen reader cannot recognize content (2026 survey); semantic tree Yes / assistive tech Yes in matrix (source-reviewed, conflicts) | `[WEB]` survey, feature matrix |
| Binary size / perf | **24.84 MiB**; RSS 139.77 MiB (Freya-opt 138.79); FPS 143.83 (opt); frame gap p95 10.79 (opt 7.65); present p95 10.78 (opt) | `[WEB, third-party]` binary-sizes.json, benchmarks.json |
| Minecraft-adjacent | **Polyfrost/OneLauncher** 2.16.0 (444 stars, GPL-3.0-only, edition 2024, rust-version 1.97): `freya 0.5.4` with features engine, winit, router, remote-asset, sdk-tokio, query, radio, borderless, titlebar, tray, metrics + `accesskit = "=0.25.2"` | `[WEB]` OneLauncher Cargo.toml |

---

## 3. Comparison matrix

| | egui 0.38.1 | iced 0.14.0 | Slint 1.19.1 | Dioxus 0.8α / 0.7 | Tauri 2.13.1 | Floem 0.2.0 | GPUI 0.3.0 | Xilem 0.5.0 | Makepad 1.0.0 | Freya 0.5.4/0.6α |
|---|---|---|---|---|---|---|---|---|---|---|
| Latest release | 2026-12-15 | 2025-12-07 | 2026-11-24 | α 2026-11-27 / 2026-07-30 | 2026-12-12 | **2024-11-14** | 2026-12-09 | 2026-12-03 | 2025-05-13 | α 2026-12-13 / 2026-11-22 |
| License | MIT/Apache | MIT | GPL-3 / Royalty-free / Software | MIT/Apache | MIT/Apache | MIT | Apache | Apache | MIT/Apache | MIT |
| MSRV | 1.95 | 1.88 | 1.95 | 1.85 / 1.83 | 1.92 | 1.80 / 1.96 | none | 1.100 (README 1.96) | no-data | none |
| Renderer | wgpu (default) or glow | wgpu or tiny-skia | femtovg (GL) / software / Skia opt | WebView (Blitz α) | WebView2 | wgpu+vger/vello/Skia/tiny-skia | DX11/Metal/wgpu | Vello+wgpu | custom GPU | Skia |
| Text input | Rich, undoer built in | text_input + text_editor | TextInput/TextEdit | browser-grade | browser-grade | basic, IME broken in tests | none in stdlib | low-level, CJK gap | DSL, IME partial | IME works |
| Accessibility (exec-tested) | partial | **no** | **best** | WebView yes | yes | **no** | **no** | yes (pos bugs) | **no** | **no** |
| Binary size (MiB, Linux) | **5.51** | 8.17 | 11.42 | 17.55 / 18.67 (native) | not measured | 12.74 | 12.94 (fast 21.02) | not measured | 5.81 | 24.84 |
| RSS (MiB) | **94.72** | 121.17 | 101.34 | 188.83 | WebView2-bound | 216.22 | 176.61 | not measured | **352.30** | 139.77 |
| FPS | 135.92 | 142.83 | **143.67** | 142.67 | n/a | 132.33 | 51.59 | not measured | 80.08 | 143.83 (opt) |
| Frame gap p95 (ms) | 8.27 | 7.83 | 7.19 | 8.03 | n/a | 9.78 | **44.93** | not measured | 35.14 | 10.79 (opt 7.65) |
| Windows wgpu surface risk | yes (glow avoids) | yes (tiny-skia avoids) | low (femtovg/software) | n/a WebView | n/a WebView | yes | DX11 backend | yes | n/a DX11 | Skia |
| Stability for v1 | high | medium (experimental, stale stable) | high | medium (WebView path) | high | low | low | experimental | low | medium |
| MC-adjacent production app | arctic-launcher, DarkClient | QuantumLauncher | espectral-client etc. | none found (OneLauncher via Freya) | **Modrinth App, millida, Axolotl, SJMCL** | none | LumilioCL, proton | none | none | OneLauncher |

---

## 4. Benchmark and binary-size evidence (quoted)

Platform: Linux x86_64, Ryzen 5 5600X + AMD 9060XT 16GB, single run, release profile; binary sizes
`--profile production`, LTO, 1 codegen unit, stripped. `[WEB, third-party]` areweactuallyguiyet data
files, collected 2026-11-10/11.

| Framework | Binary MiB | Dashboard RSS mean MiB | Renderer FPS | Frame gap p95 ms | Present p95 ms |
|---|---|---|---|---|---|
| egui | 5.51 | 94.72 | 135.92 | 8.27 | 2.76 |
| Makepad | 5.81 | 352.30 | 80.08 | 35.14 | 11.14 |
| Iced | 8.17 | 121.17 | 142.83 | 7.83 | 4.35 |
| Slint | 11.42 | 101.34 | 143.67 | 7.19 | 6.48 |
| Floem | 12.74 | 216.22 | 132.33 | 9.78 | 4.02 |
| GPUI | 12.94 | 176.61 (Fast) | 51.59 (Fast 108.17) | 44.93 (Fast 12.51) | 15.25 (Fast) |
| GPUI Fast | 21.02 | 176.61 | 108.17 | 12.51 | 15.25 |
| Blinc | 15.07 | 162.91 | — | — | — |
| Dioxus Native | 17.55 | 188.83 | 142.67 | 8.03 | — |
| Dioxus Native Vello Hybrid | 18.67 | 195.49 | 143.25 | 7.86 | — |
| Whisker | 19.56 | — | — | — | — |
| Rune | 21.73 | 131.73 | — | 8.00 | — |
| Freya | 24.84 | 139.77 (opt 138.79) | 143.83 (opt) | 10.79 (opt 7.65) | 10.78 (opt) |
| Vizia | 25.95 | 148.52 | — | 27.43 (opt 7.11) | — |
| zgui | 26.37 | — | — | 7.93 | — |

**Caveats.** Linux-only, one machine, one run; Windows numbers will differ (DirectX vs Vulkan, WebView2
for Tauri/Dioxus-desktop not represented). Use the ordering, not the decimals, for decisions.

---

## 5. Feature matrix (selected rows, source-reviewed)

Source: https://areweactuallyguiyet.mespin.me/ — commits reviewed 2026-11-06/10; Linux native
windows exercised; other platform APIs source-reviewed, **not execution-validated**.

| Row | Freya | GPUI | Iced | egui | Slint | Floem | Dioxus Native | Makepad |
|---|---|---|---|---|---|---|---|---|
| GPU + software rendering | Yes | Yes | Yes | Yes | Yes | Yes | Yes | Yes |
| Images / SVG | Yes | Yes | Yes | Yes | Yes | Yes | Yes | Yes |
| Fractional scaling | Yes | Yes | Yes | Yes | Yes | Yes | Yes | Yes |
| Custom drawing | Yes | Yes | Yes | Yes | **Partially** | Yes | **Partially** | Yes |
| Clipping / transforms | Yes | Yes | Yes | **Partially** | Yes | Yes | Yes | Yes |
| Pixel snapping | No | Yes | Yes | Yes | **Partially** | No | Yes | **Partially** |
| Custom shaders | Yes | Unknown | Yes | Yes | **Partially** | Unknown | **Partially** | Yes |
| Layout model | Torin | Taffy | Custom | Custom | Custom | Taffy | Taffy | Custom |
| Virtualization | Yes | Yes | **Partially** | Yes | Yes | Yes | Unknown | Yes |
| Menus / tables / trees | Partially | Partially | Partially | Partially | Partially | Partially | Partially | Partially |
| Selection / editing | Yes | **Partially** | Yes | Yes | Yes | Yes | Yes | Yes |
| IME | Yes | Partially | Yes | Yes | Yes | Yes* | Yes | Yes |
| RTL / bidi | No | Partially | Partially | No | Partially | Partially | Partially | Partially |
| Transitions | Yes | Yes | Yes | Yes | Yes | Yes | Partially | Yes |
| Spring animation | Yes | Yes | Yes | Yes | Yes | Yes | Unknown | Yes |
| Semantic tree | Yes | Yes | **No** | Yes | Yes | Unknown | Yes | Yes |
| Keyboard nav / focus | Yes | Yes | Yes | Yes | Yes | Yes | Yes | Yes |
| Assistive tech | Yes | Partially | **No** | Partially | Yes | Unknown | Partially | Partially |
| Clipboard | Yes | Yes | Yes | Yes | Yes | Yes | Yes | Yes |
| Drag and drop | Partially | Yes | Partially | Yes | Partially | Yes | **No** | Yes |
| Dialogs | Partially | Yes | Partially | Partially | Partially | Partially | Yes | Yes |
| Multiple windows | Yes | Yes | Yes | Yes | Yes | Yes | Yes | Yes |
| Embedding | Yes | Partially | Partially | Yes | Yes | Partially | Partially | Partially |
| Inspector | Yes | Yes | Yes | Yes | Yes | Yes | Yes | Yes |
| UI testing | Yes | Yes | Yes | Yes | Yes | Yes | Yes | Yes |
| Docs / examples | Yes | **Partially** | Yes | Yes | Yes | Yes | Yes | Yes |
| Hot reload | Partially | Partially | Partially | Unknown | Yes | Unknown | Yes | Yes |

\* Floem IME "Yes" is source-reviewed; both execution-tested surveys report IME not working.

---

## 6. Execution-tested surveys

### 6.1 boringcactus 2025 (Windows, Narrator, Japanese IME, label+input)

URL: https://www.boringcactus.com/2025/04/13/2025-survey-of-rust-gui-libraries.html

| Framework | Runs | Narrator | IME | Notes |
|---|---|---|---|---|
| Dioxus | yes | sees text (clumsy "Web content region") | perfect (WebView2) | reasonable if CSS layout quirks OK |
| egui | yes | sees text, field focus janky | composer works, Tab stolen from converter after manually loading system font | default font lacks CJK; pick for plain Rust, no DSL/macros |
| Floem | yes | **no** | **won't start** | tuples up to 16 widgets |
| GPUI | yes | **no** | fine | no basic text input widget; example 700+ lines; docs spotty |
| Iced | yes | **no** | **won't switch active** | accessibility issue open 4.5 years |
| Makepad | yes | **can't see even window buttons** | composer opens in corner, kanji enters | docs/DSL poor, crate/tag mismatch |
| Masonry | yes | sees text field, wrong position | works, tofu in provisional fullwidth Latin | |
| Slint | yes | **perfect** | provisional states tofu, final kanji displays | DSL `<=>` two-way binding; compiler errors weak |
| Tauri | yes | yes | composer outside window, converter works | frontend `println!` ignored; IPC boilerplate |
| Xilem | yes | sees text, wrong position | works, tofu | |

### 6.2 wybxc 2026 (macOS + some Windows VM, QR-code generator)

URL: https://blog.wybxc.cc/blog/rust-gui-survey-2026

- **Dioxus**: wry WebView; dev pace slowed, focus shifted to Blitz; Freya broke away (own GUI model); 0.7 has experimental Blitz native rendering, more in 0.8; IME and screen reader work fine.
- **egui**: eframe 0.34 switched default from glow to egui-wgpu; default font lacks CJK; IME and screen reader work properly on macOS.
- **Floem**: Lapce repo last commit 4 months ago, last release 7 months ago; no new Floem release in ~2 years; IME doesn't work, screen reader can't recognize content; `RwSignal` is `Copy`.
- **Freya**: now Skia renderer, own GUI model; RGBA image construction; IME works, screen reader cannot recognize content.
- **GPUI**: still no built-in text input in 2026; 780-line example had API drift vs crates.io; repo inside Zed subtree, tags are Zed versions; IME basically works but panics out-of-bounds after type-delete-type in composer; screen reader cannot access; AccessKit example exists; repo includes `active_state_bug.rs`.
- **Iced**: Elm architecture; IME works fine; screen reader cannot recognize content; docs discoverability poor; `Option<impl Into<Element>>` works in widget lists.
- **Makepad**: README positions as AI-accelerated app/game dev environment with LLM backends; real crate `makepad-widgets` (`makepad` placeholder); no docs; examples mismatch crates.io; tags `1.0.0` and `Last1.0`; IME partial (receives text, no composer display); screen reader cannot; no DSL install docs.
- **Masonry**: low-level; IME and screen reader work fine; default font lacks CJK unless font specified.
- **Slint**: Qt-like DSL; IME and screen reader work properly; live previewer handy but no CJK; VS Code extension; semi-commercial open-source licence.
- **Tauri**: system WebView; small; high memory + IPC/cross-language friction; `tauri-specta` improves IPC type safety; IME and screen reader work properly.
- **Xilem**: reactive on Masonry; IME/screen reader available; does not expose Masonry's font interface for text input, so CJK cannot display correctly; `Option<T>` in `ViewSequence`.

### 6.3 GoldStrikeArch Windows reality (`report/21-windows-reality-results.md`)

URL: https://github.com/GoldStrikeArch/rust-gui-desktop-ecosystem-state

- 16 default-environment launch deaths; 14 identical `FailedToCreateSurfaceForAnyBackend` from wgpu with an empty per-backend error map (egui/xilem/floem apps).
- `WGPU_BACKEND=dx12` rescued all 14.
- Intermittent: Phase A same stacks ran; Phase C floem-dash survived default.
- Consequence for us: if we ship a wgpu-backed framework on Windows, either pin the backend explicitly to DX12 or prefer a non-wgpu renderer (egui glow, iced tiny-skia, Slint femtovg/software) or a WebView (Tauri). `[INFERRED]`

---

## 7. Supporting crates (charts, tables, text editors, platform glue)

All versions/dates from crates.io on 2026-12-19. `[WEB]`

| Crate | Version | Date | License | MSRV | Purpose / notes |
|---|---|---|---|---|---|
| egui_extras | 0.38.1 | 2026-12-15 | MIT/Apache-2.0 | 1.95 | Table/Grid, image/svg/gif/webp loaders (`all_loaders`), syntect optional |
| egui_plot | 0.39.0 | 2026-12-01 | MIT/Apache-2.0 | 1.95 | 2D plots for egui |
| egui_dock | 0.23.0 | 2026-12-02 | MIT | 1.95 | Dockable panels |
| egui_tiles | 0.19.0 | 2026-12-02 | MIT/Apache-2.0 | 1.95 | Tiling layout |
| egui_kittest | 0.38.1 | 2026-12-15 | MIT/Apache-2.0 | 1.95 | Headless widget tests (kittest 0.5.0) |
| egui_code_editor | 0.5.1 | 2026-12-11 | MIT | no-data | Numbered lines, syntax highlighting, auto-completion |
| egui_notify | 0.24.0 | 2026-10-30 | MIT | no-data | Toasts |
| egui-toast | 0.23.0 | 2026-11-21 | MIT | no-data | Toasts |
| egui-modal | 0.6.0 | 2024-12-21 | MIT | no-data | Modal dialogs |
| egui-file | 0.30.0 | 2026-12-08 | MIT | 1.85 | File dialogs |
| egui_commonmark | (0.25 used by arctic-launcher) | — | no-data | no-data | Markdown rendering for news/changelog feeds |
| iced_aw | 0.14.1 | 2026-04-27 | MIT | 1.88 | Extra widgets for iced |
| iced_table | 0.14.0 | 2026-05-19 | MIT | no-data | Table widget for iced |
| iced_plot | 0.6.0 | 2026-12-06 | MIT | no-data | GPU-accelerated plotting for iced |
| iced_wgpu | 0.14.0 | 2025-12-07 | MIT | 1.88 | wgpu renderer |
| iced_tiny_skia | 0.14.1 | 2026-09-06 | MIT | no-data | Software renderer |
| slint-build | 1.19.1 | 2026-11-24 | GPL-3/Royalty-free/Software | 1.95 | Compile `.slint` in build.rs |
| slint-viewer | 1.19.1 | 2026-11-24 | GPL-3/Royalty-free/Software | 1.95 | Live preview |
| tauri-plugin-updater | 3.0.0-alpha.3 | 2026-10-28 | Apache/MIT | 1.90 | Auto-update |
| tauri-plugin-single-instance | 3.0.0-alpha.3 | 2026-10-28 | Apache/MIT | no-data | Single instance |
| charming | 0.7.0 | 2026-12-10 | MIT/Apache-2.0 | 1.98.1 | Charts for egui (echarts-like) |
| plotters | 0.3.7 | 2024-09-08 | MIT | no-data | Backend-agnostic 2D plotting (bitmap/SVG) |
| ratatui | 0.30.2 | 2026-06-19 | MIT | 1.88 | Terminal UI (TUI), not GUI |
| tui-textarea | 0.7.0 | 2024-10-22 | MIT | 1.56.1 | Text area for ratatui |
| ropey | 2.0.0-beta.1 (stable 1.6.1) | 2025-08-02 | MIT/Apache-2.0 | 1.65 | Rope text buffer (stable 1.6.1 from 2023) |
| syntect | 5.3.0 | 2025-09-27 | MIT | no-data | Syntax highlighting |
| two-face | 0.5.3+bat-0.27.0 | 2026-11-28 | MIT/Apache-2.0 | 1.82 | Syntect asset helper |
| arboard | 3.7.0 | 2026-10-15 | MIT/Apache-2.0 | 1.71 | Clipboard |
| tray-icon | 0.28.0 | 2026-12-03 | MIT/Apache-2.0 | 1.92 | System tray |
| window-vibrancy | 0.8.1 | 2026-09-22 | Apache/MIT | 1.77 | Acrylic/mica/vibrancy |
| open | 5.4.5 | 2026-10-22 | MIT | 1.62 | Open URLs in browser |
| kittest | 0.5.0 | 2026-10-05 | MIT/Apache-2.0 | 1.95 | AccessKit-based UI testing |
| cargo-packager | 0.11.8 | 2025-11-27 | Apache/MIT | no-data | Cross-platform packager |
| cargo-bundle | 0.12.0 | 2026-09-20 | MIT/Apache-2.0 | no-data | macOS app bundles |
| cargo-wix | 0.3.9 | 2025-03-13 | MIT/Apache-2.0 | 1.70 | MSI installer |
| harfrust | 0.16.2 | 2026-11-27 | MIT | 1.85 | Text shaping |
| swash | 0.2.11 | 2026-12-14 | Apache/MIT | no-data | Font shaping/rasterisation |
| vello | 0.12.1 | 2026-12-07 | Apache/MIT | 1.89 | GPU 2D vector renderer |
| vello_cpu | 0.5.0 | 2026-12-07 | Apache/MIT | 1.89 | CPU renderer for vello |
| tiny-skia | 0.12.0 | 2026-02-02 | BSD-3-Clause | no-data | CPU 2D rasteriser |
| skia-safe | 0.159.0 | 2026-12-13 | MIT | 1.87 | Skia bindings (large native binary) |
| resvg / usvg | 0.51.0 | 2026-12-07 | Apache/MIT | 1.89 | SVG rasterisation |
| imaging_vello | 0.0.4 | 2026-12-14 | Apache/MIT | 1.92 | Image widget for Vello |
| glow | 0.18.0 | 2026-07-09 | MIT/Apache/Zlib | no-data | OpenGL loader (egui glow backend) |
| raw-window-handle | 0.6.2 | — | Apache/MIT | no-data | Window handle interop |
| wry | 0.58.2 | 2026-11-26 | Apache/MIT | 1.92 | WebView binding (Tauri/Dioxus) |
| tao | 0.38.0 | 2026-11-24 | Apache/MIT | 1.92 | Windowing for Tauri |
| taffy | 0.17.0 | 2026-12-16 | MIT | 1.85 | Flex/grid layout (GPUI, Floem, Dioxus Native) |
| cosmic-text | 0.19.0 | 2026-04-22 | MIT/Apache-2.0 | 1.89 | Text layout (iced) |
| parley | 0.14.0 | 2026-12-02 | Apache/MIT | 1.96 | Text layout (Xilem/Masonry) |
| accesskit | 0.25.2 | 2026-10-25 | MIT/Apache-2.0 | 1.87 | Accessibility tree |
| accesskit_winit | 0.34.3 | 2026-12-06 | Apache-2.0 | 1.87 | AccessKit + winit adapter |
| wgpu | 31.0.1 | 2026-12-05 | MIT/Apache-2.0 | 1.87 | GPU abstraction |
| winit | 0.31.0-beta.5 | 2026-12-08 | Apache-2.0 | 1.88 | Windowing (beta) |
| rfd | 0.18.0 | 2026-11-07 | MIT | 1.92 | Native file dialogs |
| muda | 0.22.3 | 2026-12-17 | Apache/MIT | 1.92 | Native menus |
| gpui-component | 1.0.0 | 2026-12-14 | Apache-2.0 | no-data | 60+ desktop UI components (longbridge/gpui-kit) |
| gpui_platform | 0.3.0 | 2026-12-09 | Apache-2.0 | no-data | GPUI platform abstraction |
| freya | 0.6.0-alpha.5 / 0.5.4 | 2026-12-13 / 2026-11-22 | MIT | no-data | Skia GUI, own model |

Notes:
- `ropey` stable is 1.6.1 (2023); 2.0 has only been beta since 2025-08. Do not plan on 2.0.
- `egui_extras` `TableBuilder` methods: `new`, `column`, `columns`, `header`, `body`, `resizable`, `striped`, `animate_scrolling`, `drag_to_scroll`, `max_scroll_height`, `min_scrolled_height`, `scroll_to_row`, `stick_to_bottom`, `vscroll`, `cell_layout`, `cell_margin`, `edge_margin`, `auto_shrink`, `sense`, `id_salt`. `[WEB]` docs.rs 0.38.1.
- Slint standard widgets confirmed: `StandardTableView`, `TabWidget`, `TextEdit`, `TextInput`, `ListView`, `ScrollView`, `ComboBox`, `Spinner`, `ProgressIndicator`, `Button`, `Slider`, `CheckBox`. `[WEB]` docs.slint.dev overview.

---

## 8. Fit for our current Win32 GDI launcher

Current state `[LOCAL]`: `crates/ojbs-launch/src/gui/` is 15 files, ~1.0 MB of Rust source —
`app.rs` 481,781 B, `profiles.rs` 90,764, `worker.rs` 74,035, `servers.rs` 63,402, `win32.rs`
54,520, `config.rs` 47,459, `accounts.rs` 43,614, `render.rs` 38,167, `lunar_assets.rs` 36,623,
`single_instance.rs` 29,417, `launch_options.rs` 17,874, `theme.rs` 11,907, `integration.rs` 11,106,
`versions.rs` 7,332, `mod.rs` 2,222. Assets: 657 extracted Lunar UI files under
`crates/ojbs-launch/assets/lunar-ui/`. Parity target: 71 features (`research/85`). Dependencies:
`serde`, `serde_json`, `ureq 2`, `ojbs-decomp`, `ojbs-accounts`, and Windows `0.58` (GDI, DWM,
DataExchange, ...). No GUI crate in the tree today.

| Option | What changes | What stays | Risk | Fit |
|---|---|---|---|---|
| **Tauri 2** launcher shell | New React/TS/CSS frontend reproducing Lunar's Electron UI; Tauri commands call existing `accounts/profiles/servers/config/versions/worker` modules | All Rust backend logic; 657 Lunar assets reused in the frontend | WebView2 runtime on Win10; IPC surface; two-language codebase; large frontend rewrite | Best visual parity with Lunar (`research/124`), proven by Modrinth App and 4+ MC launchers |
| **egui** rewrite of `gui/` | `render.rs`/`app.rs` draw+input becomes `eframe::App::update`; theme mapped from `theme.rs`; `lunar_assets` images via `egui_extras` loaders | Data modules and `win32.rs` helpers (single instance, DWM bits) | Immediate-mode look differs from React/Panda CSS; re-authoring ~1 MB UI code; CJK font must be bundled | Best pure-Rust cost/benefit; glow backend avoids wgpu surface issues; DarkClient precedent for 1.8.9 overlay |
| **Slint** rewrite of `gui/` | New `.slint` screens + callbacks into existing modules; `slint-build` in build.rs | Data modules | GPL-3.0-only unless royalty-free/software licence obtained; DSL learning curve | Strong if licence cleared; best accessibility; software renderer fallback |
| **iced** rewrite | Elm `update`/`view` over existing state | Data modules | No accessibility; stable release a year old; master churn (wgpu+vello-cpu defaults) | Medium; QuantumLauncher shows it works but at cost of a11y |
| **GPUI** rewrite | Entity/element model, vendor a text input | Data modules | Pre-1.0 churn, poor benchmark, no a11y in surveys | Only if we want Zed's stack specifically |
| **Dioxus desktop** | WebView frontend in RSX; same WebView2 trade-off as Tauri with fewer production launchers | Data modules | Blitz alpha not v1-ready; WebView path loses to Tauri on ecosystem | Low-medium |
| **Floem / Makepad / Xilem** | full rewrite | — | Stale/broken IME+a11y / memory+no-a11y / experimental | Not for v1 |

**Recommendation `[INFERRED]`:** if the goal is "looks and behaves like Lunar's launcher", Tauri 2
with the extracted Lunar UI assets is the shortest path to parity (Lunar itself is Electron+React;
Tauri is the Rust-native WebView equivalent). If the goal is a single pure-Rust binary with no
WebView2 dependency and small size, egui/eframe with the `glow` backend is the shortest path, and
it reuses the same framework we would use for the overlay config tool. Slint is the fallback if
the licence is acceptable and accessibility is a hard requirement.

---

## 9. Overlay config tool / in-game overlay considerations

- **Existing precedent** `[WEB]` `research/99`: `TheDarkSword/DarkClient` embeds egui 0.29 + eframe
  0.29 + `jni 0.21` inside a 1.8.9 injection client. So egui has already been driven from a Java
  1.8.9 client through JNI, and it is the only framework in this survey with a confirmed 1.8.9
  in-client precedent.
- **Two architectures for the config tool** `[INFERRED]`:
  1. **External always-on-top overlay window** (separate process): eframe + glow (or iced tiny-skia
     / Slint software) with `WS_EX_LAYERED | WS_EX_TRANSPARENT`-style click-through toggled per
     config mode. Keeps the game's GL context and 1.8.9 pixels untouched (`intel-future-gl-rendering`
     contract); no JNI dependency in the UI.
  2. **In-JVM embedded** (DarkClient-style): egui rendered into the game's window via JNI/GL hook.
     Higher coupling, risks the 1.8.9 GL state contract, only worth it if the config UI must live
     inside the game's own framebuffer.
- **Framework requirements for an overlay**: immediate-mode or trivial state sync (egui wins),
  tiny binary (egui 5.51 MiB / Makepad 5.81 MiB), no accessibility requirement (screen reader is
  irrelevant over a game), custom drawing Yes, keyboard focus + text input for search fields and
  hotkey capture (egui text input has undoer + IME types; bundle a CJK font if needed).
- **Avoid wgpu-only overlays on Windows** `[WEB, third-party]`: GoldStrikeArch's 14
  `FailedToCreateSurfaceForAnyBackend` failures hit egui/xilem/floem apps; glow or DX12-pinned
  backends are the safe paths. An overlay injected into a GL 2.1 game context should prefer the
  glow/OpenGL path anyway.
- **Charts**: `egui_plot` 0.39.0 or `charming` 0.7.0 (egui) for FPS/ping/memory telemetry;
  `iced_plot` 0.6.0 if iced. **Text editor**: `egui_code_editor` 0.5.1 or `TextEdit::code_editor`
  for JSON config editing; `syntect 5.3.0` + `two-face 0.5.3` for highlighting. **Tables**:
  `egui_extras::TableBuilder` (resizable, striped, stick_to_bottom) for mod/profile lists.

---

## 10. Migration cost summary (estimates, [INFERRED])

| Target | egui | Slint | Tauri 2 | iced | Dioxus desktop | GPUI |
|---|---|---|---|---|---|---|
| Effort to 71-feature launcher parity | 4–8 dev-weeks | 5–9 dev-weeks | 8–14 dev-weeks | 6–10 dev-weeks | 8–14 dev-weeks | 10–16 dev-weeks |
| New language/tooling to learn | none (Rust only) | `.slint` DSL + build.rs | TS/React/CSS + Tauri CLI | none | RSX/CSS + WebView | GPUI entity model + vendor text input |
| Binary / runtime footprint | ~5.5 MiB, no runtime | ~11.4 MiB | ~3–10 MiB + WebView2 runtime | ~8.2 MiB | WebView2 runtime | ~13–21 MiB |
| Accessibility risk | medium (partial) | **low (best)** | low (WebView2) | **high (none)** | low-medium | high (none in tests) |
| Windows renderer risk | low with glow | low (femtovg/software) | n/a (WebView2) | low with tiny-skia | n/a | medium (DX11) |
| 1.8.9 overlay reuse | **yes (DarkClient precedent)** | no precedent | no | no | no | no |

These are desk estimates from the file sizes in section 8 and the 71-feature matrix; no prototype
was built in this session.

---

## 11. Minecraft-adjacent examples (full list with URLs)

**egui / eframe**
- https://github.com/brksfrb/arctic-launcher — 46 stars, GPL-3.0, eframe 0.36.2, glow + accesskit + links + wayland/x11, egui_extras file/image, egui_commonmark 0.25.
- https://github.com/DemonZ-Development/Monoryx — eframe 0.32, glow.
- https://github.com/SturdyFool10/vertexlauncher — egui, 8 stars.
- https://github.com/TheDarkSword/DarkClient — 1.8.9 injection client, egui 0.29 + eframe 0.29 + jni 0.21 (per `research/99`).
- https://github.com/star-ges/omacraft , https://github.com/dkjsiogu/cairn , https://github.com/WangSimiao2000/MiaoMinecraftLauncher , https://github.com/bemegaaaa/astucy

**iced**
- https://github.com/Mrmayman/quantumlauncher — 197 stars, GPL-3.0, iced 0.13 (wgpu, tiny_skia, auto_update; release opt-level "s", lto, strip, panic abort).
- https://github.com/swiftforyou/SwiftLauncher — 29 stars, iced =0.13.1 (advanced, svg, tokio, image, lazy, markdown, highlighter).

**Slint**
- https://github.com/hensito701/espectral-client — 6 stars, GPL-3.0.
- https://github.com/CrabMCC/CrabMC , https://github.com/BYlbyshik/ImLauncher , https://github.com/NeutrinoMCL/Neutrino-Minecraft-Launcher , https://github.com/xwwerz/horizon-offline-launcher , https://github.com/neerajsunil/axi-launcher , https://github.com/b3nzobash/altherra-launcher , https://github.com/WuLiangXY/Daybreak-Craft-Launcher

**Tauri**
- https://github.com/modrinth/code (apps/app, Modrinth App; `tauri` script, `@tauri-apps/cli` 2.12.0)
- https://github.com/millida/launcher — 1,232 stars, Tauri 2 (wry, compression, tray-icon) + React 19 + Vite 8 + `@tauri-apps/api` ^2.11.1.
- https://github.com/Axolotl-Launcher/Axolotl — 1,011 stars, tauri 2.8.5 + deep-link, dialog, fs, http, opener, os, single-instance, updater, window-state.
- https://github.com/UNIkeEN/SJMCL — 856 stars, `@tauri-apps/api` ^2.12.2 + Next 16.3.
- https://github.com/CesarGarza55/OpenLauncher — React + Tauri 2.
- https://github.com/louis-e/arnis — 19,098 stars, MC world generator.
- https://github.com/SoulFireClient (142 stars), https://github.com/MegalithOfficial/basalt-launcher (105 stars).

**GPUI**
- https://github.com/EdwinZhanCN/LumilioCL — 19 stars, AGPL-3.0, `gpui-pre` 0.3.7 + gpui-component 0.7.0 + gpui-kit 0.7.0; CPU layout/shaping/painting every frame; 20-row Discover page 76 ms/frame unoptimized vs 6 ms optimized.
- https://github.com/Profiidev/proton — gpui-kit 0.8.0, v0.3.3.
- https://github.com/Chlna6666/Better-Minecraft-Bedrock-Launcher — migrated from Tauri/React to GPUI.
- https://github.com/BX-Team/Riven , https://github.com/QuadrantMC/quadrant-gpui , https://github.com/OmarAfet/Redstonium , https://github.com/ChroloxPC/RustxCraft , https://github.com/oreyard/oreyard , https://github.com/Guibi-dev/Nylium , https://github.com/SwiftServers-org/companion

**Freya**
- https://github.com/Polyfrost/OneLauncher — 444 stars, GPL-3.0-only, v2.16.0, freya 0.5.4 + accesskit =0.25.2.

**Floem / Dioxus / Xilem / Makepad**
- No Minecraft launcher or client found in this session (`no-data`). Floem search returned 0; GitHub search API was rate-limited for the rest; web searches surfaced none.

---

## 12. Ranked top-10 adoption list

Ranked for the two targets together (launcher parity + overlay config tool), weights: parity path
0.40, pure-Rust fit/size 0.20, accessibility/IME 0.15, Windows renderer risk 0.15, ecosystem
evidence 0.10.

| # | Choice | Why it ranks here | Where it fits | Main cost / caveat |
|---|---|---|---|---|
| 1 | **Tauri 2.13.1** + React/TS frontend + existing Rust modules as commands | Only stack with production Minecraft-launcher proof (Modrinth, millida, Axolotl, SJMCL); matches Lunar's Electron+React+CSS model 1:1; reuses the 657 extracted Lunar UI assets | Launcher | WebView2 runtime on Win10 1803+; IPC/cross-language friction; 8–14 dev-weeks [INFERRED] |
| 2 | **egui 0.38.1 / eframe (glow backend)** | Smallest binary (5.51 MiB), lowest RSS (94.72 MiB), pure Rust, immediate mode, undoer + IME types, DarkClient 1.8.9 precedent; glow avoids wgpu Windows surface failures | Launcher (pure-Rust path) + **overlay config tool** | Visual parity with Lunar's React/Panda CSS requires custom theming; bundle CJK font; partial a11y |
| 3 | **Slint 1.19.1** | Best accessibility in Windows survey (Narrator perfect), IME good, live preview, software renderer fallback, declarative model close to component UI | Launcher if licence OK | GPL-3.0-only OR royalty-free 2.0 OR software 3.0 — legal check; 11.42 MiB |
| 4 | **egui_extras + egui_plot + egui_code_editor + egui_kittest** | Completes egui into a launcher/overlay toolkit: TableBuilder tables, plots, code editor, headless tests | Both | Keep versions locked to egui 0.38.1 (egui_plot 0.39.0, egui_dock 0.23.0, egui_tiles 0.19.0) |
| 5 | **iced 0.14.0 (tiny-skia or wgpu)** | Clean Elm architecture, table/markdown/image/time-travel features, two MC launchers prove it; tiny-skia avoids wgpu risk | Launcher alternative | No accessibility (issue #552, RFC 0021, PR #3111 draft); stable release a year old; 0.15-dev churn |
| 6 | **Dioxus 0.7.10 stable (desktop WebView) / watch 0.8 Blitz** | RSX components + WebView2 = browser-grade IME/a11y; 0.8 Blitz native still alpha | Launcher if we want Rust-only frontend | Dev pace slowed per 2026 survey; WebView path strictly weaker than Tauri; native alpha 17.55 MiB / 188.83 MiB RSS |
| 7 | **Tauri plugins** (updater, single-instance, tray, deep-link, window-state, dialog, fs, http, opener, os) + `tauri-specta` | Covers the non-UI launcher features we already hand-rolled in `single_instance.rs`, `integration.rs`, `worker.rs` | Launcher | Some plugins still 3.0.0-alpha.3 (updater, single-instance) |
| 8 | **Xilem/Masonry 0.5.0 + Parley + Vello + AccessKit** | Track-only: linebender stack is the future of pure-Rust text + vector rendering; AccessKit a11y and IME already work at Masonry level | Watch list | Experimental; CJK text-input font gap in Xilem; wgpu Windows surface risk; no MC apps found |
| 9 | **GPUI 0.3.0 + gpui-component 1.0.0** | Zed's stack, AccessKit dep, DX11 backend, growing MC-launcher community (LumilioCL, proton, BMCBL, Riven) | Watch list | Pre-1.0, no stdlib text input, 44.93 ms frame-gap p95, no a11y in surveys, CPU layout cost per LumilioCL |
| 10 | **Freya 0.5.4** (only if OneLauncher-style Skia UI is desired) | One real MC launcher (OneLauncher 444 stars) proves it ships; Skia rendering, IME works | Watch list | 24.84 MiB, screen reader cannot recognize content, 0.6-alpha broke away from Dioxus |

Not ranked: **Floem** (release 2 years stale, IME/a11y broken in tests), **Makepad** (352 MiB RSS,
no a11y tree, partial IME, docs mismatch), **iced accessibility** as a v1 requirement.

---

## 13. Gaps and no-data

- GitHub REST API was rate-limited for most of this session (reset epoch 1797722069); star counts
  quoted are from earlier successful calls. Some repo checks (Xilem, Makepad, Dioxus MC launchers)
  are `no-data` rather than confirmed zero.
- `gpui` README at `raw.githubusercontent.com/zed-industries/zed/main/crates/gpui/README.md`
  returned 404; GPUI renderer/API facts come from crates.io metadata, docs.rs and third-party
  surveys.
- Xilem MSRV mismatch: crates.io 1.100 vs README 1.96 — not resolved.
- Slint `TextInput`/`TextEdit` reference pages under `docs.slint.dev/latest/docs/slint/reference/`
  returned 404 for the exact paths tried; widget list confirmed from the reference overview and
  the material std-widgets source instead.
- `egui` undo/redo: confirmed via `TextEditState::undoer`/`TextEditUndoer` in 0.38.1 state.rs;
  default keybinding behaviour (Ctrl+Z/Ctrl+Y) was not traced in this session.
- Tauri binary size and memory are not in the areweactuallyguiyet corpus; quoted third-party
  figures are ranges, not measured here.
- No prototype was built; migration cost figures are desk estimates from file sizes and the
  71-feature matrix.
