---
name: rust-workspace-craft
description: Build and test the ojbs Rust workspace without stepping on other agents. Use for cargo builds and tests, offline dependency rules, shared target-dir and linker contention, CARGO_TARGET_DIR isolation, PowerShell exit-code traps, reading cargo test result lines, and committing only your own files.
---

# Rust workspace craft

Repo root `C:\Users\jpzan\Downloads\ojbs-lunarclient making`. One Cargo workspace:
`crates/ojbs-{core,hud,accounts,decomp,launch,agent,cosmetics,render,proto,replay,apollo-mock}`,
edition 2021, resolver 2. The experimental `native-bench` and `variant-select` crates left
the workspace in `6972e63`; they live in `%TEMP%\ojbs-experiments`. Three vendored crates under `vendor/`
(`image-webp`, `byteorder-lite`, `quick-error`) are workspace-excluded path dependencies.
`target/` at the root is shared by every agent.

## Ground truth before a build

```powershell
git status --short          # another agent may be mid-edit
cargo metadata --no-deps --offline --format-version 1 | Out-Null   # members resolve, no network
```

Read the crate's own `Cargo.toml` and a neighbouring file before adding a module or a
dependency; match the existing style.

## Commands

```powershell
cargo build -p ojbs-agent --offline
cargo test  -p ojbs-core  --offline
cargo test  -p ojbs-core  --offline serverdata::      # filter by test path
cargo test  -p ojbs-launch --offline game_ipc         # one module of a big crate
cargo test  -p ojbs-replay --offline                  # replay containers + CLI
cargo test  -p ojbs-apollo-mock --offline             # fixtures, scenarios, fuzz
cargo test  -p ojbs-agent --offline dryrun:: -- --nocapture
cargo test  --workspace  --offline                    # before a commit, if cheap
cargo build --workspace --release --offline           # what package-release.ps1 runs
```

The Java helper is not cargo:

```powershell
powershell -NoProfile -ExecutionPolicy Bypass -File java\ojbs-helper\build.ps1
# javac --release 8, then asserts every out/*.class is major 52
# 6 classes: OjbsHelper, OjbsScreen, OjbsWorld, ojbs.Hooks, ojbs.ingame.Boot, Boot$ByteLoader
```

`java/ojbs-helper/out/*.class` is tracked build output embedded by the agent. If you edit
helper sources, rebuild the classes in the same change or src/out drift silently
(`research/45` M7).

## Offline dependency rules

- `--offline` is the house default: the registry cache is warm, and the vendored crates are
  path deps.
- A crate that is not already cached cannot be resolved offline. Adding a dependency is a
  network ticket and it edits the shared `Cargo.lock` - coordinate it, don't slip it into an
  unrelated commit.
- `Cargo.lock` is tracked. Never hand-edit it. If another agent's uncommitted change appears
  there (`git diff Cargo.lock`), leave it alone.

## Shared target dir, linker contention

- Cargo file-locks `target/`. `Blocking waiting for file lock on build directory` is normal
  under concurrency: wait. Never kill the other cargo process, never delete `target/`.
- A different error means a different problem: `LNK1104: cannot open file
  '...\target\debug\ojbs_agent.dll'` (or a `.pdb`) means a live process or another link holds
  the output. Close the game / wait for the other build, then rerun. Deleting the target dir
  destroys every agent's cache and is not a fix.
- A running Minecraft instance locks `ojbs_agent.dll` and the natives directory; stop it
  before a rebuild or a live test.
- `CARGO_TARGET_DIR` is for a deliberately isolated build only:
  `$env:CARGO_TARGET_DIR = "$env:TEMP\ojbs-target-<tag>"` - correct but cold (full rebuild).
  Never set it globally for the shared tree.
- Tests that bind fixed ports collide across agents. Use port 0 (the mock servers support
  `--port 0`) or a unique port.

## PowerShell traps

- PowerShell 5.1 turns native stderr into `NativeCommandError` when
  `$ErrorActionPreference = 'Stop'`, even when cargo exits 0. Judge success by
  `$LASTEXITCODE`, not by the presence of a red line.
