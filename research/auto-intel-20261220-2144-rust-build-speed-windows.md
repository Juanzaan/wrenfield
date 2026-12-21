# Auto-intel: Rust build speed on Windows (linker, codegen, PGO, caching)

Date: 2026-12-20 21:44
Scope: how to cut `cargo build` wall time for the ojbs workspace on this
machine (`x86_64-pc-windows-msvc`, C: NTFS). Bounded dossier - facts with
tags, then a ranked top-5. Nothing here is a skill edit; the next improver
pass decides what sticks.

Legend: `[LOCAL]` read from this repo/machine, `[WEB]` from the named public
source, `[INFERRED]` my reasoning over both.

## Sources

- Local: `Cargo.toml` (profiles), `rustc -vV`, `rustc --print link-args`,
  `$env:PATH`, `Get-Volume C`, `target/` size, sysroot `bin/` listing.
- Web: rust-lang/rust issue #71520 (lld default on x64 msvc),
  Rust blog "Faster linking times with 1.90.0" (2025-09-01),
  Rust blog "Enabling the parallel frontend on nightly" (2026-11-16),
  The Cargo Book "Profiles" + "Optimizing Build Performance",
  The rustc Book "Codegen Options" + "Profile-guided Optimization",
  kobzol/cargo-pgo README, Mighty's PGO page (cargo-pgo on Windows),
  corrode.dev "Tips For Faster Rust Compile Times",
  mehdi.cz "Linking the Same Rust Binary With Five Linkers" (2026-10-31),
  efraingaray.com "Wild vs mold for Rust" (2026-09-18).

## 1. What this machine actually uses

- Host is `x86_64-pc-windows-msvc`; rustc/cargo `1.100.1`, LLVM 23.1.5.
  `[LOCAL]`
- There is **no** `.cargo/config.toml` in the repo; nothing overrides the
  linker or sets `RUSTFLAGS`. `[LOCAL]`
- `rustc --print link-args` resolves the default linker to
  `...\Visual Studio\2022\BuildTools\VC\Tools\MSVC\14.44.35207\bin\HostX64\x64\link.exe`,
  even though `link.exe` is not on `PATH` - rustc finds the MSVC toolset on
  its own. The default on this target is still **link.exe**, not lld. `[LOCAL]`
- `rust-lld.exe` ships in the rustup sysroot
  (`lib\rustlib\x86_64-pc-windows-msvc\bin\rust-lld.exe`), so opting in needs
  no install. `[LOCAL]`
- `sccache` is not installed, `llvm-profdata` is not in the sysroot bin
  (the `llvm-tools-preview` component is absent). `[LOCAL]`
- `C:` is NTFS, not a ReFS Dev Drive. `target/` is 18.6 GB. `[LOCAL]`
- Workspace `[profile.release]`: `opt-level = 3`, `lto = "thin"`,
  `codegen-units = 1`, `strip = true`. No `[profile.dev]` override, so dev
  keeps the defaults (`opt-level = 0`, `debug = 2`, incremental on,
  `codegen-units = 256` for incremental builds). `[LOCAL]`

## 2. Linker: rust-lld is available, not default

