# intel-future-rust-profiling

**Date:** 2026-12-19. **Worker:** swarm `future5`. **Mission:** survey the Rust profiling and
optimisation toolchain (CPU, frame, benchmark, flamegraph, memory, SIMD) for this workspace and
say how to wire each tool into `ojbs-agent`, `ojbs-render` and `ojbs-core`.

**Writes:** this file only. Nothing under `crates/`, `java/` or an existing `research/*.md` was
modified. No crate was added, downloaded, built or executed for this survey. Scratch
`%TEMP%\swarm\future5\` was used for the fetched-text digest and left empty; every number below
comes from a URL fetched this pass or from a file already in this repo.

**Tags.** `[WEB]` = read this sweep from the URL named in §8 (crates.io API, raw GitHub README,
Intel release notes, repo source file). `[LOCAL]` = read from this repository (`Cargo.toml`,
`Cargo.lock`, `tools/native-bench/RESULTS.md`, `crates/**/src/**`). `[INFERRED]` = my reading for
our repo, not stated by a source. `no-data` = searched, nothing verifiable found.

**Toolchain on this machine** `[LOCAL]`: `rustc 1.100.1 (20ddd0171 2026-11-25)`,
`cargo 1.100.1 (3acc79c0c 2026-11-05)`, `stable-x86_64-pc-windows-msvc` (the only installed
toolchain). Platform is Windows in this workspace, so every "Windows" column below is about the
machine we actually build on.

**Related dossiers already in the repo** `[LOCAL]`: `research/99-intel-rust-ecosystem.md` §2.7
(crate-level survey of tracy/puffin/divan), `research/91-intel-performance.md` (1.8.9 performance
mods), `research/70-lunar-performance-from-source.md` (Lunar's own perf techniques), and
`tools/native-bench/RESULTS.md` (our measured Rust-vs-Java kernels through JNI). This file is the
toolchain-and-method companion: what each instrument answers, what it costs, and how to wire it.

---

## 0. TL;DR

1. **Benchmarks first, profiler second.** We own one harness (native-bench, hand-rolled timing)
   and no dev-dependency anywhere `[LOCAL]`. The cheapest real upgrade is `divan 0.1.21` as a
   dev-dependency in `ojbs-render` and `ojbs-core`; it is MIT/Apache, MSRV 1.80, pure Rust, and
   works offline once fetched. `criterion 0.8.2` is the statistical alternative (MSRV 1.86).
2. **`samply 0.13.1` is the one-zero-code profiler on Windows.** Its README says it works on
   Windows, macOS and Linux; on Windows it samples on- and off-CPU at a default 1 kHz and opens in
   the Firefox Profiler UI `[WEB]`. No instrumentation, no feature flags, works on the JVM
   process too.
3. **Tracy for zone timing, behind a feature.** `tracy-client 0.19.1` (MIT/Apache, MSRV 1.70)
   is the lowest-overhead way to put named zones around `jni_transform`/`jni_mesh` and the render
   hot paths; the viewer ships as Windows x64 binaries `[WEB]`. The `profiling 1.0.18` facade lets
   one `scope!` call dispatch to tracy, puffin or Superluminal `[WEB]`.
4. **`puffin 0.20.0` is the friendliest in-process profiler** (MIT/Apache, MSRV 1.92, edition
   2024). Its README measures scopes at 50-200 ns enabled and ~1 ns disabled on an M1 MacBook Pro
   `[WEB]`. Good for HUD/frame work; the macro cost is too high for per-block loops.
5. **`flamegraph 0.6.15` is the real cargo subcommand.** The crates.io name `cargo-flamegraph`
   is now a 0.0.1 security placeholder (Bloom Security, 2026-12-17) `[WEB]`; install
   `flamegraph` (MIT/Apache, MSRV 1.88). Windows native support is via `blondie`, with dtrace as
   an alternative; Linux uses `perf` `[WEB]`. `inferno 0.12.8` (CDDL-1.0) is the SVG layer.
6. **Windows has no `perf`.** Use samply, VTune or Superluminal; `perf` (Linux kernel, GPL-2.0)
   is for a Linux CI lane only. `VTune 2026.7` (released 2026-11-18) is the heavyweight
   hardware-counter/memory tool and it supports Windows hosts `[WEB]`.
7. **`heaptrack` is Linux-only** (KDE, LGPL-2.1-or-later; its README is titled "a heap memory
   profiler for Linux") `[WEB]`. On Windows the memory lane is `dhat 0.3.3` (MIT/Apache),
   mimalloc's own stats (`mi_stats_print`, `MIMALLOC_SHOW_STATS`), Tracy's memory plots, or VTune.
8. **JNI is the budget that decides everything in the agent.** Our own harness measured an empty
   native call at **24-32 ns** (31.3 ns in the raw run) `[LOCAL RESULTS.md]`. The agent already
   does the right things: direct `ByteBuffer`s via `direct_span`/`with_direct_buffer`,
   `GetPrimitiveArrayCritical` via `with_critical_array`, and primitive returns
   `[LOCAL native.rs:76,103,123]`.
9. **Don't set `panic = "abort"` for the agent.** Its JNI boundary is wrapped in `catch_unwind`
   (`guarded`, `native.rs:791`) so nothing unwinds into the JVM `[LOCAL]`. Abort would turn a
   caught panic into a process kill.
10. **Profile builds need symbols.** The workspace release profile sets `strip = true`
    `[LOCAL Cargo.toml:27-31]`, which erases exactly what Tracy, samply and VTune need. Add a
    `[profile.profiling]` (debug = 1, strip = "none") rather than changing release.

---

## 1. Baseline: what the workspace already is

All `[LOCAL]` this pass.

| Item | Value | Where |
|---|---|---|
| Workspace members | 12: `ojbs-core, ojbs-hud, ojbs-accounts, ojbs-decomp, ojbs-launch, ojbs-agent, ojbs-cosmetics, ojbs-render, ojbs-proto, ojbs-replay, ojbs-apollo-mock, tools/native-bench` | `Cargo.toml:3-16` |
| Edition / resolver | 2021, resolver 2 | `Cargo.toml:1-25` |
| Release profile | `opt-level = 3`, `lto = "thin"`, `codegen-units = 1`, `strip = true` | `Cargo.toml:27-31` |
| Toolchain | rustc/cargo 1.100.1, stable MSVC | `rustc --version` |
| Agent crate type | `cdylib` only (`ojbs_agent`) | `crates/ojbs-agent/Cargo.toml:7-9` |
| JNI cost | 24-32 ns per empty native call (31.3 ns raw) | `tools/native-bench/RESULTS.md:16,171` |
| Measured wins | transform 3.70x, mesh 1.25x, hash 1.20x, collision 1.05x, frustum 1.00x, light 0.72x, deflate 0.82x | `tools/native-bench/RESULTS.md:89-97` |
| Crossover (native wins above) | collision 64 boxes, frustum 384, transform 256, mesh 1 section, hash 768 B, deflate never | `tools/native-bench/RESULTS.md:103-113` |
| Existing bench harness | `tools/native-bench` (median of 9 rounds, 3 warmups, checksum to defeat elision) | `tools/native-bench/src/timing.rs:6-63` |
| Dev-dependencies / `[[bench]]` targets | none anywhere in the workspace | grep of every `Cargo.toml` |
| Registry cache | 107 `.crate` files; none of the profilers. `hashbrown 0.15.5` and `smallvec 1.16.6` are already in `Cargo.lock` as transitives | `%USERPROFILE%\.cargo\registry\cache`, `Cargo.lock:173,658` |

Two consequences worth stating plainly:

- `cargo bench --offline` cannot build any profiling crate today: the sources are not in the
  local registry cache and nothing is vendored but `image-webp`, `byteorder-lite` and
  `quick-error` `[LOCAL]`. One online `cargo fetch` (or `cargo vendor`) after adding the
  dev-dependency is required before the offline loop works.
- The bench profile inherits release, so benches already compile with thin LTO and one codegen
  unit. `[INFERRED]` from Cargo's documented profile inheritance. That is good for runtime
  representativeness and bad for compile time; a `[profile.bench]` override is the knob.

---

## 2. Instrument map: which tool answers which question

| Question | Instrument | Why it wins |
|---|---|---|
| Where does wall time go in a real game session, no code changes? | `samply`, `VTune`, `Superluminal`, `perf` (Linux) | Statistical sampling of stacks; no per-zone cost |
| Which named zone/frame owns the time in the agent or HUD? | `tracy-client`, `puffin` | Instrumented zones with frame boundaries |
| Is kernel X actually faster after my change? | `divan`, `criterion`, `native-bench`, `iai-callgrind` (Linux) | Controlled repetition, identical input, statistics |
| How much does the JNI crossing itself cost? | `native-bench` (empty `nop()` call), Tracy around the JNI entry | Already measured: 24-32 ns |
| What did the compiler emit / did it vectorize? | `cargo-show-asm`, `cargo-llvm-lines`, Compiler Explorer | Inspect the artifact, not the intent |
| Who allocates, how much, and from which stack? | `dhat`, `heaptrack` (Linux), mimalloc stats, Tracy memory, VTune memory analysis | Allocation sites with stacks |
| Give me an SVG flamegraph of a capture | `flamegraph` (cargo subcommand) → `inferno` | Windows-native capture via blondie/dtrace |
| Deterministic instruction-count A/B for CI | `iai-callgrind` (Valgrind; Linux only) | Removes machine noise from the comparison |
| What does a frame graph look like inside the running game? | Tracy or puffin viewer attached to the agent | Live, in context, per thread |

Principle: a sampler tells you *where*, a zone timer tells you *which of my functions*, a
microbenchmark tells you *whether the change helped*, and an allocation profiler tells you *why
it is slow in a way the CPU counter misses*. They are not substitutes.

---

## 3. Tool survey

Versions, publish dates, licenses and MSRVs below are from `https://crates.io/api/v1/crates/<name>`
on 2026-12-19 unless another URL is given `[WEB]`. Overhead figures are quoted only where a source
states one; the rest are tagged `[INFERRED]`.

### 3.1 Summary table

| Tool | Version (date) | License | Measures | Overhead | Windows | Our crate |
|---|---|---|---|---|---|---|
| `tracy-client` | 0.19.1 (2026-11-27); `tracy-client-sys` 0.31.0 | MIT OR Apache-2.0; sys: (MIT OR Apache-2.0) AND BSD-3-Clause | Named CPU zones, frames, locks, allocations, context switches, sampling, GPU | Low; enabled zones are ns-scale, disabled macros are no-ops `[INFERRED]` | Yes: viewer ships as Windows x64 binaries `[WEB]` | agent, render, core |
| `puffin` | 0.20.0 (2026-03-18); `puffin_egui` 0.30.0 | MIT OR Apache-2.0 | Scoped instrumentation, frame tree, thread streams | 50-200 ns/scope on; ~1 ns off (M1 measurement) `[WEB]` | Yes (pure Rust; egui viewer) `[INFERRED]` | agent (dev), hud |
| `profiling` | 1.0.18 (2026-05-04) | MIT OR Apache-2.0 | Facade: `scope!` dispatches to tracy/puffin/superluminal/optick/tracing | Depends on backend | Yes (backend-dependent) | all |
| `divan` | 0.1.21 (2025-04-10) | MIT OR Apache-2.0 | Wall-clock per iteration, argument matrices, counters | Dev-only harness | Yes `[INFERRED]` | render, core, agent kernels |
| `criterion` | 0.8.2 (2026-02-04) | Apache-2.0 OR MIT | Statistical wall-clock, baselines, HTML reports | Dev-only harness | Yes `[INFERRED]` | render, core |
| `iai-callgrind` | 0.16.2 (2026-12-04) | Apache-2.0 OR MIT | Instruction counts, cache behaviour via Valgrind; Linux perf | Very high (Valgrind), but deterministic `[INFERRED]` | **No** (Valgrind; Linux only) `[INFERRED]` | CI on Linux |
| `flamegraph` (cargo subcommand) | 0.6.15 (2026-11-02) | MIT OR Apache-2.0 | Sampling stacks → folded stacks → SVG | Sampler cost | Yes, native via `blondie`; dtrace alternative `[WEB]` | any binary |
| `cargo-flamegraph` (name) | 0.0.1 (2026-12-17) | MIT | **Nothing**: security placeholder by Bloom Security | n/a | n/a | do not install |
| `inferno` | 0.12.8 (2026-07-18) | CDDL-1.0 | Collapse/merge/sort stacks, generate flamegraph SVG | Post-processing only | Yes (pure Rust) `[INFERRED]` | post-processing |
| `pprof` | 0.15.0 (2025-07-23) | Apache-2.0 | In-process sampling → pprof/flamegraph output | Sampling | Unverified `[INFERRED]` | prefer samply |
| `samply` | 0.13.1 (2025-02-01) | MIT OR Apache-2.0 | Sampling profiler, 1 kHz default; on/off-CPU on Windows; Firefox Profiler UI | Low (sampling) `[INFERRED]` | Yes `[WEB README]` | any process |
| `perf` | ships with the Linux kernel | GPL-2.0 (kernel) | Sampling, hardware counters, tracepoints | Low (sampling) to high (tracepoints) | **No**, Linux only `[INFERRED]` | Linux CI |
| Intel VTune | 2026.7 (2026-11-18) | Proprietary, free standalone Intel license | Sampling hotspots, HW counters, memory access, threading, IO | Low for sampling, higher for memory/thread analyses `[INFERRED]` | Yes `[WEB]` | native agent / JVM |
| Superluminal + `superluminal-perf` | crate 0.4.0 (2025-05-07) | Crate MIT OR Apache-2.0; app commercial | ETW sampling + user markers | Low | Yes (Windows-native) `[INFERRED]` | agent markers |
| `heaptrack` | KDE release not verifiable (`no-data`); README read | LGPL-2.1-or-later `[WEB LICENSES file]` | Heap allocations with stacks, leaks, peak, temporary allocs | Only on the allocation path `[WEB]` | **No**, Linux collector `[WEB]` | Linux only |
| `dhat` | 0.3.3 (2024-02-04) | MIT OR Apache-2.0 | Heap profiling via global allocator; ad hoc profiling; DHAT JSON | High when enabled (every alloc + stack) `[INFERRED]` | Yes (Rust allocator wrapper) `[INFERRED]` | render, core |
| `mimalloc` / `libmimalloc-sys` | 0.1.52 / 0.1.49 (2026-05-22) | MIT | Allocator plus stats (`mi_stats_print`, `mi_collect`) | Near-system allocator speed | Yes (Microsoft upstream) `[WEB]` | host binaries only |

### 3.2 CPU sampling profilers

**samply 0.13.1.** `[WEB]` crates.io: MIT OR Apache-2.0, MSRV 1.77, published 2025-02-01.
`[WEB]` README (`github.com/mstange/samply`): "samply works on macOS, Linux, and Windows";
default sampling 1000 Hz (1 ms); on macOS and Windows it collects both on- and off-CPU samples,
on Linux only on-CPU; profiles are stored under `%LOCALAPPDATA%\samply\profiles\` on Windows and
open in the Firefox Profiler UI; the Microsoft Symbol Server is pre-configured for Windows
symbols; `samply record -a` records all processes on Windows. Overhead is sampling-shaped
`[INFERRED]`: a stack walk per millisecond per thread, low single-digit percent on a game
process, and it perturbs less than an instrumented build. This is the first tool to reach for on
this machine because it needs no code change at all.

**perf.** `[INFERRED]` Linux kernel tool (`tools/perf/`, `perf.wiki.kernel.org`), GPL-2.0 with
the kernel, no release of its own and no Windows build. It is the capture backend under
`flamegraph` on Linux and the reference sampler for `iai-callgrind`'s perf mode. On Windows the
replacements are samply, VTune, Superluminal or WPR/WPA (ETW).

**Intel VTune Profiler 2026.7.** `[WEB]` Intel's release notes page says the 2026 version's
release date is 2026-11-18 for 2026.7 (the search result summary also lists 2026.4 on 2026-08-06,
so the line updates roughly quarterly). Proprietary, free standalone or as part of the oneAPI
Base Toolkit. It measures CPU hotspots (sampling), hardware counters, memory access patterns,
threading/locks, I/O, and GPU. Windows is a supported host `[WEB]`. Overhead is low for hotspots
and high for memory/threading analyses `[INFERRED]`. Use it when the question is *hardware*
("is this memory-bound?", "where are the cache misses?") rather than *where is my function*.
Attach it to the JVM process and filter to the agent DLL, or run a native bench binary directly.

**Superluminal + superluminal-perf 0.4.0.** `[WEB]` crate: MIT OR Apache-2.0, 2025-05-07
(`github.com/EmbarkStudios/superluminal-perf-rs`). Superluminal itself (`superluminal.eu`) is a
commercial Windows-native ETW profiler `[INFERRED]`; the crate only adds user markers so the
capture shows our zone names. Overhead is marker-only and low. Only worth wiring if a license
exists; the same markers can go through the `profiling` facade instead.

### 3.3 Instrumentation profilers (zones and frames)

**tracy-client 0.19.1** (`tracy-client-sys` 0.31.0). `[WEB]` crates.io: MIT/Apache-2.0, MSRV
1.70; sys crate adds BSD-3-Clause for the bundled Tracy C++. Features read this pass include
`enable`, `ondemand`, `system-tracing`, `context-switch-tracing`, `sampling`, `code-transfer`,
`callstack-inlines`, `crash-handler`, `fibers`, `flush-on-exit`, `manual-lifetime`,
`only-localhost`, `timer-fallback`, `demangle`. `[WEB]` Tracy README: "real time, nanosecond
resolution, remote telemetry, hybrid frame and sampling profiler"; it profiles CPU zones, GPU,
memory allocations, locks, context switches; the releases ship compiled Windows x64 viewer
binaries. `[INFERRED]` Enabled zones cost a timestamp read plus a queue write (ns-scale);
with the `enable` feature off the macros compile to nothing. It can attach to a running game
process and stream over localhost, which is exactly what the agent needs.

**puffin 0.20.0.** `[WEB]` crates.io: MIT OR Apache-2.0, MSRV 1.92, edition 2024, 2026-03-18.
`[WEB]` README: scopes are "pretty light-weight, costing around 50-200 ns"; with the profiler
off the macros cost ~1 ns on an M1 MacBook Pro (plus stack space); you must call
`puffin::set_scopes_on(true)` and once per frame `GlobalProfiler::lock().new_frame()`. Macros
read from the source: `profile_function!`, `profile_function_if!`, `profile_scope!`. The viewer
is `puffin_viewer` or in-egui `puffin_egui 0.30.0`. `[INFERRED]` It is ergonomic for a loop that
runs once per frame (HUD, render scene) and too expensive for inner-loop instrumentation.

**profiling 1.0.18.** `[WEB]` crates.io: MIT OR Apache-2.0, MSRV 1.60; features `default`,
`procmacros`, `profile-with-optick`, `profile-with-puffin`, `profile-with-superluminal`,
`profile-with-tracing`, `profile-with-tracy`, `type-check`. `[WEB]` README: `profiling::scope!`
takes a name and optional tag, `profiling::function_scope!` and `#[profiling::function]` exist,
and the backend is selected by feature. This is the right dependency shape for us: one macro in
the source, tracy in the profiling build, nothing in the shipping build.

### 3.4 Microbenchmark harnesses

**divan 0.1.21.** `[WEB]` crates.io: MIT OR Apache-2.0, MSRV 1.80, 2025-04-10
(`github.com/nvzqz/divan`). Measures wall-clock per iteration, runs the same bench over an
argument matrix (`#[divan::bench(args = [1, 2, 4])]`), and prints a per-bench summary. It is a
dev-dependency only, so overhead in shipped code is zero. Windows works (pure Rust) `[INFERRED]`.
Its README shows `fn main() { divan::main(); }` and the args attribute `[WEB]`. Prefer it for our
kernels: less machinery than criterion and the API we verified this pass.

**criterion 0.8.2.** `[WEB]` crates.io: Apache-2.0 OR MIT, MSRV 1.86, 2026-02-04
(`github.com/criterion-rs/criterion.rs`, book at `criterion-rs.github.io/book/`). Measures
statistical wall-clock distributions, does outlier detection, compares against saved baselines
and renders HTML reports; default features are `rayon`, `plotters`, `cargo_bench_support`, with
`html_reports`, `csv_output`, `real_blackbox` and async features optional `[WEB]`. Its README
example uses `criterion::{criterion_group, criterion_main, Criterion}` and
`std::hint::black_box` `[WEB]`. It is the right tool when a change is a few percent and you need
a confidence interval rather than a vibe. Heavier compile, more deps.

**iai-callgrind 0.16.2.** `[WEB]` crates.io: Apache-2.0 OR MIT, MSRV 1.74.1, 2026-12-04;
the repository is now `gungraun/gungraun`. `[WEB]` README: it leverages Valgrind's Callgrind,
Cachegrind, DHAT and Linux perf to produce deterministic measurements (instruction counts, cache
misses), which is exactly what a noisy Windows box cannot give us. `[INFERRED]` Valgrind is a
Linux tool, so this is a Linux-CI-only lane; it is also 10-100x slower per run. Use it for
"did this change add instructions?" not for wall time.

**native-bench (ours).** `[LOCAL]` `tools/native-bench/src/timing.rs` calibrates a target duration,
warms up 3 rounds, takes the median of 9, and XORs return values so LLVM cannot delete the work.
It already compares Rust and Java through JNI. It is the proving ground for any kernel before a
profiler is pointed at it; the RESULTS table shows why (a 3x run-to-run swing on this machine, so
medians and ranges, never single runs).

### 3.5 Flamegraph pipeline

**flamegraph 0.6.15 (the `cargo flamegraph` subcommand).** `[WEB]` crates.io: MIT OR
Apache-2.0, MSRV 1.88, 2026-11-02 (`github.com/flamegraph-rs/flamegraph`). `[WEB]` README:
Linux support relies on `perf`; Windows has native support through the `blondie` library and
also works with `dtrace`; on Linux with lld/mold you must pass `--no-rosegment` or perf cannot
unwind accurately; the perf binary is not packaged for every kernel. Install with
`cargo install flamegraph` (not `cargo-flamegraph`; see below). It captures, folds and renders in
one command.

**The `cargo-flamegraph` name trap.** `[WEB]` crates.io says the crate `cargo-flamegraph` is
version 0.0.1, updated 2026-12-17, described as "Security placeholder reserved by Bloom Security
as part of Project Dibs" and licensed MIT. Installing that name gets a placeholder, not the tool.
The real subcommand comes from the `flamegraph` package.

**inferno 0.12.8.** `[WEB]` crates.io: CDDL-1.0, MSRV 1.71, 2026-07-18
(`github.com/jonhoo/inferno`). It is the Rust port of the FlameGraph tool suite: collapse, merge,
sort stacks and emit the SVG. It is a post-processor, not a sampler. CDDL is file-level
copyleft: fine as a dev/CLI dependency, but it is not a license to paste its source into a
shipped crate `[INFERRED]`.

**pprof 0.15.0.** `[WEB]` crates.io: Apache-2.0, MSRV 1.74, 2025-07-23
(`github.com/tikv/pprof-rs`). An in-process CPU profiler that emits pprof protobuf and can render
a flamegraph. Windows support was not verified this pass `[INFERRED]`; on this machine prefer
samply, which states Windows support in its README.

### 3.6 Memory profilers

**heaptrack.** `[WEB]` README (`github.com/KDE/heaptrack`): "a heap memory profiler for Linux";
it traces all allocations with stack traces, reports leaked, peak and temporary allocations;
"you only pay a price when you allocate memory -- time-intensive CPU calculations are not slowed
at all"; for Rust it needs `[profile.release] debug = true`, run on the built binary (not
`cargo run`), and it demangles Rust symbols if `rustc_demangle` is available. `[WEB]` The repo
carries `LICENSES/LGPL-2.1-or-later.txt` (LGPL-2.1-or-later). Windows is not supported by the
collector `[WEB README]`; a Linux CI lane or WSL with a Linux target is the only way to use it.

**dhat 0.3.3.** `[WEB]` crates.io: MIT OR Apache-2.0, 2024-02-04 (`github.com/nnethercote/dhat-rs`).
`[WEB]` README: heap profiling and ad hoc profiling for Rust, modelled on Valgrind's DHAT; the
output is read in DHAT's viewer. The usual shape `[INFERRED]` is a `dhat::Alloc` global allocator
plus a `dhat::Profiler` guard in `main`, enabled by a non-default feature so normal builds are
untouched. `[INFERRED]` It should work on Windows because it is a Rust allocator wrapper, but I
did not run it there; overhead is high while enabled (every allocation records a stack). Use it on
a bench binary or a short game capture, not on a full session.

**mimalloc stats.** `[WEB]` `mimalloc.h` (upstream `microsoft/mimalloc`) declares
`mi_stats_print(void* out)`, `mi_stats_print_out(mi_output_fun*, void*)`,
`mi_collect(bool force)` and `mi_heap_visit_blocks(...)`; `src/options.c` defines the
`mi_option_show_stats` option ("print statistics on termination"). The Rust wrapper is
`mimalloc 0.1.52` (MIT) with `libmimalloc-sys 0.1.49` `[WEB]`. This is not an allocation-site
profiler; it is a fast allocator with counters (pages, arenas, committed vs peak, per-size
classes). `[INFERRED]` Practically: set `MIMALLOC_SHOW_STATS=1` for a run, or call
`mi_stats_print(std::ptr::null_mut())` at a checkpoint, and diff before/after a workload.
Tracy and VTune can attribute the same allocations to stacks when that question matters.

**Tracy / VTune memory modes.** `[WEB]` Tracy's README lists memory allocations among what it
profiles; VTune has memory-consumption and memory-access analyses `[WEB intel release notes]`.
These are the only two Windows-capable options here that combine allocation data with the CPU
timeline.

---

## 4. Wiring into the three crates

### 4.1 The shape of the system

```
Minecraft 1.8.9 JVM
        │  JNI (24-32 ns per crossing  [LOCAL])
        ▼
ojbs-agent  (cdylib, JNI entries in src/native.rs)
        ├── ojbs-render   (WebP decode, atlas, fonts, molang, animation)
        ├── ojbs-core     (Apollo codec, serverdata, colour, waypoints)
        ├── ojbs-cosmetics
        └── ojbs-replay
```

Three different measurement environments, three different tools:

| Crate | Environment | Best instrument | Best bench |
|---|---|---|---|
| `ojbs-agent` | inside the JVM, crossed from Java | Tracy zones on the JNI entries + samply on the JVM process | inner kernels via `native-bench` (JNI cost measured separately) |
| `ojbs-render` | pure Rust, called from the agent | Tracy/puffin zones around decode/atlas/font | divan (criterion for small deltas) |
| `ojbs-core` | pure Rust, called from the agent | Tracy zones around Apollo decode and serverdata | divan (criterion for small deltas) |

### 4.2 `ojbs-agent`: instrument the boundary, bench the kernels elsewhere

The agent is a `cdylib` `[LOCAL Cargo.toml:7-9]`, so a `benches/` target cannot link its private
`native` module as-is. Two honest routes:

1. **In situ (recommended):** add Tracy spans to the JNI entries and profile the real game.
2. **Kernel bench (needs a two-line enabler):** `crate-type = ["cdylib", "rlib"]` and
   `pub mod native;` on the agent, then a divan bench. The repo already uses exactly that
   `["cdylib", "rlib"]` pattern in `tools/native-bench` for "the cdylib is what Java loads; the
   rlib lets the binary reuse the same kernels" `[LOCAL tools/native-bench/Cargo.toml:7-11]`.
   This ticket does not make that change.

Tracy through the `profiling` facade (works for agent, render and core in one pattern):

```toml
# crates/ojbs-agent/Cargo.toml
[features]
default = []
profile = ["dep:profiling", "profiling/profile-with-tracy"]

[dependencies]
profiling = { version = "1", optional = true }
```

```rust
// crates/ojbs-agent/src/native.rs, inside the JNI entry points
unsafe extern "system" fn jni_mesh(/* ... */) -> jni::jint {
    #[cfg(feature = "profile")]
    profiling::scope!("ojbs::jni_mesh");
    // existing body unchanged
    // ...
}
```

```rust
// same file: a span around the pure kernel is enough to separate
// crossing cost from work cost in the Tracy timeline
pub fn transform_points(/* ... */) {
    #[cfg(feature = "profile")]
    profiling::scope!("ojbs::transform_points");
    // existing body
}
```

Build and capture `[INFERRED]`:

```powershell
cargo build -p ojbs-agent --release --features profile,ojbs-agent/...   # build the agent with zones
# start the JVM with the agent, start the Tracy viewer, connect to localhost
# (the viewer is a Windows x64 binary from the Tracy releases  [WEB])
```

Notes that matter:

- The agent is loaded into the JVM; do not add a global allocator (mimalloc) there. It would
  interpose `malloc` for the whole JVM process `[INFERRED]`, and `research/99` already says "do
  not use inside the agent DLL" `[LOCAL research/99:224]`.
- Keep `catch_unwind` at the boundary `[LOCAL native.rs:791]`. Any benchmark that changes panic
  behaviour is measuring a different program.
- `ojbsHashBytes` already takes `byte[]` through `with_critical_array` (a `GetPrimitiveArrayCritical`
  path) and the mesh/transform entries use direct `ByteBuffer`s `[LOCAL native.rs:76-123,799-920]`.
  Instrumenting these entries shows whether time is in the crossing or in the kernel; the
  crossing is a known 24-32 ns `[LOCAL]`.

### 4.3 `ojbs-render`: divan first

Real entry points to bench `[LOCAL]`: `decode_webp`, `decode_webp_bytes`, `METADATA_MEMORY_LIMIT`
(`src/decode.rs:19,26`; re-exported in `lib.rs:27`), `AtlasBuilder::{new, with_max_size, insert,
finish}` (`src/atlas.rs:155,161,197,228`), `Font::from_ttf`, `string_width`, `wrap_text`
(`src/font.rs:438,113,170`), and the molang/animation evaluators (`src/molang.rs`,
`src/anim_state.rs`).

```toml
# crates/ojbs-render/Cargo.toml
[dev-dependencies]
divan = "0.1"

