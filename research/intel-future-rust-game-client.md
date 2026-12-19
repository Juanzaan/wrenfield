# Future Rust game client: stack, protocol crates, clients, and what to adopt next

**Date:** 2026-12-19. **Scope:** web + docs.rs + crates.io + GitHub raw only; no binaries executed, no files outside this dossier written, no `crates/`, `java/` or existing `research/*.md` touched.
**Method:** crates.io API (`/api/v1/crates/<name>`), docs.rs pages, GitHub raw README/Cargo.toml/changelog, GitHub search API. All values fetched 2026-12-19 unless stated. Local toolchain per `research/99`: `cargo 1.100.1 (3acc79c0c 2026-11-05)`.

**Tags:** `[WEB]` = read this pass from the URL named in Sources; `[LOCAL]` = read from this repo or an existing dossier; `[INFERRED]` = my reading for this repo, not stated by a source; `no-data` = searched, nothing found.

**Avoids duplication:** `research/99-intel-rust-ecosystem.md` already holds the crate version/license/download table and the per-client crate stack as of 2026-12-18. `research/39-rust-minecraft-client-architecture.md` holds Pomme/Horizon/Cinnabar/Azalea/Valence/Pumpkin architecture and 1.8.9 effort. `research/122-rust-port-architecture.md` holds Track A vs Track B and the 24-36+ dev-month verdict. `research/89-intel-oss-clients.md` holds the OSS 1.8.9 client inventory. `research/118-intel-1889-networking-internals.md` holds the protocol 47 wire details. This file adds: current API signatures/constants, the runtime/netcode/audio/asset-pipeline evaluation, protocol-crate status as of today, published performance numbers (or `no-data`), explicit mapping to `ojbs-proto` / `ojbs-render` / `ojbs-hud`, and a ranked top-10.

---

## 0. TL;DR