- rust-lld became the default on `x86_64-unknown-linux-gnu` in Rust 1.90
  (2025-09-18); the Windows msvc target is *not* part of that change.
  The metabug for "lld by default on x64 msvc Windows" (#71520) was still
  open with activity on 2026-11-06. `[WEB]`
- One measured Windows data point in that issue (rustc 1.96.0, ripgrep
  14.1.1, i9-10900K, Dev Drive/ReFS, 10 alternating runs): switching
  `link.exe` -> `rust-lld` cut incremental builds 1,714 ms -> 1,503 ms
  (median 223 ms better, 95% CI 163-254 ms); the `run_linker` phase alone
  went 1,020 ms -> 712 ms. `/OPT:NOREF` and `/INCREMENTAL` made no
  measurable difference with link.exe; `/DEBUG:FASTLINK` is no longer
  supported (LNK4315, link.exe 14.51). For a trivial hello-world rust-lld
  was 13 ms *slower* - the win grows with project size. `[WEB]`
- There is still no production fast COFF linker: mold's Windows support is
  aspirational, wild is ELF-only. On Windows the choice is link.exe vs lld.
  `[WEB]`
- How to opt in here: `-C linker=rust-lld` (rustc injects the `lld-link`
  flavour for msvc), or `rust-lld.exe` explicitly. `-C linker-features=+lld`
  is stable only on `linux-gnu`; on msvc it needs `-Z unstable-options`.
  `[WEB]` + `[LOCAL]` (the flag error was reproduced here).
- ELF numbers for scale, not transferable: on Linux, rust-lld median link
  0.248 s vs mold 0.19 s vs wild 0.137 s for a 53 MB dev binary; for ripgrep
  release links rust-lld 42.6 ms, mold 18.3 ms, wild 16.3 ms. `[WEB]`
- `[INFERRED]` A per-shell `RUSTFLAGS="-C linker=rust-lld"` (or a
  `[target.x86_64-pc-windows-msvc] linker = "rust-lld"` block in
  `.cargo/config.toml`, which every agent would inherit) is the only win
  available without installs. Expect hundreds of ms per incremental link,
  not seconds, and verify the agent DLL still loads (`-agentpath`) before
  making it the shared default.

## 3. Codegen knobs

- `codegen-units`: default 16 non-incremental, 256 incremental. Higher =
  more parallel codegen, possibly slower code. `[WEB]`
- `lto`: `false` keeps thin-local LTO; `"thin"` is cross-crate ThinLTO;
  fat LTO costs the most. With `codegen-units = 1`, unspecified LTO is
  disabled entirely. `[WEB]`
- One measured matrix (Rust 1.55, 5k lines) shows release with
  `codegen-units = 16` + `lto = thin` ~ 0.59 s vs `codegen-units = 1` +
  `lto = thin` ~ 1.32 s, and `lto = true` worst - lower cgu buys runtime,
  not build time. Treat the ratios as directional only; the version is old.
  `[WEB]`
- `[INFERRED]` Our release profile (`lto = "thin"`, `codegen-units = 1`,
  `strip = true`) is a shipping profile: keep it. For daily iteration use
  dev or a separate `[profile.quick]` with `incremental = true` and
  `debug = 1` rather than touching release.

## 4. Caching and filesystem

- sccache cannot cache incremental Rust compilations, and it does not cache
  the final link invocation. It pays for repeated *cold* builds with shared
  dependency versions (CI), not for edit-compile loops. With low
  `codegen-units` its benefit shrinks further. `[WEB]`
- Microsoft (via corrode.dev) claims ~20-30% speedup on a Dev Drive for the
  project, `CARGO_HOME`, `RUSTUP_HOME` and `target`. This machine is plain
  NTFS - a Dev Drive would be a volume migration, not a config flag. `[WEB]`
  + `[LOCAL]`
- `CARGO_TARGET_DIR` isolation is the shared-tree rule here (`rust-workspace-craft`):
  a separate target dir is cold, so it costs a full rebuild - never a speed
  trick while `target/` is shared by agents.

## 5. Parallel frontend (2026 state)

- Rust enabled its parallel frontend by default on **nightly** since
  `nightly-2026-11-14`, with 2 threads by default; stable (1.100.1 here) is
  still sequential. `--jobs-frontend=N` is a `-Zunstable-options` rustflag.
  `[WEB]` + `[LOCAL]` (we are on stable)
- Upstream aggregated wall-time deltas for a single crate from scratch: at
  8 frontend threads, `check` -44%, `debug` -36%, `opt` -28%; incremental
  rebuilds improved only 3-5%. End-to-end on a whole crate graph the gain
  shrinks (cargo already parallelises crates and LLVM): ~15% for `cargo check`
  of cargo itself at 8 threads. `[WEB]`
- A third-party 4-CPU data point saw from-scratch builds 8-12% *slower* with
  2 threads on small workspaces, within noise on one-line rebuilds; the
  author's guess is core saturation, and it is unverified. `[WEB]`
- `[INFERRED]` Not actionable on stable; worth a one-off nightly A/B only if
  a whole-workspace cold build becomes the bottleneck.

## 6. PGO (runtime wins, not build-speed wins)

- Workflow is instrument -> run representative workload -> merge
  `.profraw` with `llvm-profdata` -> rebuild with `-Cprofile-use`. Absolute
  paths for the profile dir, and add `-Cllvm-args=-pgo-warn-missing-function`
  so missing functions are visible. `[WEB]`
- Windows has no system `llvm-profdata`; install
  `rustup component add llvm-tools-preview` and use the toolchain copy.
  `[WEB]` + `[LOCAL]` (component absent here)
- `cargo-pgo` automates it, but its Windows support is incomplete (no
  profraw collection); projects on Windows drive the build/merge/rebuild
  themselves. BOLT is Linux-only in practice (PE/COFF unsupported). `[WEB]`
- `[INFERRED]` PGO optimises the shipped binary, not the edit loop - it belongs
  to a release decision for the agent DLL/HUD, and would need a separate
  profile dir per binary to avoid mixing workloads.

## 7. Measurement discipline

- `cargo build --timings` writes an HTML report per build; `hyperfine`
  for the command-level A/B; always a warm-up and medians.
- Our own note stands: this machine swings up to 3x run to run
  (`rust-workspace-craft`). Only accept differences that repeat round by
  round, and quote the range.
- A linker A/B must include the full agent load path (`-agentpath`, a dev
  launch or `live-test.ps1 -DryRun`), not just `cargo build`, because a
  broken DLL link is a false win.

## Ranked top-5

1. **Try rust-lld for dev builds, per shell first.**
   `$env:RUSTFLAGS = "-C linker=rust-lld"` then `cargo build -p ojbs-agent --offline`.
   Compare with `cargo build --timings` and a warm rebuild of the biggest
   crate. Promote to `.cargo/config.toml` only if the win repeats and the
   agent still loads. Evidence: rust-lld is in the sysroot `[LOCAL]`; the
   only Windows measurement found is ~200 ms per incremental ripgrep link
   `[WEB]`.
2. **Do iteration in a quick profile, not in release.**
   Add `[profile.quick] inherits = "dev"` with `debug = 1` (line tables only)
   and use `cargo build -p ojbs-agent --profile quick --offline`. Debug
   levels 0/1 were similar and clearly cheaper than full debug in the
   measured matrix `[WEB]`. Keep release exactly as it is `[LOCAL]`.
3. **No sccache for the edit loop.** Its Rust cache misses on incremental
   builds and never caches the link; consider it only for CI cold builds
   with `CARGO_INCREMENTAL=0` `[WEB]`.
4. **PGO as a separate release lane.** Install `llvm-tools-preview`, run
   instrumented HUD/agent workloads, merge with the toolchain
   `llvm-profdata`, rebuild with `-Cprofile-use` - never in the normal
   `target/debug` flow `[WEB]` + `[LOCAL]`.
5. **Only chase the filesystem if large cold builds dominate.** A ReFS Dev
   Drive for the repo, `CARGO_HOME`, `RUSTUP_HOME` and `target/` is the
   documented 20-30% claim, but it moves a volume and conflicts with the
   shared `target/` under many agents `[WEB]` + `[INFERRED]`.

## Negative findings (what is NOT true here)

- rust-lld is **not** the default on `x86_64-pc-windows-msvc`; `link.exe`
  14.44 from VS 2022 BuildTools is what rustc resolves. `[LOCAL]`
- There is no `.cargo/config.toml`, no `sccache`, no `llvm-profdata` in this
  toolchain, and no Dev Drive. `[LOCAL]`
- The parallel frontend is nightly-only; stable 1.100.1 does not have it on
  by default. `[WEB]` + `[LOCAL]`
- mold/wild do not help on Windows today. `[WEB]`

## Open questions

- How much of an `ojbs-agent` incremental rebuild here is actually link time?
  Answer with `cargo build --timings` on a warm tree and a one-line edit
  before adopting rust-lld repo-wide.
- Does `strip = true` in release cost or save link time? Measure one release
  A/B rather than guessing.