[[bench]]
name = "render"
harness = false
```

```rust
// crates/ojbs-render/benches/render.rs
use std::hint::black_box;

use ojbs_render::{decode_webp_bytes, AtlasBuilder, RgbaImage};

fn main() {
    divan::main();
}

// A real Lunar UI asset already in the repo, resolved from this bench file:
// crates/ojbs-render/benches -> ../../../ = workspace root.
const ICON_WEBP: &[u8] =
    include_bytes!("../../../research/16/lunar-ui/launcher/asar/dist/assets/iris.webp");

#[divan::bench]
fn webp_decode_icon() {
    let image = decode_webp_bytes(black_box(ICON_WEBP)).expect("the icon decodes");
    black_box(image);
}

fn tile(size: u32, seed: u32) -> RgbaImage {
    let mut pixels = Vec::with_capacity((size * size * 4) as usize);
    for y in 0..size {
        for x in 0..size {
            pixels.push((x as u8).wrapping_add(seed as u8));
            pixels.push((y as u8).wrapping_add(seed as u8));
            pixels.push(seed as u8);
            pixels.push(0xff);
        }
    }
    RgbaImage { width: size, height: size, pixels }
}

#[divan::bench(args = [16, 64, 256])]
fn atlas_insert_tiles(count: u32) {
    let tiles: Vec<RgbaImage> = (0..count).map(|i| tile(32, i)).collect();
    let mut builder = AtlasBuilder::new().with_max_size(2048);
    for t in &tiles {
        black_box(
            builder
                .insert(black_box(t))
                .expect("32x32 tiles fit a 2048 atlas"),
        );
    }
    black_box(builder.finish().expect("atlas finishes"));
}
```

Run `[LOCAL]`-aware commands:

```powershell
cargo fetch                          # once, online, after adding divan
cargo bench -p ojbs-render --offline
```

### 4.4 `ojbs-core`: divan on the codec and parsers

Real entry points `[LOCAL]`: `apollo::{encode_any, decode_any, encode_any_envelope,
decode_any_ext}` (`src/apollo.rs:1285-1315,879,1053`), `server_mappings::ServerMappings::from_json`
(`src/server_mappings.rs:139`), `colour::{render, styled_runs, strip_colour_codes}`
(`src/colour.rs:282,322,232`), and the `serverdata` extractors.

```toml
# crates/ojbs-core/Cargo.toml
[dev-dependencies]
divan = "0.1"