1. **The 1.8.9 Rust clients have converged on one stack:** `wgpu 30/31` + `winit 0.30` + `glam` + `bytemuck` + `rayon` + `cpal`/`lewton` (Mako) or `kira` with the `cpal` feature + own `lewton` (Aero), plus `hecs 0.11` (Aero) or no ECS (Mako), `tracing 0.1` (Aero), `zip`/`flate2` (zlib-rs). Mako and Aero are the only live full 1.8.9 Rust clients and both are GPL-3.0. `[WEB]` (manifests below)
2. **Current crate lines (2026-12-19):** `wgpu 31.0.1` (MIT OR Apache-2.0, MSRV 1.87, 2026-12-05), `winit 0.30.13` (Apache-2.0, MSRV 1.88), `hecs 0.11.4` (MIT OR Apache-2.0, MSRV 1.81), `bevy_ecs 0.20.1` (MIT OR Apache-2.0, MSRV 1.95), `tracing 0.1.45` (MIT, MSRV 1.71), `notify 9.0.1` (CC0-1.0, MSRV 1.91), `kira 0.12.6`, `rodio 0.23.0` (MSRV 1.87), `renet 2.0.1`, `bevy_replicon 0.45.11`, `naia 0.24`. All MSRVs fit the local 1.100.1 toolchain. `[WEB]`
3. **No netcode crate fits Minecraft 1.8.9.** `laminar`, `naia`, `renet`, `bevy_replicon` are UDP/message/replication layers for server-authoritative games; protocol 47 is a TCP length-prefixed frame stream with zlib compression, AES-128-CFB8 and RSA handshake. `ojbs-proto` already owns that wire; relevance is only a hypothetical custom transport or integrated server. `[WEB]` + `[INFERRED]`
4. **`laminar 0.5.0` is abandoned:** last publish 2021-05-06; repo `amethyst/laminar` last push 2023-10-18. `[WEB]`
5. **No 1.8.9 client uses `bevy_asset`.** Mako, Aero, RustCraft and Leafish each write their own resource-pack loader (`zip` + `flate2` + `image`/`image-webp`). `bevy_asset 0.20.1` is Bevy-App coupled and MSRV 1.95; it is the wrong tool for `ojbs-render`'s custom atlas/WebP/mcmeta pipeline. `notify 9.0.1` is useful only as a dev hot-reload watcher. `[WEB]` + `[INFERRED]`
6. **`rodio 0.23.0` is mid-rewrite** ("under documented", tracking issue #901) and pulls `cpal 0.18` + `Symphonia` (MPL-2.0) by default; `kira 0.12.6` is what Aero uses (cpal backend only, own `lewton` decode); Mako uses `cpal 0.18` + `lewton 0.10` directly. For 1.8.9 OGG Vorbis playback, `cpal` + `lewton` is the smallest surface; `kira` is the choice if mixer/tweens/clock/spatial are needed. `[WEB]`
7. **Protocol crates are all latest-version or server-side, none targets 1.8.9 as a shipped crate:** `azalea-protocol 0.17.0+mc26.4` (crates.io; workspace `0.17.0+mc26.4.1`; only 26.4.1, MIT), `valence_protocol` workspace `0.2.0-alpha.1+mc.1.20.1` (crates.io stale at `0.0.1`, MIT), `pumpkin-protocol` workspace `0.3.0+26.4.1-26.70` (GPL-3.0, not on crates.io), `craftflow-protocol 0.1.0` (not on crates.io, MPL-2.0 repo, has a `no-v47` feature so it includes protocol 47, but unreleased/1-star). `ojbs-proto` remains the only protocol-47 codec we own. `[WEB]` + `[INFERRED]`
8. **Azalea is a bot/client framework, not a renderer:** version `0.17.0+mc26.4.1`, MIT, `bevy_ecs 0.20.1`, `tokio 1.54`, no graphics (explicit non-goal), current MC version only, no 1.8.9. `[WEB]`
9. **RustCraft (RustCraftMC/RustCraft-Public) is a real 1.8.9 Rust client but does not use wgpu:** custom Vulkan + D3D12 renderer, protocol 47, Lua scripting, Windows/Linux; GitHub reports `NOASSERTION` license (no license file detected). Other "RustCraft" repos are unrelated voxel engines/clones. `[WEB]`
10. **Published performance numbers are thin:** Mako claims ~1.7 s to main menu and about half the memory of a Java client on its test laptop, plus 1,400+ differential scenes; Aero claims 60 TPS PvP mode movement/knockback within 1% of original, PGO, no FPS numbers. No published wgpu 31, hecs vs bevy_ecs, renet/naia/replicon, RustCraft, Leafish or Azalea benchmarks found — `no-data`. `[WEB]`
11. **Recommendation:** stay on Track A (1:1 on 1.8.9 via JVMTI, per `research/122`). Adopt `tracing` now; `cpal + lewton` if/when audio playback lands; keep `ojbs-proto` and ignore netcode crates; keep `ojbs-render` CPU/WebP/atlas path and treat `wgpu 31 + winit 0.30 + glam + bytemuck + hecs 0.11` as a Track B R&D prototype stack only. `[INFERRED]`
12. **Repo baseline unchanged:** 12 workspace members, edition 2021, no `wgpu`/`winit`/`hecs`/`bevy_ecs`/`tracing`/`tokio` dependency; `ojbs-render` is pure CPU (`fontdue`, vendored `image-webp`, serde), `ojbs-hud` is Win32 GDI (`windows 0.58`), `ojbs-proto` is blocking `std::net` + `flate2`/`ureq 2`. `[LOCAL]`

---

## 1. Repo baseline and the gap this dossier fills

`[LOCAL]` root `Cargo.toml`: workspace members `ojbs-core, ojbs-hud, ojbs-accounts, ojbs-decomp, ojbs-launch, ojbs-agent, ojbs-cosmetics, ojbs-render, ojbs-proto, ojbs-replay, ojbs-apollo-mock, tools/native-bench`; edition 2021; release `opt-level = 3`, `lto = "thin"`, `codegen-units = 1`, `strip = true`.

| Crate | Current dependencies (Cargo.toml) | Role | Native-client gap |
|---|---|---|---|
| `ojbs-proto` | `flate2 1`, `getrandom 0.2`, `serde 1`, `serde_json 1`, `ureq 2` | Protocol 47 wire: varint, framing, handshake/status/login/play packets, compression, crypto, capture/import, mock server, world | No async runtime, no DNS SRV, no MSA login (owned by `ojbs-accounts`), no renderer/game state |
| `ojbs-render` | `fontdue 0.9`, vendored `image-webp`, `serde 1`, `serde_json 1` | CPU-only WebP decode to RGBA8, `.mcmeta` animation slicing, atlas, models (gecko/molang/obj/bobj), skin, cloth, font, preview | No GPU, no window, no wgpu, no zip/resource-pack loader, no sound |
| `ojbs-hud` | `ojbs-core`, `serde_json 1`, `fontdue 0.9`, `windows 0.58` (GDI, HiDPI, input, messaging) | External Lunar-style Win32 HUD overlay, Lunar chrome/fonts, editor, canvas | Win32 GDI only; no wgpu/winit; no audio |
| `ojbs-core` | `serde 1`, `serde_json 1` | Platform-free module registry, config, input/keys, game state, Lunar import, sound model, server mappings, waypoints | No ECS, no physics/tick loop, no audio output, no tracing |

`research/99` already tabulates every crate version on crates.io as of 2026-12-18; this dossier only states versions where they changed or where an API/constant is needed for the decision.

---

## 2. Runtime stack: window, GPU, ECS, logging, assets, audio

### 2.1 `wgpu 31.0.1` — GPU abstraction

**Version/licence:** `31.0.1`, `MIT OR Apache-2.0`, MSRV `1.87.0`, crates.io publish `2026-12-05`; CHANGELOG dates `v31.0.1` and `v31.0.0` at `2026-12-04`; repo `gfx-rs/wgpu`, 18,866 stars, Apache-2.0, last push 2026-12-19. `[WEB]`

**Default features (crates.io):** `std, dx12, metal, gles, vulkan, wgsl, webgpu`. Other features observed: `angle`, `counters`, `drm`, `exhaust`, `fragile-send-sync-non-atomic-wasm`, `glsl`, `noop`, `serde`, `spirv`, `static-dxc`, `strict_asserts`, `trace`, `vulkan-portability`, `web`, `webgl`. `[WEB]`

**Exact API (docs.rs 31.0.1):**

```rust
// Instance::new(desc: InstanceDescriptor) -> Self
let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::default());

// Instance::request_adapter(&self, options: &RequestAdapterOptions<'_, '_>)
//     -> impl Future<Output = Result<Adapter, RequestAdapterError>>
let adapter = instance.request_adapter(&wgpu::RequestAdapterOptions::default()).await?;

// Adapter::request_device(&self, desc: &DeviceDescriptor<'_>)
//     -> impl Future<Output = Result<(Device, Queue), RequestDeviceError>>
let (device, queue) = adapter
    .request_device(&wgpu::DeviceDescriptor {
        default_queue: Default::default(), // new in 31
        ..Default::default()
    })
    .await?;

// Instance::create_surface<'window>(&self, target: impl Into<SurfaceTarget<'window>>)
//     -> Result<Surface<'window>, CreateSurfaceError>
let surface = instance.create_surface(window)?;
```

- `InstanceDescriptor` fields (31.0.1): `backends: Backends`, `flags: InstanceFlags`, `memory_budget_thresholds: MemoryBudgetThresholds`, `backend_options: BackendOptions`, `display: Option<Box<dyn WgpuHasDisplayHandle>>`; constructors `new_with_display_handle`, `new_with_display_handle_from_env`, `new_without_display_handle`, `new_without_display_handle_from_env`, builders `with_display_handle`, `with_env`. `[WEB]`
- `Backends` constants: `VULKAN`, `GL`, `METAL`, `DX12`, `BROWSER_WEBGPU`, `NOOP`, `PRIMARY`, `SECONDARY`; methods `from_env`, `from_comma_list`, `from_name`, `iter`. DX12 is supported on Windows 10+; GL on Windows via native OpenGL or ANGLE; Vulkan on Windows/Linux/Android and macOS/iOS via Vulkan Portability. `[WEB]`
- `Limits` associated functions: `defaults()`, `downlevel_defaults()`, `downlevel_webgl2_defaults()`, `unlimited()`, plus `using_alignment`, `using_minimum_supported_*`, `or_better_values_from`, `or_worse_values_from`. `[WEB]`
- `Adapter::request_device` panics if called twice on the same adapter, if requested features are unsupported, if requested limits exceed the adapter, or if required features are missing. `[WEB]`

**Breaking changes in 31 (relevant to a renderer port):** `parking_lot` feature removed (always `parking_lot` via `wgpu-sync` when `std`); Metal surfaces advertise `CompositeAlphaMode::PreMultiplied`; `DeviceDescriptor` gains `default_queue`; `TEXTURE_COMPONENT_SWIZZLE` feature and `swizzle` field in `TextureViewDescriptor`; `BufferView` blocks unmapping of `Buffer` on native; `get_mapped_range`/`get_mapped_range_mut` must match `MapMode`; `Queue::submit` returns `Option<SubmissionIndex>`; `TextureDescriptor` gains `texture_binding_view_dimension` and new downlevel flag `ARBITRARY_BINDING_VIEW_DIMENSIONS`; DXGI swapchain for Vulkan on Windows. `[WEB]`

**Fit:** Aero pins `wgpu 30.0` with a vendored patched `wgpu-hal`; Mako pins `wgpu 30.0.1`; RustCraft uses custom Vulkan/D3D12 (not wgpu); Leafish uses `glow 0.13`; Azalea has no graphics. `wgpu 31.0.1` is the current line for any new Track B renderer. No official benchmark numbers in the changelog; `no-data` for wgpu 31 performance. `[WEB]`

### 2.2 `winit 0.30.13` — window and input

**Version/licence:** `0.30.13`, `Apache-2.0`, MSRV `1.88`, publish `2026-12-08`, repo `rust-windowing/winit` 6,354 stars. `[WEB]`

**Exact API (docs.rs 0.30.13):**

```rust
pub trait ApplicationHandler<T: 'static = ()> {
    // required
    fn resumed(&mut self, event_loop: &ActiveEventLoop);
    fn window_event(&mut self, event_loop: &ActiveEventLoop, window_id: WindowId, event: WindowEvent);
    // provided
    fn new_events(&mut self, event_loop: &ActiveEventLoop, cause: StartCause) {}
    fn user_event(&mut self, event_loop: &ActiveEventLoop, event: T) {}
    fn device_event(&mut self, event_loop: &ActiveEventLoop, device_id: DeviceId, event: DeviceEvent) {}
    fn about_to_wait(&mut self, event_loop: &ActiveEventLoop) {}
    fn suspended(&mut self, event_loop: &ActiveEventLoop) {}
    fn exiting(&mut self, event_loop: &ActiveEventLoop) {}
    fn memory_warning(&mut self, event_loop: &ActiveEventLoop) {}
}
```

```rust
let event_loop = winit::event_loop::EventLoop::new()?; // alias of EventLoop::builder().build()
let mut app = App::default();
event_loop.run_app(&mut app)?;
// in resumed(): event_loop.create_window(Window::default_attributes().with_title("..."))
```

- `EventLoop::new()` returns `Result<EventLoop<()>, EventLoopError>`; `run_app(&mut app)` is the 0.30 entry point (replacing the old `event_loop.run` closure style). `EventLoop<T>` has `builder`, `new`, `with_user_event`, `create_proxy`, `create_window`, `run`, `run_app`, `set_control_flow`, `listen_device_events`. `[WEB]`
- The `resumed` docs recommend creating the window/graphics context only after the first `Resumed` event; handle repeated `Suspended`/`Resumed` pairs gracefully. `[WEB]`
- Both Mako (`winit 0.30.13`) and Aero (`winit 0.30`) are already on this API; Leafish is on `winit 0.29` with `rwh_05`/`rwh_06`-era raw-window-handle. `[WEB]`

### 2.3 `hecs 0.11.4` vs `bevy_ecs 0.20.1`

| | `hecs 0.11.4` | `bevy_ecs 0.20.1` |
|---|---|---|
| Licence | MIT OR Apache-2.0 | MIT OR Apache-2.0 |
| MSRV | 1.81 | **1.95** |
| Publish | 2026-12-14 | 2026-10-28 |
| Repo | `Ralith/hecs` 1,405 stars; 796,647 downloads | `bevyengine/bevy` 50,616 stars |
| API surface | `World::new()`, `world.spawn((123, true, "abc"))`, `world.query_mut::<(&mut i32, &bool)>()`, `world.get::<&i32>(a)` | Full Bevy app/schedule/plugin ecosystem; Azalea uses `bevy_app`/`bevy_ecs`/`bevy_tasks`/`bevy_time 0.20.1` with `bevy_ecs` feature `multi_threaded` |
| Storage | Archetypal columnar groups (README) | Archetypal; change detection, schedules, reflection, observers/triggers via Bevy ecosystem |
| Used by | Aero (`hecs = "0.11"`), with `slotmap 1` for arena handles | Azalea (`0.20.1`); Leafish (`0.13`); Valence workspace (`0.14.2`, old); bevy_replicon requires Bevy 0.20 |
| Fit | Lightweight world/entity store for a native client; no Bevy coupling | Only if the whole Track B client is built on Bevy; MSRV 1.95 raises the toolchain floor |

`hecs` README gives no performance numbers; `bevy_ecs` docs give none either. Community benchmark tables are not authoritative; `no-data` for official comparative numbers. `[WEB]` + `no-data`

### 2.4 `tracing 0.1.45` + `tracing-subscriber 0.3.24`

**Version/licence:** `tracing 0.1.45` MIT, MSRV `1.71.0`, publish `2026-12-14`; `tracing-subscriber 0.3.24` MIT, publish `2026-12-14`; repo `tokio-rs/tracing` 7,103 stars. `[WEB]`

**API:** scoped structured spans/events/subscribers; `tracing::span!(Level::TRACE, "my_span")`; `#[tracing::instrument]`; subscriber setup via `tracing_subscriber::fmt::init()` or `tracing_subscriber::fmt().with_max_level(tracing::Level::TRACE).finish()`; 0.2.x lives on an unreleased branch. `[WEB]`

**Fit:** Aero already uses `tracing 0.1` + `tracing-subscriber 0.3` with `env-filter`; Azalea uses `tracing 0.1.44`; CraftFlow workspace uses `tracing 0.1.40`. Mako uses `log` + `env_logger`; Leafish uses `log`. Our crates currently have no tracing; adopting it is additive and MSRV-safe. `[WEB]`

### 2.5 Asset pipeline: `bevy_asset 0.20.1` and `notify 9.0.1`

**`bevy_asset 0.20.1`** (MIT OR Apache-2.0, MSRV 1.95, publish 2026-10-28; features `asset_processor, embedded_watcher, file_watcher, http, https, multi_threaded, trace, watch, web_asset_cache`). `AssetPlugin` fields: `file_path: String`, `processed_file_path: String`, `watch_for_changes_override: Option<bool>`, `use_asset_processor_override: Option<bool>`, `mode: AssetMode`, `meta_check: AssetMetaCheck`, `unapproved_path_mode: UnapprovedPathMode`. Watch is off by default unless the `watch` feature is set or a watcher feature such as `file_watcher` is enabled; `AssetMode::Processed` vs `Unprocessed` selects the asset workflow. `[WEB]`

**`notify 9.0.1`** (CC0-1.0, MSRV `1.91`, edition 2024, publish 2026-12-19; repo `notify-rs/notify` 3,507 stars; `notify-types` MIT/Apache-2.0). Windows backend: `ReadDirectoryChangesW`; Linux/Android inotify; macOS FSEvents; polling fallback. `Watcher` trait:

```rust
pub trait Watcher {
    fn new<F: EventHandler>(event_handler: F, config: Config) -> Result<Self> where Self: Sized;
    fn watch(&mut self, path: &Path, recursive_mode: RecursiveMode) -> Result<()>;
    fn unwatch(&mut self, path: &Path) -> Result<()>;
    fn kind() -> WatcherKind where Self: Sized;
    fn watch_with(&mut self, path: &Path, config: WatchPathConfig) -> Result<()> { ... }
    fn update_paths(&mut self, ops: Vec<PathOp>) -> Result<(), UpdatePathsError> { ... } // replaces removed paths_mut
    fn configure(&mut self, _option: Config) -> Result<bool> { ... }
    fn watched_paths(&self) -> Result<Vec<WatchedPath>> { ... }
}
```

Usage from docs: `let (tx, _rx) = mpsc::channel::<Result<Event>>(); let mut watcher = notify::recommended_watcher(tx)?; watcher.watch(Path::new("."), RecursiveMode::Recursive)?;`. v9 breaking changes: MSRV 1.91, edition 2024, `Watcher::paths_mut` removed in favour of `update_paths(Vec<PathOp>)`; `notify-debouncer-full 0.8` uses notify v9. `[WEB]`

**Fit:** None of the four live Rust MC client codebases use `bevy_asset`; Mako, Aero, RustCraft and Leafish all write their own resource-pack loaders over `zip`/`flate2`/`image`/`image-webp`. Minecraft 1.8.9 assets are a launcher-managed index/objects store plus jar resources (`assets/minecraft/{textures,lang,models,blockstates,sounds}`) and user `.zip` packs. `ojbs-render` already handles WebP + `.mcmeta` + atlas + models; `notify` is a dev-only watcher for reloading themes/packs/config, not a runtime dependency. `[WEB]` + `[INFERRED]`

### 2.6 Audio: `kira 0.12.6`, `rodio 0.23.0`, `cpal 0.18.2`, `lewton 0.10.2`, `symphonia 0.6.1`

| Crate | Version | Licence | MSRV | Publish | Notes |
|---|---|---|---|---|---|
| `kira` | 0.12.6 | MIT OR Apache-2.0 | not fetched | 2026-10-28 | Backend-agnostic game audio: tweens, mixer, clock, spatial audio; repo `tesselode/kira` 1,087 stars |
| `rodio` | 0.23.0 | MIT OR Apache-2.0 | 1.87 | 2026-10-11 | README warns core engine is being rewritten ("under documented", tracking issue #901); default `cpal 0.18` + Symphonia; optional `claxon`/`minimp3`/`lewton`/`hound`; repo 2,542 stars |
| `cpal` | 0.18.2 | Apache-2.0 | 1.85 | — | Low-level audio output; used by Mako (`cpal = "0.18"`) and as kira backend |
| `lewton` | 0.10.2 | MIT OR Apache-2.0 | — | 2021-01-20 | Pure-Rust OGG Vorbis decoder; stale publish but used by Mako and Aero |
| `symphonia` | 0.6.1 | MPL-2.0 | 1.85 | — | Multi-format decoder pulled by rodio/kira defaults; MPL-2.0 is a licence consideration |

**Exact kira API (docs.rs 0.12.6):**

```rust
use kira::{AudioManager, AudioManagerSettings, DefaultBackend,
           sound::static_sound::{StaticSoundData, StaticSoundSettings}};
let mut manager = AudioManager::<DefaultBackend>::new(AudioManagerSettings::default())?;
let sound_data = StaticSoundData::from_file("sound.ogg")?;
manager.play(sound_data.clone())?; // cloning sound data uses no extra memory
```

Kira docs recommend building kira and audio dependencies with `opt-level = 3` in the dev profile (`kira`, `cpal`, `symphonia*`). Aero pins `kira = { version = "0.12", default-features = false, features = ["cpal"] }` and decodes OGG with its own `lewton 0.10`. `[WEB]`

**Exact rodio 0.23 API (docs.rs 0.23.0):**

```rust
let handle = rodio::DeviceSinkBuilder::open_default_sink().expect("open default audio stream");
let player = rodio::Player::connect_new(&handle.mixer());
let source = rodio::Decoder::try_from(std::fs::File::open("music.ogg")?)?;
player.append(source);            // sequential
handle.mixer().add(source);       // simultaneous / direct
// rodio::play(&handle.mixer(), file) is the one-call helper
```

This is a different API from the older `OutputStreamBuilder::open_default_stream()` + `Sink::connect_new` pattern; code copied from older rodio examples will not compile on 0.23. `[WEB]`

**Fit:** 1.8.9 sound assets are OGG Vorbis; `cpal 0.18` + `lewton 0.10` is the minimal path (Mako's `mako-audio`: `cpal`, `crossbeam-queue`, `lewton`, `mako-assets`), while `kira 0.12` adds mixer/tweens/spatial/clock. `ojbs-core/src/sound.rs` is a data/model module today; there is no playback dependency in the workspace. `[WEB]` + `[LOCAL]`

### 2.7 Netcode crates: `laminar`, `naia`, `renet`, `bevy_replicon`

| Crate | Version | Licence | Publish / repo | Transport | Model | Fit for protocol 47 |
|---|---|---|---|---|---|---|
| `laminar` | 0.5.0 | MIT OR Apache-2.0 | 2021-05-06; `amethyst/laminar` 868 stars, last push 2023-10-18 | UDP | Reliable/unreliable channels | **Stale/abandoned**; no |
| `naia` | 0.24 (`naia-shared`, `naia-server`, `naia-client`, `naia-bevy-*`, `naia-socket-native`, `naia-macroquad-client`) | MIT OR Apache-2.0 (README badge) | repo `naia-rs/naia` 1,190 stars, push 2026-12-17; `naia` name itself is 404 on crates.io | UDP native + WebRTC wasm | Server-authoritative replication, protocol hash handshake, rooms, typed messages, authority delegation | No; TCP MC wire is ours |
| `renet` | 2.0.1 | MIT OR Apache-2.0 | 2026-10-30; `lucaspoffo/renet` 968 stars; `renet2 1.0.2` (UkoeHB, 2026-12-12) | UDP via `renet_netcode` / `renet_steam` / custom | Channels: Unreliable, ReliableOrdered{resend_time}, ReliableUnordered{resend_time}; fragmentation/reassembly; auth/encryption | No; only a hypothetical custom transport/integrated server |
| `bevy_replicon` | 0.45.11 | MIT OR Apache-2.0 | 2026-12-06; `simgine/bevy_replicon` 666 stars | **No built-in I/O**; backends `bevy_replicon_renet`, `bevy_replicon_renet2`, `bevy_replicon_quinnet`, `aeronet_replicon`, `bevy_replicon_matchbox` | Server-authoritative ECS replication, remote events/triggers, visibility, state serialization; `no_std`; Bevy 0.20 | No; Bevy-coupled, not MC protocol |

**Exact renet API/constants (README 2.0.1):**

```rust
let channel_config = ChannelConfig {
    channel_id: 0,
    max_memory_usage_bytes: 5 * 1024 * 1024, // example value in README
    send_type: SendType::ReliableOrdered { resend_time: Duration::from_millis(300) },
};
let mut server = RenetServer::new(ConnectionConfig::default());
server.update(delta_time);
transport.update(delta_time, &mut server)?;
while let Some(message) = server.receive_message(client_id, DefaultChannel::ReliableOrdered) { /* ... */ }
server.send_message(client_id, DefaultChannel::ReliableOrdered, "server message");
server.broadcast_message(DefaultChannel::ReliableOrdered, "server message");
server.broadcast_message_except(client_id, DefaultChannel::ReliableOrdered, "server message");
transport.send_packets(&mut server);
// client side: RenetClient::new(ConnectionConfig::default())
```

**Exact naia channels (README 0.24):** `UnorderedUnreliable` (telemetry), `SequencedUnreliable` (position updates), `UnorderedReliable` (one-off notifications), `OrderedReliable` (chat/events), `TickBuffered` (client input for prediction/rollback), Bidirectional+Reliable (request/response). Entities are any `Copy + Eq + Hash + Send + Sync`; `take_tick_events` advances the server tick; `send_all_packets` each tick. `[WEB]`

**Verdict:** Minecraft 1.8.9 protocol 47 is a TCP stream: VarInt length-prefixed frames, server-negotiated zlib compression (login `S03` / play `S46`; mock default 256; outer length capped at 3-byte VarInt; decompressor rejects declared uncompressed length below threshold or above 2 MiB), AES-128-CFB8 after login, RSA PKCS#1 v1.5 handshake, state machine handshake/status/login/play (74 clientbound + 26 serverbound play packets; `S3F = 0x3F`, `C17 = 0x17`; custom payload caps 1,048,576 clientbound / 32,767 serverbound; 20-char channel cap) `[LOCAL research/118]`. None of these crates speaks that wire. `ojbs-proto` already has the framing/compression/crypto/packet layer; a native client would keep it (optionally add `tokio` + `tokio-util` codec like Mako/Aero/Azalea do) rather than insert a UDP netcode crate. `[WEB]` + `[LOCAL]` + `[INFERRED]`

---

## 3. Existing Rust Minecraft clients (and related codebases)

| Project | Stars / licence | Last push | Renderer | Window | ECS | Protocol | Audio | Status / notes |
|---|---|---|---|---|---|---|---|---|
| **Mako Client** (`makoclient/makoclient`) | 8★, GPL-3.0-only | 2026-12-19 | `wgpu 30.0.1` + `rayon` meshing + `fontdue` | `winit 0.30.13` | none in workspace deps (plain Rust structs) | own `mako-protocol` (47 + 774), `aes 0.9`, `cfb8 0.9`, `rsa 0.10`, `hickory-resolver 0.26`, `tokio` rt | `cpal 0.18` + `lewton 0.10` + `crossbeam-queue` | Live beta; launcher Tauri 2; singleplayer `mako-integrated-server`; WASM mods via Peakstone; `#![forbid(unsafe_code)]`; `divan` benches for mesher/codec; 1,400+ differential scenes, 61 mods |
| **Aero Client** (`lettingtimetell/aero-client`, code name `mc-rs`) | 4★, GPL-3.0-or-later | 2026-12-18 | `wgpu 30.0` (vendored patched `wgpu-hal`), pipelined submission, PGO, Vulkan or DX12; `rayon` chunk meshing | `winit 0.30` | `hecs 0.11` + `slotmap 1` | own `mc-protocol`, 1.8.9 (47) + 1.7.10 (5) modes; `tokio 1` + `tokio-util 0.7` codec; pinned `aes 0.8`/`cfb8 0.8`/`rsa 0.9` for state-preserving AES-CFB8 | `kira 0.12` (`cpal` feature) + own `lewton 0.10` decode | Live experimental beta; 22 internal crates (`mc-core`, `mc-data`, `mc-nbt`, `mc-auth`, `mc-assets`, `mc-math`, `mc-protocol`, `mc-world`, `mc-render`, `mc-physics`, `mc-audio`, `mc-ui`, `mc-parity`, `mc-mods`, `mc-media`, `mc-replay`, `mc-video`, `mc-update`, `mc-shell`, `mc-version`, `mc-zlib`, `mc-discord`); parity tests against original 1.8.9/1.7.10; 60 TPS PvP mode; replays/MP4 export |
| **RustCraft** (`RustCraftMC/RustCraft-Public`) | 108★, GitHub `NOASSERTION` | 2026-11-28 | custom Vulkan + D3D12 (not wgpu); GPU-local static buffers, async staging uploads, coarse chunk batching | — | — | protocol 47; own implementation | audio system | Rust 2021; `crates/game` + `crates/renderer`; MS auth; resource packs; custom UI; Lua scripting; Windows/Linux; requires own 1.8.9 assets; shader packs WIP |
| **Leafish** (`Lea-fish/Leafish`) | 919★, Apache-2.0 | 2024-08-02 | `glow 0.13` + `glutin 0.31` + `glutin-winit 0.4` (OpenGL) | `winit 0.29` + `raw-window-handle 0.5` | `bevy_ecs 0.13` | own `leafish_protocol`; multi-protocol | none in manifest | Stale since 2024; edition 2018; `cgmath 0.17`, `rayon`, `zip 0.6`, `image 0.25`, `rsa_public_encrypt_pkcs1 0.4` |
| **Azalea** (`azalea-rs/azalea`) | 846★, MIT | current | **none** (graphics explicit non-goal; `azalea-graphics` third-party) | none | `bevy_ecs 0.20.1` + `bevy_app`/`bevy_tasks`/`bevy_time` | `azalea-protocol` 0.17.0+mc26.4 (crates.io; workspace 0.17.0+mc26.4.1), only 26.4.1; `tokio 1.54.1`, `tokio-util 0.7.20`, `aes 0.9.4`, `cfb8 0.9.1`, `rsa 0.10.0`, `hickory-resolver 0.26.3`, `simdnbt 0.11` (git) | none | Bot/client framework: physics, pathfinder, swarms, mining, block interact, inventories, attack; multi-version via ViaProxy plugin; no 1.8.9 |

Cross-reference: `research/39` already covers Pomme (Vulkan, protocol 777, GPL-3.0-or-later), Horizon (wgpu, ~100 crates, protocol 777, LGPL-3.0-or-later) and Cinnabar (Bedrock/Bevy). None supports 1.8.9. `[LOCAL research/39]`

**Other "RustCraft" repos found (not the 1.8.9 client):** `dskart/rustcraft` (128★, MIT, last push 2021-06-02, wgpu voxel engine), `DarkZek/RustCraft` (86★, 2024-11-18, hobby voxel game), `EduRenesto/rustcraft` (14★, GPL-3.0, 2020-08-10), `neotoxicfr/rustcraft` (8★, Apache-2.0, 2026-12-14, MC 26.3 rewrite), `realmayus/rustcraft` (4★, 2023-12-14, PoC server). `[WEB]` GitHub search

**Additional 1.8.9-shaped projects surfaced:** `loofyser/Oxidecraft` (1★, GPL-3.0, 2026-10-15, "from-scratch re-implementation of the Minecraft Java Edition client in Rust (1.8.9)") — too small to rely on; `Crefax/Ghast` (workspace 0.8.0, MIT OR Apache-2.0, edition 2024, rust-version 1.89) is a bot/client workspace with `ghast-protocol`, `ghast-client`, `ghast-physics`, `ghast-world`, `ghast-viewer`, `codegen/protocol`; protocol deps `bytes 1.12`, `tokio 1.54`, `flate2 1.1.10` (zlib-rs), `aes 0.9.4`, `cfb8 0.9.1`, `proptest 1.12` — version target not fetched, so do not assume 1.8.9. `[WEB]`

**Takeaways for a native 1.8.9 client:**
- Mako and Aero prove the stack works and both ship differential/parity test harnesses against the real Java 1.8.9 client. `[WEB]`
- Mako's `#![forbid(unsafe_code)]` and `mako-difftest` (1,400+ recorded scenes) is the strongest quality bar observed; Aero's `mc-parity` + 1.7.10 recordings is the second. `[WEB]`
- Both are GPL-3.0; code cannot be copied into a differently licensed product without licence alignment. `[INFERRED]`
- Neither uses `bevy_asset`, `naia`, `renet`, `bevy_replicon` or `laminar`. `[WEB]`

---

## 4. Protocol crates status

| Crate | Version | Licence | Publish / repo | MC version(s) | Design | 1.8.9 use? |
|---|---|---|---|---|---|---|
| `azalea-protocol` | `0.17.0+mc26.4` on crates.io (workspace `0.17.0+mc26.4.1`) | MIT | 2026-12-13; repo `azalea-rs/azalea` 846★; 45,700 downloads | **26.4.1 only** | Tokio + `tokio-util` codec, `azalea-buf`, `azalea-codec`, `simdnbt`, fuzz crate, criterion bench `read` | No |
| `valence_protocol` | workspace `0.2.0-alpha.1+mc.1.20.1`; crates.io `0.0.1` (2023-08-10) | MIT | repo `valence-rs/valence` 3,290★, last push 2026-06-15 | **1.20.1 only** | Server framework; features `encryption` (`aes`+`cfb8`), `compression` (`flate2`); depends on `bevy_ecs` (TODO optional), `valence_nbt`, `bytes`, `bitfield-struct` | No |
| `craftflow-protocol` | `0.1.0` (workspace crate, not crates.io) | repo MPL-2.0 | `PonasKovas/craftflow` 1★, last push 2026-12-03; "not officially released or announced yet" | versions 5 through 735+; features `no-v5`, `no-v47`, `no-v107` … `no-v735` → **protocol 47 included** | `craftflow-protocol` edition 2024; build-deps `toml`/`serde`/`indexmap` codegen; workspace has `craftflow-nbt`, `craftflow-macros`, `closureslop`, `modules/*`; ARCHITECTURE.md is image graphs only | Reference only; unreleased, server-oriented |
| `pumpkin-protocol` | workspace `0.3.0+26.4.1-26.70` (not crates.io) | GPL-3.0-only | `Pumpkin-MC/Pumpkin` 13,329★, push 2026-12-19; rust-version 1.97, edition 2024 | current 26.4.x | Server; workspace lints deny `unwrap_used`/`expect_used`/`panic`/`todo`/`unimplemented`; deps `tokio 1.54`, `aes 0.9`, `cfb8 0.9`, `flate2 1.1.11` (zlib-rs), `lz4-java-wrc 0.2.0` | No |
| `ghast-protocol` | workspace `0.8.0` | MIT OR Apache-2.0 | `Crefax/Ghast`; not checked on crates.io | not fetched | Client/bot workspace; `bytes 1.12`, `tokio 1.54`, `flate2 1.1.10`, `aes 0.9.4`, `cfb8 0.9.1`, `proptest` | Unclear; do not assume |

**Read:** every maintained protocol crate targets the latest MC version (or 1.20.1 for Valence) and is built around tokio async I/O. CraftFlow is the only one with a v47 feature, but it is unreleased, 1-star, MPL-2.0 and server/plugin oriented. For 1.8.9, `ojbs-proto` (74 clientbound / 26 serverbound play packets, exact registry test per `research/118`) is already ahead of anything we could adopt. `[WEB]` + `[LOCAL research/118]` + `[INFERRED]`

---

## 5. Published performance numbers

| Subject | Claim | Source | Tag |
|---|---|---|---|
| Mako Client | "on our test laptop Mako reaches the main menu in about 1.7 seconds and uses about half the memory of a Java client" | Mako README | `[WEB]` |
| Mako Client | "Movement and combat are checked tick for tick against more than 1,400 scenes recorded with the real 1.8.9 client (`crates/mako-difftest`)" | Mako README | `[WEB]` |
| Mako Client | 61 built-in mods; no FPS/RAM-MB figures | Mako README | `[WEB]` / `no-data` for exact FPS/RAM |
| Aero Client | 60 TPS PvP mode: movement/knockback "what has to match comes out within 1%"; PGO; DX12 shader cache in game folder | Aero README | `[WEB]` |
| Aero Client | no FPS/frame-time/memory figures | Aero README | `no-data` |
| RustCraft | no benchmark/FPS/memory figures; only design claims (GPU-local static buffers, async staging uploads, coarse chunk batching) | RustCraft README | `no-data` |
| Leafish | no figures | Leafish Cargo/README not fetched beyond manifest | `no-data` |
| Azalea | no figures; criterion bench `read` exists in `azalea-protocol` but no published result | azalea-protocol Cargo.toml | `no-data` |
| wgpu 31 | no official benchmark table in CHANGELOG; websearch found community reports (wgpu 21 regression thread; compute-shader WGSL vs HLSL discussion #6688) — not authoritative | wgpu CHANGELOG; websearch | `no-data` |
| hecs vs bevy_ecs | no official benchmark table fetched; hecs issue #71 says "hecs is already plenty fast" qualitatively; old Reddit comparison | websearch | `no-data` |
| renet / naia / bevy_replicon | no published benchmark numbers found | READMEs | `no-data` |
| `ojbs` repo | README status: 99/102 modules by name, 16 drawing, 117,589 Rust lines / 17,079 Java lines, 1,337 `#[test]`; HUD native kernels 3.7x transform / 1.25x mesh / 1.2x hash (from earlier dossier/README) | `[LOCAL]` | `[LOCAL]` |

No apples-to-apples Rust 1.8.9 client benchmark exists in public READMEs. Any performance claim for Track B should be measured locally; `no-data` stands.

---

## 6. What a native 1.8.9 client needs, and which crate solves it

| Need | What 1.8.9 requires | Solved by (surveyed) | Used by 1.8.9 clients? | Status vs our repo |
|---|---|---|---|---|
| Window + input | Win32/Windows desktop window, raw input, resize, DPI, event loop | `winit 0.30.13` (`ApplicationHandler`); Win32 `windows 0.58` for external overlay | Mako, Aero (`winit 0.30`); Leafish older `0.29` | `ojbs-hud` uses Win32 GDI external overlay; no winit yet |
| GPU renderer | Chunk meshing, entity/item rendering, texture atlas, transparency, UI/HUD, shaders; 1.8.9 uses legacy GL 2.1 fixed-function + OptiFine on Java | `wgpu 31.0.1` (DX12/Vulkan/GL), `glam`, `bytemuck`, `rayon` | Mako/Aero (`wgpu 30`); RustCraft custom Vulkan/D3D12; Leafish `glow` | `ojbs-render` is CPU-only; no GPU crate |
| Chunk/world storage | 16x16x16 sections in a 16x256 column; 1.8.9 chunk packet format; block IDs/metadata, light, biomes | Own code (Mako `mako-world`, Aero `mc-world`, RustCraft, Azalea `azalea-world`); `hecs` optional for entities | Yes, all own | `ojbs-proto/src/world.rs` + `ojbs-core` game state; no renderer chunk store |
| ECS | Entities, players, items, particles, world ticking | `hecs 0.11.4` (Aero); `bevy_ecs 0.20.1` (Azalea) | Aero hecs; Leafish bevy_ecs 0.13; Mako none | `ojbs-core` plain structs; no ECS |
| Logging/tracing | Structured network/render diagnostics, per-packet spans | `tracing 0.1.45` + `tracing-subscriber 0.3.24` | Aero, Azalea, CraftFlow; Mako/Leafish use `log` | None in workspace |
| Asset loading | Launcher index/objects, 1.8.9 jar resources, user resource-pack zips, `.mcmeta` animations, WebP/PNG | Own loader (`zip` 8/9 + `flate2` + `image`/`image-webp`) or `bevy_asset`; `notify` for dev reload | Mako/Aero/RustCraft/Leafish all own; **none use `bevy_asset`** | `ojbs-render` already WebP/mcmeta/atlas/models/font; no zip loader; `notify` optional |
| Networking wire | TCP protocol 47: VarInt framing, compression, AES-CFB8, RSA handshake, login/play state machines | Own (`ojbs-proto`, `mako-protocol`, `mc-protocol`, RustCraft); `tokio`/`tokio-util` optional | Mako/Aero/Azalea use tokio; none use netcode crates | `ojbs-proto` owns it; blocking `std::net`; no SRV (owned by `ojbs-accounts`) |
| DNS SRV + MSA auth | `_minecraft._tcp` SRV lookup; Microsoft device-code/online auth | `hickory-resolver 0.26`; own auth crate | Mako (`hickory-resolver 0.26`, `mako-auth`), Aero (`mc-auth`), Azalea (`azalea-auth`), RustCraft built-in | `ojbs-accounts` owns auth; proto defers SRV |
| Physics/tick | 20 TPS movement, knockback, collision, sprint/swim, hit/combat parity | Own (`mako-physics`, `mc-physics`, `azalea-physics`) | Mako (difftest 1,400+ scenes), Aero (parity), Azalea | Java owns on Track A; no Rust physics |
| Audio | OGG Vorbis sound effects/music, device switching | `cpal 0.18.2` + `lewton 0.10.2` (Mako); `kira 0.12.6` cpal backend + own lewton (Aero); `rodio 0.23.0` (rewrite) | Mako, Aero | `ojbs-core/sound.rs` model only; no playback |
| HUD/UI | Lunar-style HUD, mod menu, chat, menus, fonts, anchors, scale | `wgpu` UI or Win32 overlay; `fontdue 0.9.5` | Mako wgpu UI; Aero `mc-ui`; ours Win32 GDI | `ojbs-hud` GDI overlay + `ojbs-core` HUD model; 1:1 on Java via Track A |
| Replay | Record/playback, world snapshots | Own (`mc-replay`, `mc-video`) | Aero | `ojbs-replay` exists |
| Modding | Java mods vs sandboxed mods | Mako WASM (Peakstone); RustCraft Lua; ours JVMTI Java mod framework | Mako, RustCraft | Track A keeps Java mod surface; Track B loses it (`research/122`) |
| Anti-cheat compatibility | Server checks (Grim etc.), vanilla movement parity | Own test harnesses | Mako runs Grim suite; Aero parity | Track A runs real 1.8.9 + agent |

---

## 7. Mapping to `ojbs-proto`, `ojbs-render`, `ojbs-hud`

| Surveyed item | Primary `ojbs-*` target | Current state | Recommended action |
|---|---|---|---|
| `wgpu 31.0.1` | `ojbs-render` (GPU backend), possibly `ojbs-hud` (if overlay moves off GDI) | No GPU dependency | Track B R&D only: prototype a window + clear + textured quad in a scratch crate; do not add to workspace yet |
| `winit 0.30.13` | `ojbs-hud` (window/input) or future Track B shell | `ojbs-hud` uses Win32 `windows 0.58`; `ojbs-launch`/`ojbs-agent` separate | Keep Win32 for the external overlay; use winit only if a standalone Rust window is built |
| `hecs 0.11.4` | `ojbs-core` (world/entity state for Track B) | Plain structs; `game_state` module | Prototype only under Track B; no dependency now |
| `bevy_ecs 0.20.1` | `ojbs-core` (alternative) | None | Reject for now: MSRV 1.95 and Bevy coupling; only if adopting full Bevy |
| `tracing 0.1.45` + `tracing-subscriber 0.3.24` | All crates, especially `ojbs-proto`, `ojbs-hud`, `ojbs-agent`, `ojbs-launch` | No tracing dependency | **Adopt now**: add to workspace, `tracing_subscriber::fmt::init()` in binaries, `#[instrument]` on proto frame/codec paths |
| `bevy_asset 0.20.1` | `ojbs-render` (asset loading) | Custom WebP/mcmeta/atlas/models; no zip | Do not adopt; extend `ojbs-render` with a `zip`/`flate2` pack loader if a native asset path is needed |
| `notify 9.0.1` | `ojbs-render` / `ojbs-hud` dev reload | None | Optional dev-only: watch resource packs/themes/config; gate behind a feature; note MSRV 1.91 |
| `kira 0.12.6` | `ojbs-core` sound (`sound.rs`) | Model only, no output | Adopt only if mixer/tweens/spatial needed; otherwise prefer cpal+lewton |
| `rodio 0.23.0` | `ojbs-core` sound | None | Defer: mid-rewrite, default Symphonia (MPL-2.0), API churn |
| `cpal 0.18.2` + `lewton 0.10.2` | `ojbs-core` sound | Model only | Recommended small audio path for OGG Vorbis playback; matches Mako |
| `laminar 0.5.0` | `ojbs-proto` | N/A | Reject: abandoned 2021 |
| `naia 0.24` | `ojbs-proto` | N/A | Reject for protocol 47; only if a custom UDP transport/integrated server is built |
| `renet 2.0.1` / `bevy_replicon 0.45.11` | `ojbs-proto` | N/A | Reject for protocol 47; bevy_replicon additionally requires Bevy 0.20 |
| `azalea-protocol` / `valence_protocol` / `craftflow-protocol` / `pumpkin-protocol` | `ojbs-proto` (reference only) | `ojbs-proto` owns protocol 47 | No dependency; read CraftFlow `no-v47` codegen and Valence codec/crypto for patterns; monitor CraftFlow release |
| Mako / Aero | `ojbs-render`, `ojbs-proto`, `ojbs-core` (Track B blueprint) | Track A is 1:1 path (`research/122`) | Reference only; GPL-3.0 code not copied without licence alignment |
| RustCraft / Leafish / Azalea | `ojbs-render`, `ojbs-proto` (reference) | — | Low priority: RustCraft custom Vulkan/D3D12, Leafish stale, Azalea no graphics/latest-only |

---

## 8. Ranked top-10: what to adopt next

Ranked by value to the repo now, then Track B readiness, then risk/MSRV.

| Rank | Item | Verdict | Why | Effort | Risk / caveat |
|---|---|---|---|---|---|
| 1 | `tracing 0.1.45` + `tracing-subscriber 0.3.24` | **Adopt now** | Workspace-wide structured spans/events for proto framing, HUD, agent, launcher; MIT; MSRV 1.71; Aero/Azalea/CraftFlow already use it | Small (Cargo + subscriber init + `#[instrument]` on hot paths) | None material; keep subscriber out of library crates, init in binaries |
| 2 | `cpal 0.18.2` + `lewton 0.10.2` | **Adopt when audio playback lands** | Smallest OGG Vorbis path; matches Mako; Apache-2.0/MIT; MSRV 1.85; `lewton` last publish 2021 but still used by both 1.8.9 clients | Small-medium (`ojbs-core` sound backend, device handling) | `lewton` is old; `cpal` needs Windows WASAPI/COM handling; test device unplug |
| 3 | `wgpu 31.0.1` + `winit 0.30.13` + `glam 0.34.3` + `bytemuck 1.25.2` | **Track B R&D prototype only** | The proven 1.8.9 stack (Mako/Aero on wgpu 30/winit 0.30); wgpu 31 is current; MSRVs 1.87/1.88/1.85 fit local cargo 1.100.1 | Large (renderer, pipelines, atlas, meshing, UI) | wgpu 31 breaking changes vs 30 (see 2.1); Aero needed patched `wgpu-hal`; cannot match Lunar Java/OpenGL pixels (`research/122`) |
| 4 | `hecs 0.11.4` | **Track B prototype** | Lightweight archetypal ECS; Aero-proven; MSRV 1.81; no Bevy coupling | Small-medium | No official benchmark data; `bevy_ecs 0.20` is the alternative only if going full Bevy (MSRV 1.95) |
| 5 | `notify 9.0.1` | **Optional dev tooling** | Hot-reload resource packs/themes/config during development; CC0; Windows `ReadDirectoryChangesW`; clean `Watcher` API | Small | MSRV 1.91; v9 removed `paths_mut`; dev-only feature so release builds stay clean |
| 6 | `kira 0.12.6` | **Alternative to #2 if mixer needed** | Mixer, tweens, clock, spatial audio; Aero uses it with `cpal` feature + own `lewton`; MIT/Apache-2.0 | Medium | More surface than cpal+lewton; defaults may pull Symphonia; dev-profile opt-level 3 note |
| 7 | `rodio 0.23.0` | **Defer** | Simple API for playback, but README says engine is being rewritten/under-documented; default Symphonia MPL-2.0; API changed (`DeviceSinkBuilder::open_default_sink`, `Player::connect_new`) | Medium if adopted later | Churn risk; MPL-2.0 licence review if default features used |
| 8 | `bevy_asset 0.20.1` | **Do not adopt** | Bevy-App coupled; MSRV 1.95; no 1.8.9 client uses it; our `ojbs-render` already owns WebP/mcmeta/atlas/models | N/A | Would pull Bevy scaffolding into a non-Bevy workspace |
| 9 | Protocol crates: `azalea-protocol`, `valence_protocol`, `craftflow-protocol`, `pumpkin-protocol` | **Do not depend; reference only** | All latest-version or server-side; none ships 1.8.9; `ojbs-proto` already has protocol 47 registry and codecs | N/A | CraftFlow `no-v47` is the only 1.8.9-bearing codegen; unreleased, MPL-2.0, 1-star; monitor only |
| 10 | Netcode crates: `laminar 0.5.0`, `naia 0.24`, `renet 2.0.1`, `bevy_replicon 0.45.11` | **Reject for protocol 47** | UDP/message/replication layers; MC 1.8.9 is TCP framing + zlib + AES-CFB8; `laminar` is abandoned since 2021; `bevy_replicon` has no I/O and requires Bevy 0.20 | N/A | Revisit only for a hypothetical custom transport/integrated server (Mako ships singleplayer without these crates) |

**What "adopt next" means in practice:**
- **Now (Track A):** #1 tracing; #5 notify only if dev hot-reload is wanted; #2 audio when the HUD/sound model needs playback.
- **Track B R&D gate:** #3 wgpu/winit/glam/bytemuck + #4 hecs, prototyped in scratch, only if the owner greenlights a native client track. `research/122` still says Track A is the only 1:1 path and Track B is 24-36+ dev-months. `[LOCAL research/122]`

---

## 9. Sources

All fetched 2026-12-19 unless noted.

**crates.io API (versions, licences, MSRV, features, publish dates):**
- `https://crates.io/api/v1/crates/<name>` for `wgpu, winit, hecs, bevy_ecs, bevy_app, bevy_asset, bevy_time, bevy_tasks, notify, tracing, tracing-subscriber, laminar, naia-server, naia-client, naia-shared, renet, renet2, bevy_replicon, kira, rodio, cpal, lewton, symphonia, azalea-protocol, valence, valence_protocol, pumpkin-protocol, craftflow, glam, bytemuck, fontdue, image, slotmap, rustc-hash`

**docs.rs:**
- `https://docs.rs/wgpu/31.0.1/wgpu/struct.Instance.html`
- `https://docs.rs/wgpu/31.0.1/wgpu/struct.Adapter.html`
- `https://docs.rs/wgpu/31.0.1/wgpu/struct.InstanceDescriptor.html`
- `https://docs.rs/wgpu/31.0.1/wgpu/struct.Backends.html`
- `https://docs.rs/wgpu/31.0.1/wgpu/struct.Limits.html`
- `https://docs.rs/winit/0.30.13/winit/application/trait.ApplicationHandler.html`
- `https://docs.rs/winit/0.30.13/winit/event_loop/struct.EventLoop.html`
- `https://docs.rs/hecs/0.11.4/hecs/struct.World.html`
- `https://docs.rs/bevy_asset/0.20.1/bevy_asset/struct.AssetPlugin.html`
- `https://docs.rs/notify/9.0.1/notify/trait.Watcher.html`
- `https://docs.rs/tracing/0.1.45/tracing/`
- `https://docs.rs/kira/0.12.6/kira/`
- `https://docs.rs/rodio/0.23.0/rodio/`

**GitHub raw:**
- `https://raw.githubusercontent.com/gfx-rs/wgpu/HEAD/CHANGELOG.md`
- `https://raw.githubusercontent.com/Ralith/hecs/HEAD/README.md`
- `https://raw.githubusercontent.com/Ralith/hecs/HEAD/CHANGELOG.md`
- `https://raw.githubusercontent.com/bevyengine/bevy/HEAD/crates/bevy_ecs/Cargo.toml`
- `https://raw.githubusercontent.com/bevyengine/bevy/HEAD/crates/bevy_asset/Cargo.toml`
- `https://raw.githubusercontent.com/notify-rs/notify/HEAD/README.md`
- `https://raw.githubusercontent.com/notify-rs/notify/HEAD/docs/UPGRADING_V8_TO_V9.md`
- `https://raw.githubusercontent.com/tokio-rs/tracing/HEAD/tracing-subscriber/README.md`
- `https://raw.githubusercontent.com/lucaspoffo/renet/HEAD/README.md`
- `https://raw.githubusercontent.com/naia-rs/naia/HEAD/README.md`
- `https://raw.githubusercontent.com/simgine/bevy_replicon/HEAD/README.md`
- `https://raw.githubusercontent.com/makoclient/makoclient/HEAD/README.md`
- `https://raw.githubusercontent.com/makoclient/makoclient/HEAD/Cargo.toml`
- `https://raw.githubusercontent.com/makoclient/makoclient/HEAD/docs/03-architecture.md`
- `https://raw.githubusercontent.com/makoclient/makoclient/HEAD/crates/mako-render/Cargo.toml`
- `https://raw.githubusercontent.com/makoclient/makoclient/HEAD/crates/mako-protocol/Cargo.toml`
- `https://raw.githubusercontent.com/makoclient/makoclient/HEAD/crates/mako-audio/Cargo.toml`
- `https://raw.githubusercontent.com/makoclient/makoclient/HEAD/crates/mako-world/Cargo.toml`
- `https://raw.githubusercontent.com/lettingtimetell/aero-client/HEAD/README.md`
- `https://raw.githubusercontent.com/lettingtimetell/aero-client/HEAD/mc-rs/Cargo.toml`
- `https://raw.githubusercontent.com/RustCraftMC/RustCraft-Public/HEAD/README.md`
- `https://raw.githubusercontent.com/RustCraftMC/RustCraft-Public/HEAD/Cargo.toml`
- `https://raw.githubusercontent.com/Lea-fish/Leafish/HEAD/Cargo.toml`
- `https://raw.githubusercontent.com/azalea-rs/azalea/HEAD/README.md`
- `https://raw.githubusercontent.com/azalea-rs/azalea/HEAD/Cargo.toml`
- `https://raw.githubusercontent.com/azalea-rs/azalea/HEAD/azalea-protocol/Cargo.toml`
- `https://raw.githubusercontent.com/valence-rs/valence/HEAD/Cargo.toml`
- `https://raw.githubusercontent.com/valence-rs/valence/HEAD/crates/valence_protocol/Cargo.toml`
- `https://raw.githubusercontent.com/PonasKovas/craftflow/HEAD/README.md`
- `https://raw.githubusercontent.com/PonasKovas/craftflow/HEAD/Cargo.toml`
- `https://raw.githubusercontent.com/PonasKovas/craftflow/HEAD/craftflow-protocol/Cargo.toml`
- `https://raw.githubusercontent.com/PonasKovas/craftflow/HEAD/ARCHITECTURE.md`
- `https://raw.githubusercontent.com/Pumpkin-MC/Pumpkin/HEAD/Cargo.toml`
- `https://raw.githubusercontent.com/Crefax/Ghast/HEAD/Cargo.toml`

**GitHub search API queries (2026-12-19):**
- `https://api.github.com/search/repositories?q=RustCraft+minecraft+language:rust`
- `https://api.github.com/search/repositories?q=craftflow+minecraft+language:rust`
- `https://api.github.com/search/repositories?q=minecraft+protocol+rust+1.8.9`
- `https://api.github.com/search/repositories?q=azalea-graphics`

**Web search:**
- `websearch("hecs vs bevy_ecs benchmark 2026 iteration performance numbers")` → hecs issue #71, old Reddit ECS comparison, lib.rs download stats; no official benchmark table.
- `websearch("wgpu 31 release performance improvements 2026 benchmark")` → Reddit wgpu 21 performance-drop thread, gfx-rs/wgpu discussion #6688 (WGSL vs HLSL compute); not authoritative benchmarks.

**Local repo/dossiers:**
- `Cargo.toml`, `crates/ojbs-proto/Cargo.toml`, `crates/ojbs-render/Cargo.toml`, `crates/ojbs-hud/Cargo.toml`, `crates/ojbs-core/Cargo.toml`
- `research/39-rust-minecraft-client-architecture.md`
- `research/89-intel-oss-clients.md`
- `research/99-intel-rust-ecosystem.md`
- `research/118-intel-1889-networking-internals.md`
- `research/122-rust-port-architecture.md`

---

## 10. no-data and limitations

- `no-data`: official benchmark tables for `wgpu 31`, `hecs 0.11` vs `bevy_ecs 0.20`, `renet 2.0.1`, `naia 0.24`, `bevy_replicon 0.45.11`; FPS/frame-time/RAM-MB numbers for Mako and Aero; any performance numbers for RustCraft, Leafish, Azalea.
- `no-data`: `kira 0.12.6` MSRV was not fetched; `rodio 0.23.0` default features were inferred from README/crates metadata; `bevy_asset` `AssetServer` method signatures were not fetched (only `AssetPlugin` fields/features).
- `no-data`: `ghast-protocol` MC version target and crates.io publish status not checked; treat as unresolved.
- `no-data`: exact licence file for `RustCraftMC/RustCraft-Public` — GitHub reports `NOASSERTION`; README does not state a licence.
- `no-data`: `PonasKovas/craftflow` crate versions are workspace-only and not published; repo license shown as MPL-2.0 by GitHub search.
- `kira` README on the default branch returned 404 (`raw.githubusercontent.com/tesselode/kira/HEAD/README.md`); docs.rs 0.12.6 was used instead.
- `bevy_asset` `file_watcher` module page returned 404 at the docs.rs URL tried; `AssetPlugin` docs + Cargo features used instead.
- `notify` `EventKind` docs URL tried returned 404; `Watcher` trait docs + README/upgrade guide used instead.
- `wgpu` `SurfaceConfiguration` docs URL tried returned 404; not needed for the decision.
- No binaries downloaded or executed; all research fetched in memory; scratch directory `%TEMP%\swarm\future2\` was not needed.

---

## 11. Bottom line

- **Track A remains the product.** The web survey changes nothing about `research/122`: the only 1:1 Lunar path is the JVM/agent route, because a native wgpu client cannot reproduce Lunar's Java/OpenGL 2.1 + OptiFine pixels and loses the Java mod ecosystem. `[LOCAL research/122]`
- **Track B is now better mapped than in `research/39`/`122`:** the exact stack is `wgpu 31` + `winit 0.30` + `glam` + `bytemuck` + `rayon` + `hecs 0.11` + `cpal`/`lewton` (or `kira 0.12`), with `tracing 0.1` for diagnostics and a custom zip/asset loader; Mako and Aero are the working references. `[WEB]` + `[INFERRED]`
- **The cheapest real wins for our repo today are #1 `tracing` and, when audio is needed, #2 `cpal + lewton`.** Everything else either belongs to a Track B prototype (#3/#4/#5/#6) or is a clear reject (#7-#10). `[INFERRED]`