- Keep the summary: `cargo test ... 2>&1 | Select-String 'test result:'`.
- Quote paths with spaces; prefer `& cargo @args` over string concatenation.

## Reading test output

- The unit is the test binary, and a crate has several (unit tests in `src/`, integration
  tests in `tests/`, doc tests). Sum them; do not quote the first line as the crate total.
- `running N tests` is not a result. `test result: ok. N passed; 0 failed; M ignored` is.
- A failure prints a `failures:` block naming the tests, then `test result: FAILED. ...`.
- `#[ignore]` tests are neither passed nor failed - name them if the ticket cares.
- Known pre-existing breakage is recorded in `ARCHITECT-CHECK.md` §11.6 (`ojbs-decomp` test
  build E0599 in `graph_cli.rs`; two `ojbs-cosmetics` spray tests). Re-check current state
  before blaming your diff, and never report a green workspace when it did not run green.
- Never claim "tests pass" from an exit code alone when output was truncated; quote the
  `test result:` lines.

## File ownership while building

- One owner per file. Stage only your paths:
  `git add crates/ojbs-core/src/serverdata/mod.rs`, never `git add -A`.
- Never `git checkout -- .`, `git reset --hard`, `git stash` or `git clean -fd`: each erases
  another agent's uncommitted work.
- Commit green work immediately; small commits reduce the merge surface.
- Re-read a shared file right before editing - line numbers drift while another worker edits
  (`research/115` notes exactly this about `OjbsHelper.java`).

## Build speed on Windows (`research/auto-intel-20261220-2144-rust-build-speed-windows.md`)

- Host `x86_64-pc-windows-msvc`, rustc 1.100.1. The default linker is **link.exe** (VS 2022
  BuildTools 14.44), not lld; there is no `.cargo/config.toml`, no `sccache`, no
  `llvm-tools-preview`, and `C:` is NTFS (no Dev Drive).
- `rust-lld.exe` ships in the sysroot, so the one no-install win is per shell:
  `$env:RUSTFLAGS = "-C linker=rust-lld"; cargo build -p ojbs-agent --offline`. Promote to
  `.cargo/config.toml` (`[target.x86_64-pc-windows-msvc] linker = "rust-lld"`) only if the win
  repeats in `cargo build --timings` **and** the agent still loads (`-agentpath`, a dev launch
  or `live-test.ps1 -DryRun`) - a broken DLL link is a false win. The only Windows measurement
  is ~200 ms per incremental ripgrep link; the win grows with project size, and hello-world
  was slower. mold/wild do not help on Windows (wild is ELF-only).
- Iterate in dev or a `[profile.quick] inherits = "dev"` with `debug = 1` - never touch
  release (`lto = "thin"`, `codegen-units = 1`, `strip = true` is the shipping profile).
- `sccache` cannot cache incremental builds or the final link; it pays only for cold CI builds
  with `CARGO_INCREMENTAL=0`. The Dev Drive 20-30% claim is a volume migration, not a flag.
- The parallel frontend is nightly-only (stable here is sequential); PGO is a release lane
  (needs `llvm-tools-preview`, `llvm-profdata` merge, `-Cprofile-use`), not an edit-loop trick.
  `cargo-pgo`'s Windows support is incomplete; BOLT is Linux-only.
- A/B discipline: `cargo build --timings`, `hyperfine`, a warm-up and medians. This machine
  swings up to 3x run to run - quote the range, accept only differences that repeat.

## Profiling and benchmarking (`research/intel-future-rust-profiling.md`)

- `samply` is the zero-code Windows sampler: `samply record <cmd>` (1 kHz default,
  on/off-CPU, opens in the Firefox Profiler UI). `perf` and `heaptrack` are Linux-only.
- `divan` is the lightest bench harness: `[dev-dependencies] divan = "0.1"`,
  `[[bench]] name = "..." harness = false`, `fn main() { divan::main(); }`. Use `criterion`
  when a delta needs statistics.
- Tracy for named zones behind a feature (`profiling::scope!` via the `profiling` facade);
  puffin for frame-level HUD scopes (50-200 ns enabled, ~1 ns disabled).