[[bench]]
name = "core"
harness = false
```

```rust
// crates/ojbs-core/benches/core.rs
use std::hint::black_box;

use ojbs_core::apollo::{decode_any, encode_any, ApolloMessage};
use ojbs_core::colour;
use ojbs_core::server_mappings::ServerMappings;

fn main() {
    divan::main();
}

const SERVERS_JSON: &str = include_str!("../tests/data/servers-sample.json");
const LEGACY_TEXT: &str = "\u{a7}aHello \u{a7}lworld \u{a7}r\u{a7}c123 \u{a7}kaabbcc";

#[divan::bench]
fn apollo_decode_show_waypoint() {
    let payload =
        encode_any(&ApolloMessage::Show("spawn".to_owned())).expect("Show encodes");
    let message = decode_any(black_box(&payload)).expect("Show decodes");
    black_box(message);
}

#[divan::bench]
fn server_mappings_parse_sample() {
    let mappings = ServerMappings::from_json(black_box(SERVERS_JSON)).expect("sample parses");
    black_box(mappings.len());
}

#[divan::bench]
fn colour_render_legacy_codes() {
    black_box(colour::render(black_box(LEGACY_TEXT)));
}
```

### 4.5 `ojbs-agent` kernel bench (after the rlib enabler)

```rust
// crates/ojbs-agent/benches/kernels.rs
// Requires: crate-type = ["cdylib", "rlib"] and `pub mod native;` in lib.rs.
use std::hint::black_box;

