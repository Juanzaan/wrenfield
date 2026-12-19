---
name: rust-workspace-craft
description: Build and test the ojbs Rust workspace without stepping on other agents. Use for cargo builds and tests, offline dependency rules, shared target-dir and linker contention, CARGO_TARGET_DIR isolation, PowerShell exit-code traps, reading cargo test result lines, and committing only your own files.
---

# Rust workspace craft

Repo root `C:\Users\jpzan\Downloads\ojbs-lunarclient making`. One Cargo workspace:
`crates/ojbs-{core,hud,accounts,decomp,launch,agent,cosmetics,render,proto,replay,apollo-mock}`
plus `tools/native-bench`, edition 2021, resolver 2. Three vendored crates under `vendor/`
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

## Done

The touched crate builds and its tests pass with the repo's own command; changed files are
listed one line each; anything unverified is named, not implied.
