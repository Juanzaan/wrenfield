# 99 — Rust crate ecosystem intel (web-intel agent 1)

**Date:** 2026-12-18. **Scope:** crates.io + GitHub + docs.rs only. **Writes:** this file only.
**Scratch:** none written outside this file (crate records and manifests fetched in memory; nothing executed, no binaries downloaded).
**Avoids duplication:** this is the crate-level survey. `research/39` covers whole Rust Minecraft clients as architecture; `research/88/89/90/91` cover Lunar/OSS clients/perf. Where a fact overlaps, it is a crate version or dependency line not stated in those files.

**Tags:** `[WEB]` = read this sweep from the URL named (crates.io API, GitHub raw, docs.rs, changelog); `[INFERRED]` = my reading for our repo, not stated by a source; `no-data` = searched, nothing found.
All crates.io version / license / publish-date values are from `https://crates.io/api/v1/crates/<name>` on 2026-12-18. GitHub timestamps are UTC and can read 2026-12-19. Toolchain on this machine: `cargo 1.100.1 (3acc79c0c 2026-11-05)` `[WEB local]`.

---

## 0. TL;DR

1. **Repo baseline (already in Cargo.toml):** `jvmti-bindings 3` (in `ojbs-agent` + `tools/native-bench`), `fontdue 0.9` (`ojbs-hud`), `windows 0.58` (`ojbs-hud`, `ojbs-launch`, `ojbs-apollo-mock`), `ureq 2` (accounts/cosmetics/launch), `rustls 0.23` + `webpki-roots 0.26` (optional, accounts), `serde`/`serde_json 1` (9/10 crates), `flate2 1` (4 crates), `crc32fast 1` (2), `base64 0.22`, `uuid 1`, `ring 0.17`, `zeroize 1`, `image-webp 0.2.5` (vendored path, `ojbs-render`). **No** `jni`, `glow`, `wgpu`, `winit`, `tokio`, `clap`, `prost`, `glam`, `mimalloc`, `tracy-client`, `zip` dependency anywhere. `[WEB]` (grep of all `Cargo.toml`)
2. **Every crate on the mission list still ships and is current** — none dead. Stale ones: `gl` (0.14.0, 2019), `gl46` (0.2.1, 2021), `jvmti` 0.5.0 (2022), `jvmti-rs` 0.17.0 (2024-08). `[WEB]`
3. **`jni` 0.22.5 (2026-12-15) is a rewritten API**: `Env` / `EnvUnowned`, `Global`, `Auto`, `JNIVersion` (new `V24`), macro `bind_java_type`; the old `JNIEnv` type page is **404** on docs.rs for 0.22.5. MSRV 1.85. `jni = "0.21"` is what a live Rust MC injection client (`TheDarkSword/DarkClient`) pins; `jni = { version = "0.22", features = ["invocation"] }` is what `mcre-engine/mcre` pins. `[WEB]`
4. **`jvmti-bindings` 3.0.2 (2026-08-19, MIT OR Apache-2.0)** is what we already use; its README states 3.0 is source-breaking from **every** 2.x and MSRV is 1.85. It exposes `Jvmti`, `JniEnv` and helpers `set_global_agent`, `get_default_callbacks`, `describe_jni_result`; features `advanced`, `embed`, `heap-graph`. `[WEB]`
5. **Rust MC clients have converged on one stack:** `wgpu 30/31` + `winit 0.30` + `glam 0.30-0.34` + `bytemuck 1` + `image 0.25` + `png 0.18` + `image-webp 0.2` + `fontdue 0.9.5` + `zip 8/9` + `mimalloc` + `rayon` + `pollster` (`makoclient` and `aero-client`, both 1.8.9, both GPL-3.0). The two 1.8.9 Rust clients are therefore the exact crate list to copy. `[WEB]`
6. **Rendering split:** 4.6-era `glow 0.18.0` (2026-07-09) is the only live raw-GL binding; `gl` and `gl46` are abandoned. 1.8.9 itself is legacy GL, so if we render inside the JVM's context it is `glow`; if we render in our own window it is `wgpu 31.0.1` (what every live client uses). `[WEB]`/`[INFERRED]`
7. **`std::simd` is still nightly-only in 2026** (`portable_simd`, tracking issue #86656, dev-docs nightly). Stable choices are `wide 1.8.0` and `pulp 0.22.3`. `[WEB]`
8. **`ureq` is at 3.6.0 while we pin 2.x**; 3.6.0 defaults rustls to aws-lc-rs for PQ key exchange. `[WEB]` Upgrade is a breaking migration, not a version bump. `[INFERRED]`
9. **`windows` is at 0.101.0 (2026-11-30); we pin 0.58.** Not a drop-in; feature names have moved before. `[WEB]`
10. **Protobuf:** `prost 0.14.6`; `prost-build` requires a `protoc` on PATH (bundled protoc was removed at 0.11). `buffa 0.9.2` (anthropics) is pure Rust, editions-first, owned+zero-copy view types, passes the conformance suite, and has `buffa-build 0.9.2`. `[WEB]`

---

## 1. Repo baseline — what we already depend on

Root `Cargo.toml`: `resolver = "2"`, `edition = "2021"`, release `opt-level = 3`, `lto = "thin"`, `codegen-units = 1`, `strip = true`; 12 workspace members: `ojbs-core, ojbs-hud, ojbs-accounts, ojbs-decomp, ojbs-launch, ojbs-agent, ojbs-cosmetics, ojbs-render, ojbs-proto, ojbs-replay, ojbs-apollo-mock, tools/native-bench`; excludes the 3 vendored dirs. `[WEB]`

| Crate (our pin) | Where | Latest on crates.io (2026-12-18) | Gap |
|---|---|---|---|
| `jvmti-bindings 3` | `ojbs-agent`, `tools/native-bench` | 3.0.2 (2026-08-19) | current |
| `fontdue 0.9` | `ojbs-hud` | 0.9.5 (2026-10-19) | current; `parallel`/`simd` features unused (not enabled) |
| `windows 0.58` | `ojbs-hud` (GDI, HiDpi, input, windows/messaging), `ojbs-launch` (Dwm, DataExchange, Ole, Shell, Memory), `ojbs-apollo-mock` | 0.101.0 (2026-11-30) | 43 minor versions behind |
| `ureq 2` | `ojbs-accounts`, `ojbs-cosmetics`, `ojbs-launch` | 3.6.0 (2026-12-05) | major behind |
| `rustls 0.23` (opt `native-ws`) | `ojbs-accounts` | 0.23 line current | current |
| `webpki-roots 0.26` (opt) | `ojbs-accounts` | 1.0.12 (2026-11-10) | major behind (only if rustls path used) |
| `ring 0.17`, `zeroize 1`, `base64 0.22`, `uuid 1` | `ojbs-accounts` | ring 0.17 line / zeroize 1 / base64 0.23.1 / uuid 1.29.3 | base64 +1 major |
| `serde 1` / `serde_json 1` | 9 / 10 crates | serde 1 / serde_json 1.0.157 | current |
| `flate2 1` | `ojbs-decomp`, `ojbs-proto`, `ojbs-replay`, `native-bench` | 1.1.11 | current |
| `crc32fast 1` | `ojbs-decomp`, `ojbs-replay` | 1.x | current |
| `image-webp 0.2.5` (vendored) | `ojbs-render` | 0.2.5 (2026-12-02) | **same version as upstream** |
| `lz4`, `zstd` (optional features) | `ojbs-replay` | lz4_flex 0.14.2 / zstd 0.14.5 | not wired |

`ojbs-decomp`'s description says "zip/jar reader" but the manifest pulls only `flate2` + `crc32fast`; there is no `zip` dependency. `[WEB]`

---

## 2. Crate survey (all `[WEB]`, crates.io API 2026-12-18)

### 2.1 JVM side — JNI / JVMTI / classfiles

| Crate | Latest stable | License | Last publish | What it solves for us |
|---|---|---|---|---|
| `jni` | 0.22.5 | MIT OR Apache-2.0 | 2026-12-15 | Typed JNI from Rust. 0.22 API surface (docs.rs index): `JavaVM`, `Env`, `EnvUnowned`, `JObject`, `JClass`, `JString`, `Global`, `Auto`, `JNIVersion`, `NativeMethod`, `MonitorGuard`, macro `bind_java_type`. Features `default`, `invocation` (embed/launch a JVM from Rust), `_cfg_test`; MSRV 1.85. `JNIEnv` exists in 0.21 but its 0.22.5 docs page is 404. |
| `jni-sys` | 0.4.1 | MIT OR Apache-2.0 | 2026-03-22 | Raw `jni.h` ABI types for hand-rolled entry points; no ergonomics. |
| `jvmti-bindings` | 3.0.2 | MIT OR Apache-2.0 | 2026-08-19 | **Ours.** Complete JNI + JVMTI in one crate, zero third-party deps. Docs index: `Jvmti`, `JniEnv`, `describe_jni_result`, `get_default_callbacks`, `set_global_agent`. Features: `advanced`, `default`, `embed`, `heap-graph`. MSRV 1.85. 3.0 is a deliberate break from all 2.x (parallel `*_with_jvmti` callbacks removed, canonical typed callbacks). 16,054 all-time downloads. |
| `jvmti-rs` | 0.17.0 | Apache-2.0 | 2024-08-03 | Older alternative JVMTI bindings; 1,372 downloads, no publish since 2024-08; effectively stale. |
| `jvmti` | 0.5.0 | Apache-2.0 | 2022-10-12 | Stale (last publish 2022). |
| `jni-simple` | 0.4.0 | MIT OR Apache-2.0 | 2026-08-03 | Simpler JNI+JVMTI wrapper (`AlexanderSchuetz97/jni-simple`), 92,282 downloads. Backup if jvmti-bindings ergonomics bite. |
| `jvmti2` | 0.0.2 | — | 2026-03-10 | 0.0.x, skip. |
| `classfile-parser` | 0.3.8 | MIT | 2024-10-10 | Java class-file parser (alternative to our own in `ojbs-decomp`). |
| `cafebabe` | 0.9.0 | 0BSD | 2025-06-03 | Lightweight class-file parser; 78k downloads. |

**Read:** `jvmti-bindings 3` already supplies the JNI side (`JniEnv`) next to `Jvmti`, so adding `jni 0.22` is only for (a) `bind_java_type` typed bindings to specific MC 1.8.9 classes or (b) the `invocation` feature to boot a JVM from Rust. Do not pull both for the same calls. `[INFERRED]`

### 2.2 OpenGL / GPU / windowing

| Crate | Latest stable | License | Last publish | What it solves for us |
|---|---|---|---|---|
| `glow` | 0.18.0 | MIT OR Apache-2.0 OR Zlib | 2026-07-09 | Raw GL/GLES binding over the context we already have. No loader/window; features `debug_automatic_glGetError`, `debug_trace_calls`. Only live raw-GL crate found. 72.9M downloads. |
| `gl` | 0.14.0 | Apache-2.0 | 2019-10-03 | Stale GL bindings. Do not. |
| `gl46` | 0.2.1 | Zlib OR Apache-2.0 OR MIT | 2021-03-08 | GL 4.6 only, stale (45k downloads). Do not. |
| `wgpu` | 31.0.1 | MIT OR Apache-2.0 | 2026-12-05 | Cross-backend GPU (DX12/Vulkan/GL). The renderer of `makoclient` (`30.0.1`), `aero` (`30.0`), Pomme/Eternal, Horizon, `torch-client`. 64.9M downloads. |
| `ash` | 0.38.0+1.3.281 | MIT OR Apache-2.0 | 2024-04-01 | Raw Vulkan bindings; `Ruthenium` patches it from git because 0.38 lacks Vulkan 1.4.3 extensions. |
| `winit` | 0.30.13 | Apache-2.0 | 2026-12-08 | Cross-platform window + input loop. `0.31.0-beta.5` is the current prerelease on the README. Features include `rwh_05`, `rwh_06`, `serde`, `wayland`, `x11`. |
| `windows` | 0.101.0 | MIT OR Apache-2.0 | 2026-11-30 | Win32 bindings; we use 0.58 (see §1). |
| `raw-window-handle` | 0.6.2 | MIT OR Apache-2.0 OR Zlib | 2024-05-17 | Handle bridge between winit and GL/GPU. |
| `softbuffer` | 0.4.8 | MIT OR Apache-2.0 | 2025-12-13 | CPU framebuffer to a window (no GPU needed). |
| `pixels` | 0.17.2 | MIT | 2026-07-14 | Tiny GPU-backed pixel framebuffer. |
| `rfd` | 0.18.0 | MIT | 2026-11-07 | Native file dialogs for launcher/tools. |
| `muda` | 0.22.3 | Apache-2.0 OR MIT | 2026-12-17 | Native menu bars. |

**Read:** 1.8.9 draws with legacy GL in the JVM; a Rust overlay either (a) stays on Win32/GDI (what `ojbs-hud` does now), (b) hooks the JVM's GL and uses `glow 0.18`, or (c) is a separate client window on `wgpu 31 + winit 0.30`. `gl`/`gl46` are not options. `[INFERRED]`

### 2.3 Text

| Crate | Latest stable | License | Last publish | What it solves for us |
|---|---|---|---|---|
| `fontdue` | 0.9.5 | MIT OR Apache-2.0 OR Zlib | 2026-10-19 | **Ours** (`ojbs-hud`). Rasterizer + `layout`. Features `default`, `parallel`, `simd`, `std`; we enable neither `parallel` nor `simd`. Used by `makoclient` (0.9.5) too. |
| `ab_glyph` | 0.2.33 | Apache-2.0 | 2026-12-11 | Outline glyph loading/scaling/rasterizing; the glyph layer under egui. 63.6M downloads. |
| `cosmic-text` | 0.19.0 | MIT OR Apache-2.0 | 2026-04-22 | Full shaping + multi-line layout + BiDi + font fallback. Heavier than fontdue; 16.4M downloads. |
| `swash` | 0.2.11 | Apache-2.0 OR MIT | 2026-12-14 | Font introspection, complex shaping, glyph rendering. |
| `rustybuzz` | 0.20.1 | MIT | 2024-11-12 | HarfBuzz shaping port (used by `Ruthenium` with `fdsm` distance-field glyphs). |
| `ttf-parser` | 0.25.1 | MIT OR Apache-2.0 | 2024-11-29 | Zero-allocation TrueType/OpenType parser (used by Ruthenium). |
| `fdsm` | 0.8.0 | MIT | 2025-10-02 | Multi-channel signed distance field glyph generation (Ruthenium uses it for crisp scaled text). |

**Read:** for Lunar-style HUD quality the missing piece is not another rasterizer, it is `fontdue` with a `(char, px)` glyph cache plus `swash`/`ab_glyph` only if we need outlines/distance fields. `research/70` already ranks the glyph cache as the HUD win. `[INFERRED]`

### 2.4 Images / codecs / compression / archives

| Crate | Latest stable | License | Last publish | What it solves for us |
|---|---|---|---|---|
| `image` | 0.25.10 | MIT OR Apache-2.0 | 2026-03-10 | Feature-gated PNG/JPEG/WebP/GIF decode for cosmetics, icons, skins. `makoclient` uses `default-features = false, features = ["png","jpeg","webp"]`; `aero` uses `["png"]`. |
| `png` | 0.18.1 | MIT OR Apache-2.0 | 2026-02-14 | PNG decode/encode alone; `makoclient` and `aero` (via image) and `mcrs` 0.18.1. |
| `image-webp` | 0.2.5 | MIT OR Apache-2.0 | 2026-12-02 | **Ours, vendored at the same 0.2.5.** Pure-Rust WebP. |
| `zune-jpeg` | 0.5.17 | MIT OR Apache-2.0 OR Zlib | 2026-12-16 | Fast JPEG decoder (if we want JPEG without `image`). |
| `fdeflate` | 0.3.7 | MIT OR Apache-2.0 | 2024-12-06 | Fast deflate for PNG; `Ruthenium` optimises it. |
| `zip` | 9.10.0 | MIT | 2026-12-18 | ZIP/JAR read+write. MSRV 1.89. `makoclient` pins 9.1.3, `aero` 8.6, Pomme/Eternal 9.0. We have no `zip` dep — `ojbs-decomp` walks archives itself over `flate2` + `crc32fast`. |
| `flate2` | 1.1.11 | MIT OR Apache-2.0 | 2026-11-06 | **Ours.** zlib-rs backend is what mako/aero/Azalea enable. |
| `lz4_flex` | 0.14.2 | MIT | 2026-11-15 | Pure-Rust LZ4; `ojbs-replay` has an `lz4` feature not yet backed by a crate. |
| `zstd` | 0.14.5 | BSD-3-Clause | 2026-11-24 | Zstd bindings; `ojbs-replay` has a `zstd` feature not yet backed. |
| `memmap2` | 0.9.12 | MIT OR Apache-2.0 | 2026-10-21 | Mapped file IO for jar/asset scans. |

### 2.5 SIMD

| Crate | Latest stable | License | Last publish | What it solves for us |
|---|---|---|---|---|
| `std::simd` (`portable_simd`) | nightly only, #86656 | — | — | Not usable on our stable 1.100.1 toolchain. Keep behind a `cfg` or skip. |
| `wide` | 1.8.0 | Zlib OR Apache-2.0 OR MIT | 2026-12-13 | Stable portable integer/float SIMD (`u8x16`, `f32x8`, …). 118M downloads. Good for vertex/color packing, PNG filters, glyph atlas clears. |
| `pulp` | 0.22.3 | MIT | 2026-06-20 | Runtime multiversioned SIMD (AVX2/NEON dispatcher) with `Simd` trait. Heavier; use in mesh/culling kernels only. |
| `simd-json` | 0.19.0 | Apache-2.0 OR MIT | 2026-10-27 | SIMD JSON; `Azalea` pins 0.19.0. Apollo config/chunk JSON at high volume only. |

### 2.6 Math

| Crate | Latest stable | License | Last publish | What it solves for us |
|---|---|---|---|---|
| `glam` | 0.34.3 | MIT OR Apache-2.0 | 2026-11-08 | `Mat4`/`Vec3`/`Quat`, SIMD-backed, `bytemuck` feature. Every live Rust MC client uses it (`makoclient` 0.30, `aero` 0.33, Pomme/Eternal 0.34, `mcrs` 0.33.12, `Azalea` re-exports through bevy_math). 229M downloads. Our repo has no math crate (waypoint/3D work is hand-rolled). |
| `nalgebra` | 0.35.0 | Apache-2.0 | 2026-05-24 | General linear algebra, statically sized matrices; `Ruthenium` uses it (for Vulkan matrices / rotations). Heavier compile. |
| `cgmath` | 0.17.0 | Apache-2.0 | — | Used only by the legacy Leafish/Stevenarella generation; not recommended. |

### 2.7 Profiling

| Crate | Latest stable | License | Last publish | What it solves for us |
|---|---|---|---|---|
| `tracy-client` | 0.19.1 | MIT/Apache-2.0 | 2026-11-27 | Tracy frame/zone profiler client. Features incl. `enable`, `ondemand`, `code-transfer`, `context-switch-tracing`, `crash-handler`, `fibers`, `sampling`, `system-tracing`, `broadcast`, `manual-lifetime`, `callstack-inlines`. MSRV 1.70. Needs the Tracy viewer to read captures. `makoclient` exposes a `tracy` cargo feature (`profiling/profile-with-tracy`). |
| `puffin` | 0.20.0 | MIT OR Apache-2.0 | 2026-03-18 | In-process scoped profiler with its own viewer (Embark). Simpler than Tracy. |
| `profiling` | 1.0.18 | MIT OR Apache-2.0 | 2026-05-04 | Facade over tracy/puffin/superluminal; `makoclient` and `mako-render` already depend on it. |
| `superluminal-perf` | 0.4.0 | MIT OR Apache-2.0 | 2025-05-07 | Superluminal markers (Windows-first). |
| `divan` | 0.1.21 | MIT OR Apache-2.0 | 2025-04-10 | Benchmark harness; `makoclient` uses it (`codec`, `mesher` benches). |

### 2.8 Allocators

| Crate | Latest stable | License | Last publish | What it solves for us |
|---|---|---|---|---|
| `mimalloc` | 0.1.52 | MIT | 2026-05-22 | Drop-in `#[global_allocator]`. Features `override`, `secure`, `v2`, `extended`, `local_dynamic_tls`, `no_thp`, `win_direct_tls`. `makoclient` sets `mimalloc = { version = "0.1", default-features = false }` + `libmimalloc-sys` extended; `aero` links `libmimalloc-sys 0.1.49` and calls purge at transitions. |
| `tikv-jemallocator` | 0.8.0 | MIT/Apache-2.0 | 2026-12-06 | jemalloc for host-side Rust binaries. Builds a C toolchain; wrong fit for a DLL injected into a JVM (imports its own malloc symbols). |
| `libmimalloc-sys` | 0.1.x | MIT | — | Raw mimalloc control (`mi_collect`) when the `mimalloc` wrapper's surface is not enough. |

### 2.9 Async / IO / HTTP / WS

| Crate | Latest stable | License | Last publish | What it solves for us |
|---|---|---|---|---|
| `tokio` | 1.54.2 | MIT | 2026-12-11 | Runtime for async HTTP/WS/Apollo transports in a standalone client. `Azalea`, `Pomme`, `Eternal`, `mcrs`, `torch-client` all pin 1.x. Our repo: none (blocking `ureq`). |
| `mio` | 1.2.6 | MIT | 2026-12-11 | Event loop under tokio; only if we need epoll/IOCP directly. |
| `ureq` | 3.6.0 | MIT OR Apache-2.0 | 2026-12-05 | Blocking HTTP. We pin 2.x. 3.6.0 changelog: rustls defaults to aws-lc-rs for PQ key exchange; `Agent::shutdown()` (3.5.0) interrupts in-flight requests; chunked/Content-Length connection reuse fixes. Docs.rs has no 2→3 migration text on the crate root, treat as a rewrite. |
| `rustls` | 0.23 line | Apache-2.0 OR ISC OR MIT | — | **Ours (optional in accounts).** |
| `webpki-roots` | 1.0.12 | CDLA-Permissive-2.0 | 2026-11-10 | Root store; we pin 0.26. |
| `reqwest` | 0.13.5 | MIT OR Apache-2.0 | 2026-09-08 | Async HTTP; `aero` pins 0.12 (rustls-tls, socks), Pomme/Eternal 0.13, `mcrs` 0.13. |
| `hyper` | 1.13.1 | MIT | 2026-12-07 | Under reqwest. |
| `tungstenite` | 0.30.0 | MIT OR Apache-2.0 | 2026-07-11 | Blocking WS client/server. |
| `tokio-tungstenite` | 0.30.0 | MIT | 2026-07-11 | Async WS; `research/66` already flags adding tokio-tungstenite when the socket lands. |
| `tokio-rustls` | 0.26.6 | MIT OR Apache-2.0 | 2026-09-28 | TLS for tokio streams (WS over TLS). |

### 2.10 Serialization / protobuf / CLI

| Crate | Latest stable | License | Last publish | What it solves for us |
|---|---|---|---|---|
| `serde_json` | 1.0.157 | MIT OR Apache-2.0 | 2026-12-07 | **Ours (10 crates).** |
| `simd-json` | 0.19.0 | Apache-2.0 OR MIT | 2026-10-27 | SIMD JSON (Azalea 0.19.0). |
| `prost` | 0.14.6 | Apache-2.0 | 2026-11-12 | Protobuf runtime; `prost-build` needs `protoc` on PATH (protoc bundling removed at prost-build 0.11). |
| `buffa` | 0.9.2 | Apache-2.0 | 2026-09-03 | Anthropic's pure-Rust protobuf, editions-first, owned type + zero-copy `MessageView<'a>`; README claims full conformance suite (binary, JSON, text) with zero expected failures. `buffa-build` 0.9.2 (1.27M downloads), `buffa-reflect` 0.9.2. 13.1M downloads on buffa itself. |
| `clap` | 4.6.10 | MIT OR Apache-2.0 | 2026-11-24 | CLI args for `ojbs-decomp`, `ojbs-launch`, benches. 1.49B downloads. |
| `anyhow` / `thiserror` | 1.0.105 / 2.0.21 | MIT OR Apache-2.0 | 2026-11-23 / 2026-09-23 | Error handling; `makoclient` uses anyhow+thiserror 2, `aero` uses both. Our repo uses neither yet (plain `Result`). |
| `tracing` / `log` | 0.1.45 / 0.4.35 | MIT | 2026-12-14 / 2026-10-30 | Logging/tracing; `aero` uses tracing, `makoclient` uses log+env_logger. |
| `parking_lot` | 0.13.0 | MIT OR Apache-2.0 | 2026-10-21 | Faster mutex/rwlock for hot shared state. |
| `rayon` | 1.12.0 | MIT OR Apache-2.0 | 2026-04-14 | Data-parallel meshing; `makoclient`/`aero` both use it. |
| `crossbeam-channel` | 0.5.17 | MIT OR Apache-2.0 | 2026-09-05 | MPMC channels; Leafish uses it. |
| `bytemuck` | 1.25.2 | Zlib OR Apache-2.0 OR MIT | 2026-07-19 | POD casts for vertex/uniform buffers; both 1.8.9 clients use it with `derive`. |
| `getrandom` | 0.4 | MIT OR Apache-2.0 | — | `makoclient` pins 0.4. |

---

## 3. Rust Minecraft clients and the crates they actually pull

All `[WEB]` from the repo's `Cargo.toml` (raw.githubusercontent, default branch), 2026-12-18. Stars/push from the GitHub API.

| Project | 1.8.9? | Stars / last push | License | Edition / MSRV | Core crate stack |
|---|---|---|---|---|---|
| **`makoclient/makoclient`** | **yes** (plus v774) | 8 / 2026-12-19 | GPL-3.0 | 2024 / 1.90 | `wgpu 30.0.1`, `winit 0.30.13`, `glam 0.30` (+bytemuck), `fontdue 0.9.5`, `image 0.25` (png/jpeg/webp), `png 0.18`, `image-webp 0.2`, `zip 9.1.3` (deflate-flate2-zlib-rs), `flate2 1` (zlib-rs), `mimalloc 0.1` + `libmimalloc-sys`, `rayon 1`, `pollster 0.4`, `profiling 1` (+`tracy` feature), `divan 0.1`, `log 0.4` + `env_logger 0.11`, `serde`/`serde_json 1` (float_roundtrip), `thiserror 2`, `anyhow 1`, `base64 0.22`, `getrandom 0.4`, `jiff 0.2`, `arboard 3.7`, `cpal 0.18`, `lewton 0.10`, `rustc-hash 2`, `socket2 0.6`, `if-addrs 0.13`; protocol: `aes 0.9`, `cfb8 0.9`, `rsa 0.10` (pkcs1v15), `sha1 0.11`, `sha2 0.11`, `hickory-resolver 0.26`; HTTP `reqwest 0.13` (blocking, native-tls); lints `unsafe_code = "forbid"`. Workspace crates: `mako-{assets,audio,auth,client,client-base,client-cosmetics,client-v774,client-survival,import,launcher-core,integrated-server,inventory,mods,peakstone,physics,physics-v774,protocol,particles,render,sysmem,world,world-v774}` + `peakstone-host`. |
| **`lettingtimetell/aero-client`** | **yes** (1.8.9 + 1.7.10) | 4 / 2026-12-18 | GPL-3.0 | 2021 / — (workspace version 1.2.0) | `mc-rs` workspace, 25 manifests. `wgpu 30.0`, `winit 0.30`, `glam 0.33`, `bytemuck 1`, `pollster 1.0.3`, `image 0.25` (png), `zip 8.6` (deflate), `flate2 1`, `rayon 1`, `mimalloc` (via `libmimalloc-sys 0.1.49` v2 feature in `mc-render`), `hecs 0.11`, `slotmap 1`, `reqwest 0.12` (rustls-tls, socks), `tokio 1` (rt/time/macros), `tokio-util 0.7` (codec), `tracing 0.1` + `tracing-subscriber 0.3`, `serde`/`serde_json 1` (arbitrary_precision), `thiserror 2`, `anyhow 1`, `uuid 1`, `sha1 0.10`, `sha2 0.10`, `md-5 0.10`, `base64 0.22`, `aes-gcm 0.10`, `getrandom 0.2`, `directories 6`, `lewton 0.10`, `kira 0.12` (cpal), `rustc-hash`, `proptest 1`, `wiremock 0.6`; protocol crypto pinned at `aes 0.8.4`/`cfb8 0.8.1`/`rsa 0.9.10` on purpose (cfb8 0.9 moves to cipher 0.5 and breaks `BlockEncryptMut` pairing); `vendor/wgpu-hal` patched locally. |
| `6a0/Ruthenium` | no (26.3) | 2 / 2026-12-18 | GPL-3.0-or-later (NOASSERTION) | 2024 / 1.100 | `ash` from git rev `80e58569` (0.38 lacks Vulkan 1.4.3 ext), `nalgebra`, `rustybuzz 0.20`, `ttf-parser 0.25`, `fdsm 0.8` glyph SDFs, `image`, `png`, `fdeflate`, `symphonia`, `simba`, `num-traits`; `lto = "fat"`. |
| `PommeMC/Client` | no (26.3) | 306 / 2026-12-17 | GPL-3.0 | 2024 | `tokio 1` full, `reqwest 0.13` json, `glam 0.34`, `zip 9.0`, `base64 0.23`, `sha1_smol 1`, `rsa 0.10` pkcs1v15, `sha1 0.11`, `sha2 0.11`, `tracing 0.1` + subscriber, `self_cell 1.2`, `directories 6`, `tempfile 3`, `regex 1`, `chrono 0.4.44`, `rand 0.10.2`, `pyronyx =0.5.1` (Vulkan). |
| `EternalCoder454/Eternal-Client` | no (26.4) | 0 / 2026-12-19 | GPL-3.0 | 2024 | Declares the same `pomme-*` members as Pomme (plus `eternal-*` crates); `foldhash 0.2`, `tokio 1` full, `reqwest 0.13`, `glam 0.34`, `zip 9.0`. Sharing Pomme's member names is read here as a fork/continuation `[INFERRED]`. |
| `azalea-rs/azalea` | no (26.4.1) | 846 / 2026-12-18 | MIT | 2024 | `bevy_app`/`bevy_ecs`/`bevy_utils`/`bevy_tasks`/`bevy_time` 0.20.1, `tokio 1.54.1`, `reqwest 0.13.5`, `simd-json 0.19`, `flate2 1.1.11` (zlib-rs), `aes 0.9.4`, `cfb8 0.9.1`, `rsa 0.10`, `sha1 0.11`, `sha2 0.11.1`, `x25519-dalek 3.0.0`, `hmac-sha256 1.1.15`, `md-5 0.11`, `crc32c 0.6.9`, `compact_str 0.10`, `parking_lot 0.13`, `rustc-hash 2.1.3`, `hickory-resolver 0.26.3`, `indexmap 2.14`, `uuid 1.29`, `tracing 0.1.44`, `thiserror 2.0.21`, `socks5-impl 0.10.3`, `simdnbt 0.11` (git), `criterion 0.8.2`. |
| `horizon-rust/horizon` | no (26.3) | 15,250 / 2026-12-19 | NOASSERTION | — | ~100-crate workspace (full list in `research/39`); root manifest declares `horizon-simd`, `third_party/wgpu-hal`, `third_party/naga`, `third_party/libmimalloc-sys` as excluded/pinned. |
| `Lea-fish/Leafish` | older MC | 919 / 2024-08-02 | MIT/Apache-2.0 | 2018 | Previous-gen stack: `winit 0.29`, `glow 0.13`, `glutin 0.31`, `glutin-winit 0.4`, `cgmath 0.17`, `zip 0.6`, `image 0.25`, `flate2 1` (rust_backend), `base64 0.22`, `bevy_ecs 0.13`, `reqwest 0.11` (blocking), `rayon 1.5`, `dashmap 5.5`, `parking_lot 0.12`, `crossbeam-channel 0.5`, `structopt 0.3`, `rfd 0.14`, `collision 0.20`, `rsa_public_encrypt_pkcs1 0.4`, `rand_pcg 0.3`. Dormant since 2024-08. |
| `iceiix/stevenarella` | older MC | 1,544 / 2026-11-21 | Apache-2.0 | rust-version 1.64 | `winit 0.27.5`, `glow 0.11.2`, `glutin 0.29`, `cgmath 0.17`, `zip 0.6.3`, `image 0.25.8`, `flate2 1.0.25`, `base64 0.13.1`, `rand 0.8.5`, `reqwest 0.11.13` blocking, `structopt 0.3.26`, `collision 0.20.1`, `dirs 4`, `lazy_static`, `wasm-bindgen`; builds `cdylib` for web. |
| `TheDarkSword/DarkClient` | MC injection client | 88 / 2026-11-16 | GPL-3.0 | — (master) | **`jni = "0.21"`**, `egui 0.29` + `eframe 0.29`, `ilhook` (vendored), `ctrlc`-style `ctor 0.2.8`, `libc 0.2`, `dashmap 6.1`, `sysinfo 0.37.2`, `crossterm 0.29`, `syn 2` + `quote 1`, `thiserror 2`, `log 0.4.25` + `simplelog 0.12.2`. Closest live evidence of a Rust→JVM Minecraft agent built on `jni`. |
| `mcre-engine/mcre` | clone, not MC wire | 42 / 2026-10-26 | MIT | rust-version 1.97 | `jni = { version = "0.22", features = ["invocation"] }`, `bevy_ecs 0.20.1` + `bevy_*`, `glam 0.33.12`, `tokio 1` full, `reqwest 0.13` (json/stream/rustls), `zip 8`, `png 0.18.1`, `crc32c 0.6.8`, `flate2 1.1.5`, `ureq 3.4`, `uuid`, `rand 0.10.0-rc.5`, `rustc-hash 2.1.1`, `snap 1.1.1`; `mcje` crate wraps a JVM. |
| `torch-client/torch-client` | multi via Azalea | 55 / 2026-12-15 | AGPL-3.0 | — | Bevy-based (`bevy` 0.20-era features list), depends on `azalea` (incl. `azalea-crypto`, `azalea/packet-record`, `azalea/multiversion`), `wgpu`/`naga` (shader_support, opengl→gles), `mlua` (lua_mods), `libloading` (singleplayer), `reqwest`+`rustls`+`sha1`/`sha2`, `rodio` (audio), `seedcrack`, `parking_lot/deadlock_detection`. Feature-gated build (30+ features). |
| `PfauLabs/mcrs` | Java Edition clone | 80 / 2026-12-18 | Apache-2.0 | — | `bevy_ecs 0.20.1` + `bevy_app/utils/time/asset/reflect`, `glam 0.33.12` (all-types), `ureq 3.4`, `flate2 1.1.5`, `png 0.18.1`, `tokio 1.48` full, `snap 1.1.1`, `crc32c 0.6.8`, `bitfield-struct 0.12.1`, `hashbrown 0.16.1`, `indexmap 2.12`, `rustc-hash 2.1.1`, `unicode_names2 3.1`, `ra_ap_rustc_lexer 0.185`, `syn 2`. |

**Cross-project takeaways** `[INFERRED]` from the table above:

- `wgpu` + `winit` + `glam` + `bytemuck` + `image`/`png`/`image-webp` is the unanimous choice for new Rust MC clients; `glow` now shows up only in the 2018-2022 generation (Leafish, Stevenarella).
- `zip` major differs by age (8.6 vs 9.x) but both 1.8.9 Rust clients use `zip` for jars; our `ojbs-decomp` re-implements that path on `flate2`+`crc32fast`.
- Only the JVM-injection projects use `jni` (`DarkClient` 0.21, `mcre` 0.22). No Rust MC client crate found uses `jvmti-bindings` — that lane is ours alone. `[WEB]` for the manifests; `no-data` for any other Rust JVMTI MC agent in this sweep.
- `profiling` facade + optional tracy is the mako pattern (dev-facing, off by default); `tracing` is the aero/Pomme pattern.

---

## 4. Ranked top 10 — what to take next

Ranked by value to this repo (Rust core + Java 8 helper, external HUD, JVMTI agent, decompiler/proto crates) against cost. All picks `[INFERRED]`; versions above are `[WEB]`.

1. **`glow 0.18.0`** — the missing piece if the Rust side ever draws into the running game's GL context (ESP/glow/3D HUD). Tiny, no window or runtime attached, only live raw-GL binding. Cost: low. Risk: no loader included — the GL function pointers must come from the JVM's context.
2. **`glam 0.34.3`** (+ `bytemuck` derive) — 3D math for waypoints/ESP/projection; every 1.8.9 Rust client is on it; our repo has no math crate at all. Cost: near zero.
3. **`fontdue` feature check + `swash 0.2.11` (or `ab_glyph 0.2.33`)** — we already ship `fontdue 0.9` in `ojbs-hud`; enable `parallel`/`simd` or add a `(char, px)` cache first (`research/70`), then shaping only if cosmetic/Unicode text needs it. Cost: low.
4. **`image 0.25.10` + `png 0.18.1`** — PNG/JPEG decode beside the WebP path so cosmetics/skins/icons are not WebP-only. Both 1.8.9 clients and `mcrs` carry `png 0.18.1`. Cost: low (feature-gate to `png`, `jpeg`).
5. **`jni 0.22.5`** — only if `ojbs-agent` wants `bind_java_type` typed access to MC classes or the `invocation` feature; do not duplicate the JNI bindings `jvmti-bindings 3` already provides. Cost: medium (0.22 is API-breaking vs 0.21 and MSRV 1.85 — we are on 1.100.1 already).
6. **`tracy-client 0.19.1`** (behind an off-by-default feature, or via the `profiling 1.0.18` facade as `makoclient` does) — the agent's hook path and HUD render loop need measured numbers, not guesses. Cost: low, dev-only.
7. **`mimalloc 0.1.52`** — `#[global_allocator]` for the Rust hosts (`ojbs-hud`, launcher, bench); both 1.8.9 clients do it. Do not use inside the agent DLL. Cost: low.
8. **`ureq 3.6.0`** — leave 2.x behind: 3.5/3.6 fixes are socket timeouts, CONNECT/SOCKS, connection reuse, and rustls now defaults to aws-lc-rs. Breaking API — budget a migration, not a bump. Paired: `webpki-roots 1.0.12`. Cost: medium.
9. **`windows 0.101.0`** — 43 minors ahead of our `0.58` across three crates; do it as its own ticket with a compile of `ojbs-hud`, `ojbs-launch`, `ojbs-apollo-mock`. Cost: medium, no new features needed.
10. **`prost 0.14.6` or `buffa 0.9.2`** — only when Apollo `.proto` codegen replaces hand-written codecs. `prost` costs a `protoc` on PATH; `buffa` is pure Rust/editions-first and has `buffa-build`. Cost: medium.

**Watch list (not top 10):** `wide 1.8.0` / `pulp 0.22.3` for stable SIMD (`std::simd` is nightly-only); `simd-json 0.19.0`; `zip 9.10.0` if `ojbs-decomp` ever drops its own archive walk; `clap 4.6.10` for tool CLIs; `tokio 1.54.2` + `tokio-tungstenite 0.30.0` when the native WS transport lands (`research/66`); `tikv-jemallocator 0.8.0` for host-side launcher only; `jni-simple 0.4.0` as backup JNI ergonomics; `thiserror 2.0.21`/`anyhow 1.0.105`.

---

## 5. Gaps / no-data

- No Rust MC client or agent found using `jvmti-bindings` or `jvmti-rs` — no prior art to copy for JVMTI ergonomics in this space. `no-data`
- `buffa`'s claim of passing the full protobuf conformance suite is from its README only; not independently verified here. `[WEB]` (README)
- Did not fetch the `prost` 2→3 or `windows 0.58→0.101` migration guides; upgrade cost in §4 is an estimate. `no-data`
- No crate in the survey was downloaded or built; nothing was compiled against this repo.
- Scratch `%TEMP%\swarm\intel1\` left empty — all fetches were in-memory.