use ojbs_agent::native::{hash_bytes, transform_points};

fn main() {
    divan::main();
}

#[divan::bench(args = [256, 1024, 4096])]
fn transform_points_batch(n: usize) {
    let m = [1.0f32; 16];
    let xs = vec![0.5f32; n];
    let ys = vec![1.5f32; n];
    let zs = vec![2.5f32; n];
    let ws = vec![1.0f32; n];
    let mut ox = vec![0.0f32; n];
    let mut oy = vec![0.0f32; n];
    let mut oz = vec![0.0f32; n];
    let mut ow = vec![0.0f32; n];
    transform_points(&m, &xs, &ys, &zs, &ws, &mut ox, &mut oy, &mut oz, &mut ow);
    black_box(ox[0]);
}

#[divan::bench(args = [1024, 65536, 262144])]
fn hash_bytes_buffer(n: usize) {
    let data: Vec<u8> = (0..n).map(|i| i as u8).collect();
    black_box(hash_bytes(black_box(&data)));
}
```

The buffer setup is deliberately outside the timed body for the transform case (divan times
the whole function body, so this example pays for setup; move setup into a `divan::bench`
closure or a `OnceLock` when the setup cost rivals the kernel `[INFERRED]`).

### 4.6 Puffin in the HUD/frame loop

```toml
# crates/ojbs-hud/Cargo.toml (or a dev feature on any crate with a frame loop)
[dependencies]
puffin = "0.20"
```

```rust
fn frame() {
    puffin::profile_function!();
    puffin::GlobalProfiler::lock().new_frame();
    // ... HUD work; nested scopes:
    puffin::profile_scope!("hud_layout");
    // ...
}
```

Set `puffin::set_scopes_on(true)` once, and connect `puffin_viewer` (or embed `puffin_egui`) to
read it `[WEB README]`.

---

## 5. Rust performance patterns that matter for this repo

### 5.1 The JNI crossing budget

Numbers `[LOCAL tools/native-bench/RESULTS.md]`:

- Empty native call: **24-32 ns** (31.3 ns raw). That is the toll per crossing, before any work.
- Crossover where native starts winning: collision 64 boxes, frustum 384, transform 256
  points, mesh 1 section, hash 768 bytes. Deflate never wins.
- Game-realistic speedups: transform **3.70x**, mesh 1.25x, hash 1.20x, collision 1.05x,
  frustum 1.00x, light 0.72x, deflate 0.82x.

Rules that follow:

- **Batch, never per element.** One call per section/frame/waypoint-list, never per block or
  entity `[LOCAL RESULTS.md]`.
- **Pass primitive buffers, not objects.** The agent already uses direct `ByteBuffer`s
  (`direct_span`, `with_direct_buffer`) and `GetPrimitiveArrayCritical` (`with_critical_array`)
  `[LOCAL native.rs:76,103,123]`. Direct buffers are zero-copy; a critical array pins the heap,
  so make no JNI calls inside the critical section (JNI spec) `[INFERRED]`.
- **Return primitives.** `jni_mesh` returns `jint`, `jni_hash` returns `jlong`, the low-latency
  entries return `jint`/`jboolean` `[LOCAL native.rs:878-987]`.
- **Never unwind across JNI.** Keep `guarded`/`catch_unwind` `[LOCAL native.rs:791]`.
- **Prefer the kernel that is memory-bound in Rust only if measured.** Light lost 0.72x and
  deflate lost 0.82x; don't move them native because they "look" native.

### 5.2 SoA layout

Our `transform_points` signature is already SoA: `xs, ys, zs, ws` in, `ox, oy, oz, ow` out
`[LOCAL native.rs:199]`. Keep it that way and extend the pattern:

- AoS `struct Vertex { x, y, z, nx, ny, nz, u, v }` interleaves unrelated fields; a loop that
  only touches positions drags the rest through cache.
- SoA `struct Positions { x: Vec<f32>, y: Vec<f32>, z: Vec<f32> }` gives each pass a contiguous
  lane and makes autovectorization legal.
- 64-byte cache line: 16 `f32`s per line. A SoA pass over 4096 points touches 16 KiB per array
  and the prefetcher loves it.
- Where to apply next: mesh vertex staging in the agent (`mesh_sections` takes `ids: &[u16]` and
  `out: &[u32]` `[LOCAL native.rs:231]`), waypoint lists (`DisplayWaypoint`), and serverdata rows.
- Cost: more slices in the signature and an index invariant across arrays. Wrap it in one struct
  with `len()` so the invariant lives in one place `[INFERRED]`.

### 5.3 smallvec / arrayvec

- `smallvec 1.16.7` (MIT OR Apache-2.0, 2026-12-19) `[WEB]` stores up to N elements inline and
  spills to the heap beyond. `arrayvec 0.7.9` (MIT OR Apache-2.0, MSRV 1.51, 2026-11-28)
  `[WEB]` is fixed-capacity with no spill (`try_push` for the fallible path).
- `Cargo.lock` already has `smallvec 1.16.6` as a transitive `[LOCAL Cargo.lock:658]`; adding a
  direct dep may unify to 1.16.7 or duplicate. Check `cargo tree -i smallvec` first.
- Use for per-frame scratch with a known small bound: colour-code runs
  (`Vec<Option<Colour>>` from `colour::render` `[LOCAL colour.rs:282]`), command arguments,
  path segments, glyph runs. Not for buffers that grow with entity count.
- Keep inline capacity small (8-32 elements). A `SmallVec<[T; 256]>` moved by value copies 256
  elements each time; the spill threshold should be the common case, not the worst case
  `[INFERRED]`.

### 5.4 hashbrown

- `hashbrown 0.17.2` (MIT OR Apache-2.0, MSRV 1.85, 2026-11-22) `[WEB]`. `[WEB]` README: it is
  the Rust port of Google's SwissTable; it uses `foldhash` as the default hasher ("much faster
  than SipHash", but not collision-resistant); the `default-hasher` feature enables that; it
  supports `no_std`.
- The workspace already carries `hashbrown 0.15.5` transitively `[LOCAL Cargo.lock:173]`. Adding a
  direct 0.17 dep risks two copies in the tree (`cargo tree -i hashbrown` decides) `[INFERRED]`.
- Rules: pre-size with `with_capacity`, key by interned integer/`&'static str` rather than
  `String`, and pick the hasher deliberately (`foldhash` for speed, `ahash` or SipHash when keys
  come from untrusted input and DoS matters) `[INFERRED]`.