- Release is `strip = true`; profilers need symbols. Add a separate
  `[profile.profiling] inherits = "release", debug = 1, strip = "none"` - do not change release.
- `cargo install flamegraph`, not `cargo-flamegraph`: the latter name is a 0.0.1 placeholder.
- Offline: profiling crates are not in the local cache. Add the dev-dependency, run one online
  `cargo fetch`, commit `Cargo.lock`, then `--offline` works.
- Measure with medians and ranges - this machine swings up to 3x run to run.
  `native-bench` (now `%TEMP%\ojbs-experiments\native-bench`, outside the workspace) already
  does warmups plus a median of 9.
- JNI crossing is 24-32 ns per empty native call. Batch per section/frame, pass direct
  `ByteBuffer`s or critical arrays, return primitives, and never unwind across JNI. Measured
  native wins: transform 3.70x, mesh 1.25x, hash 1.20x; light (0.72x) and deflate (0.82x) lose -
  keep those in Java.
- Keep hot data SoA, and keep the scalar path as the test oracle before vectorizing.
- Never set `panic = "abort"` for the agent: its JNI boundary relies on `catch_unwind`, and
  abort turns a caught panic into a process kill.

## Port architecture and dependency decisions

`docs/plan/PORT-STRATEGY.md` is the authority: Track A (1:1 on 1.8.9 through the JVM/agent
boundary) is the product path; Track B (native Rust game client) is R&D only, because a wgpu
renderer cannot reproduce Lunar's Java/OpenGL 2.1 + OptiFine pixels and loses the Java mod
ecosystem. `research/122-rust-port-architecture.md` has the crate ownership table.

Decided in the 2026-12-19 intel pass (`research/intel-future-rust-game-client.md`):

- Adopt `tracing` + `tracing-subscriber` for diagnostics now (MIT, MSRV 1.71).
- For OGG Vorbis playback use `cpal` + `lewton` (or `kira` if a mixer is needed). `rodio 0.23`
  is mid-rewrite and pulls Symphonia (MPL-2.0) by default.
- Do not adopt `bevy_asset`; the asset pipeline is `ojbs-render`'s.
- Netcode crates (`laminar`, `naia`, `renet`, `bevy_replicon`) do not speak protocol 47;
  `ojbs-proto` owns the TCP framing/compression/crypto. `laminar` is abandoned since 2021.
- `wgpu 31 + winit 0.30 + glam + bytemuck + hecs 0.11` is a Track B prototype stack only.
- Protocol crates (`azalea-protocol`, `valence_protocol`, `craftflow-protocol`,
  `pumpkin-protocol`) are reference only - none ships 1.8.9.

## Launcher JVM flags (`research/auto-intel-20261220-2013-189-runtime-jvm-native.md`)

- Lunar's own 1.8.9 flag block is 10 flags at `crates/ojbs-launch/src/genesis.rs:85-94`:
  G1, `MaxGCPauseMillis=50`, `G1NewSizePercent=20`, `G1ReservePercent=20`,
  `G1HeapRegionSize=32M`, `+ParallelRefProcEnabled`, `+DisableExplicitGC`,
  `+UseStringDeduplication`, `+OptimizeStringConcat`.
- Ours: caps `launch.rs:440-444`, defaults `:468-481`, GC constants `:604-613`, assembly
  `:518-561`. Pause target 20 (clamp 5-200, A/B 20/37/50), `ParallelGCThreads`
  `clamp(cores,1,4)` - the 4-thread clamp is a deliberate divergence, document it as ours.
- Five Lunar knobs are not in our defaults: `G1HeapRegionSize=32M`,
  `+ParallelRefProcEnabled`, `+DisableExplicitGC`, `+UseStringDeduplication`,
  `+OptimizeStringConcat`.
- Oracle 8 G1 defaults for comparison: pause 200 ms, young floor 5%, reserve 10%,
  IHOP 45, region goal ~2048. The substrate rule makes Lunar the reference.

## Done

The touched crate builds and its tests pass with the repo's own command; changed files are
listed one line each; anything unverified is named, not implied.