- Where: module registry lookups, server mappings, Apollo type dispatch, font glyph caches
  (current glyph cache is a map `[LOCAL src/font.rs]`).

### 5.5 mimalloc

- `mimalloc 0.1.52` (MIT) + `libmimalloc-sys 0.1.49` `[WEB]`; upstream is Microsoft's, with a
  documented Windows override path `[WEB]` mimalloc readme.
- Use it for host-side Rust binaries: `native-bench-run`, the HUD host process, the launcher,
  bench executables. **Not** in `ojbs-agent` (a DLL inside the JVM) `[INFERRED]`, consistent
  with `research/99` `[LOCAL]`.

```rust
#[global_allocator]
static ALLOC: mimalloc::MiMalloc = mimalloc::MiMalloc;
```

- Stats: `mi_stats_print(std::ptr::null_mut())` or the `mi_option_show_stats` option
  (`MIMALLOC_SHOW_STATS=1` at termination), plus `mi_collect(true)` to force a purge before
  reading numbers `[WEB mimalloc.h, options.c]`.
- In benchmarks, keep the allocator identical between the A and B runs, otherwise you measure
  the allocator.

### 5.6 LTO, PGO, codegen-units

Current state `[LOCAL Cargo.toml:27-31]`: `opt-level = 3`, `lto = "thin"`, `codegen-units = 1`,
`strip = true`.

- `codegen-units = 1` and thin LTO are already the "slow build, fast binary" choice. Keep them
  for release; do not lower them for convenience.
- `strip = true` is hostile to profilers. Add a profiling profile instead of touching release:

```toml
# Cargo.toml (future change, not made in this ticket)
[profile.profiling]
inherits = "release"
debug = 1          # line tables for samply/VTune/Tracy
strip = "none"
```

- **PGO** `[WEB]` rustc book, `doc.rust-lang.org/rustc/profile-guided-optimization.html`:
  1. `rustup component add llvm-tools-preview`
  2. `$env:RUSTFLAGS = "-C profile-generate=$env:TEMP\ojbs-pgo"` then build and run a
     representative workload (bench binary, JMH-style run, or a game session).
  3. `llvm-profdata merge -o $env:TEMP\ojbs-pgo\merged.profdata $env:TEMP\ojbs-pgo`
     (the binary lives under `$(rustc --print sysroot)\lib\rustlib\x86_64-pc-windows-msvc\bin\`
     `[INFERRED]`).
  4. `$env:RUSTFLAGS = "-C profile-use=$env:TEMP\ojbs-pgo\merged.profdata -C llvm-args=-pgo-warn-missing-function"`
     then rebuild.
  Every crate is rebuilt twice; do it per binary (`-p ojbs-render --bench render`), not for the
  whole workspace at once.
- `-C target-cpu=native` belongs in local bench builds only, never in a distributed DLL
  `[INFERRED]`.
- Do not add `panic = "abort"`: the agent depends on unwinding being caught at the JNI boundary
  `[LOCAL native.rs:791]`.

### 5.7 SIMD / vectorization guides

Guides, in the order to apply them:

1. **Measure before vectorizing.** Our own table says light lost and frustum tied `[LOCAL]`;
   SIMD will not save a memory-bound kernel. Get a divan baseline first.
2. **Make the loop vectorizable:** SoA inputs, no data-dependent branches, equal-length slices
   (`iter().zip()`), no per-iteration bounds checks (slice the whole range once), and
   `black_box` only in benches, never in the kernel.
3. **Look at the asm, not the source.** `cargo-show-asm 0.2.65` (2026-11-11) `[WEB]` renders the
   generated assembly for a function; `cargo-llvm-lines 0.4.48` (2026-08-19) `[WEB]` shows which
   generic instantiation costs the most IR. Compiler Explorer (`godbolt.org`) with `rustc` is the
   zero-install option.
4. **Portable first:** `wide 1.8.0` (Zlib/Apache/MIT) for stable portable SIMD,
   `pulp 0.22.3` (MIT) for runtime AVX2/NEON dispatch `[WEB research/99]`. `std::simd`
   (`portable_simd`) is still nightly-only (tracking issue rust-lang/rust#86656)
   `[WEB research/99]`, so it is not an option on our stable 1.100.1.
5. **Intrinsics when the portable form is not enough:** `std::arch` with
   `#[target_feature(enable = "avx2")]` on an `unsafe fn`, selected by
   `is_x86_feature_detected!("avx2")`, plus a scalar fallback. Document why the unsafe is sound
   (the runtime check is the only caller) `[INFERRED]`.
6. **Alignment:** `#[repr(align(64))]` on SoA buffers that will be loaded as vectors; avoid
   gathers.
7. **Verify the output, not just the speed:** keep the scalar path as the oracle in tests, compare
   bit-exact where the operation is exact, `1e-5` relative where it is float (the same rule
   native-bench uses `[LOCAL RESULTS.md:42]`).

Where to point it: `transform_points` (already SoA), `mesh_sections`, frustum, the WebP decode
inner loops (`image-webp`), atlas clear/copy (`AtlasBuilder`), and font raster (`fontdue`, which
has an unused `simd` feature `[WEB research/99]`).

### 5.8 Measuring with `--offline`

`[LOCAL]` The local registry cache holds 107 crates and none of the profiling crates; the only
vendored crates are `image-webp`, `byteorder-lite` and `quick-error`. So:

1. **Fetch once, while online:** add the dev-dependency, run `cargo fetch`, commit
   `Cargo.lock`. After that `--offline` works for every command because the sources are cached.
2. **Or vendor:** `cargo vendor` into a directory and add a `source.crates-io` replacement in
   `.cargo/config.toml`. The repo has no `.cargo/` today `[LOCAL]`; this is the fully hermetic
   option and it makes CI and the bench machine identical.
3. **Per-command offline:** `cargo bench -p ojbs-render --offline`,
   `cargo test -p ojbs-core --offline --release`, `cargo tree --offline -i hashbrown`.
   Or set `$env:CARGO_NET_OFFLINE = "true"` for the session.
4. **Compile once, run many:** `cargo bench --offline --no-run` prints the executable path; run
   it directly with the same environment for every A/B. Cargo adds no noise and no rebuild.
5. **Keep flags identical between A and B.** `RUSTFLAGS` changes the fingerprint and rebuilds
   everything; that is correct, but never compare a `target-cpu=native` run with a default run.
6. **Noise discipline** `[LOCAL RESULTS.md:18-22]`: this machine swings up to 3x run to run.
   Close the game and the JVM, plug in power, use the median of N with the range reported, and
   never trust a single run. For small deltas, use criterion's statistics or iai-callgrind's
   instruction counts on a Linux box.
7. **Profile the profile:** benches inherit release (thin LTO, cgu 1). If you need symbols for
   Tracy/samply, add `[profile.bench] debug = 1; strip = "none"` rather than switching to a dev
   profile.

---

## 6. Ranked top 10

Ranked by value to this repo now (Rust core + JNI agent + Windows + offline builds), against
cost. Versions are `[WEB]`; the ranking itself is `[INFERRED]`.

| # | Tool | Why it earns the slot | Cost | Risk |
|---:|---|---|---|---|
| 1 | **divan 0.1.21** | We have zero bench harnesses; this is the lightest real one, MSRV 1.80, dev-only | Low | None in shipped code |
| 2 | **samply 0.13.1** | Zero-code sampling profiler that states Windows support; works on the JVM process | Low | Sampling blind spots in short runs |
| 3 | **tracy-client 0.19.1** (behind a `profile` feature) | Zone timing at the JNI boundary and in render; viewer is a Windows binary | Medium | Build time; needs symbols |
| 4 | **puffin 0.20.0** | Easiest in-process frame profiler for the HUD loop; egui overlay | Low | 50-200 ns/scope limits it to frame-level |
| 5 | **Intel VTune 2026.7** | Only Windows tool here with hardware counters and memory-access analysis | Medium (install, license) | Overkill for routine work |
| 6 | **criterion 0.8.2** | Statistical A/B with saved baselines when divan's delta is inside the noise | Low (compile time) | More deps |
| 7 | **flamegraph 0.6.15 + inferno 0.12.8** | SVG flamegraphs on Windows via blondie; inferno also post-processes any capture | Low | `cargo-flamegraph` name is a trap; perf-only on Linux |
| 8 | **dhat 0.3.3** | Allocation sites in render/core without a Linux VM | Low | High overhead; Windows unverified |
| 9 | **mimalloc 0.1.52 + stats** | Faster host allocations and the only allocator counters we have | Low | Never in the agent DLL |
| 10 | **iai-callgrind 0.16.2** | Deterministic instruction counts for a Linux CI lane | Medium (Linux runner) | Valgrind-only, slow |

**Also-rans, deliberately ranked below the ten:** `superluminal-perf 0.4.0` (only with a
Superluminal license), `perf` (Linux only), `heaptrack` (Linux only), `pprof 0.15.0` (Windows
unverified), `profiling 1.0.18` (a facade, not an instrument; it is the glue for #3/#4).
**Name trap:** do not `cargo install cargo-flamegraph`; the crate under that name is a 0.0.1
placeholder `[WEB]`.

---

## 7. Negative findings and gaps

- No `[profile.bench]`, `[profile.profiling]`, `[dev-dependencies]` or `[[bench]]` exists in the
  workspace today `[LOCAL]`.
- The profiling crates are not in the local cargo cache, so nothing in §3 can be built
  `--offline` until one online fetch happens `[LOCAL]`.
- `heaptrack`'s current release version could not be read: the GitHub API returned 403 this pass
  `[LOCAL attempt]`; the README and license file were read from raw GitHub `[WEB]`.
- `pprof`'s Windows support was not verified `no-data`.
- `dhat` on Windows was inferred from it being a Rust allocator wrapper, not run `[INFERRED]`.
- Overhead numbers for Tracy, criterion, samply and VTune are not published as hard numbers in
  the pages read; they are tagged `[INFERRED]` above. Only puffin (50-200 ns / ~1 ns) and our
  JNI cost (24-32 ns) are measured figures.
- No profiler was run and no benchmark was executed for this ticket; every wiring snippet is a
  proposal, not a result.

---

## 8. Sources

All fetched or read 2026-12-19 unless noted.

Crates (version/license/MSRV via the crates.io API, `https://crates.io/api/v1/crates/<name>`):
`tracy-client`, `tracy-client-sys`, `puffin`, `puffin_egui`, `profiling`, `divan`, `criterion`,
`iai-callgrind`, `flamegraph`, `cargo-flamegraph`, `inferno`, `pprof`, `samply`, `superluminal-perf`,
`dhat`, `heaptrack` (not a crate), `mimalloc`, `libmimalloc-sys`, `smallvec`, `arrayvec`,
`hashbrown`, `cargo-show-asm`, `cargo-llvm-lines`.

Project and documentation URLs read this pass:

- Tracy: https://github.com/wolfpld/tracy
- tracy-client: https://github.com/nagisa/rust_tracy_client
- Puffin: https://github.com/EmbarkStudios/puffin
- profiling facade: https://github.com/aclysma/profiling
- divan: https://github.com/nvzqz/divan
- criterion: https://github.com/criterion-rs/criterion.rs and https://criterion-rs.github.io/book/index.html
- flamegraph: https://github.com/flamegraph-rs/flamegraph
- inferno: https://github.com/jonhoo/inferno
- pprof: https://github.com/tikv/pprof-rs
- samply: https://github.com/mstange/samply
- Superluminal markers: https://github.com/EmbarkStudios/superluminal-perf-rs and https://superluminal.eu
- heaptrack: https://github.com/KDE/heaptrack (upstream https://invent.kde.org/sdk/heaptrack)
- dhat: https://github.com/nnethercote/dhat-rs and https://valgrind.org/docs/manual/dh-manual.html
- mimalloc (Rust): https://github.com/purpleprotocol/mimalloc_rust; upstream https://github.com/microsoft/mimalloc
- smallvec: https://github.com/smallvec/smallvec
- arrayvec: https://github.com/bluss/arrayvec
- hashbrown: https://github.com/rust-lang/hashbrown
- iai-callgrind / Gungraun: https://github.com/gungraun/gungraun
- Intel VTune release notes: https://www.intel.com/content/www/us/en/developer/articles/release-notes/vtune-profiler/current.html
- perf: https://perf.wiki.kernel.org/ (Linux kernel tree `tools/perf`)
- rustc PGO: https://doc.rust-lang.org/rustc/profile-guided-optimization.html
- `std::arch`: https://doc.rust-lang.org/std/arch/
- portable SIMD tracking: https://github.com/rust-lang/rust/issues/86656
- Compiler Explorer: https://godbolt.org/
- Windows ETW tooling (the `perf` analogue): https://learn.microsoft.com/en-us/windows-hardware/test/wpt/

Local sources: `Cargo.toml`, `Cargo.lock`, `tools/native-bench/RESULTS.md`,
`tools/native-bench/src/timing.rs`, `tools/native-bench/Cargo.toml`,
`crates/ojbs-agent/src/native.rs`, `crates/ojbs-agent/Cargo.toml`, `crates/ojbs-render/src/{lib,decode,atlas,font}.rs`,
`crates/ojbs-render/Cargo.toml`, `crates/ojbs-core/src/{lib,apollo,colour,server_mappings}.rs`,
`crates/ojbs-core/Cargo.toml`, `research/99-intel-rust-ecosystem.md`.
