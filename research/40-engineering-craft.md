# 40 — Engineering Craft: how the best Rust and Minecraft engineers work

**Desk:** research (read-only; web access ON). **Date:** 2026-12-18. **Writes:** this file only.
**Tags:** `[WEB]` public web source fetched or consulted; `[DOC]` repo/local documentation; `[INFERRED]` our synthesis from the cited facts.
**Scope:** craft habits, not vibes. Every rule is something a person can apply to a diff today. The companion docs are `research/09-intel-sweep.md`, `research/15-web-intel-sweep.md` and `research/18-oss-harvest.md`.

---

## 1. How they think — 15 mental models

| # | Model | One-line rule | Real source |
|---|---|---|---|
| 1 | **Fail closed** | Malformed input or a failed read produces an error, never stale, guessed or partial data. | Rust API Guidelines C-VALIDATE `[WEB]`; Horizon PR rules `[WEB]` |
| 2 | **Parse, don't validate** | Untrusted bytes become a typed value once, at the boundary; inner code accepts only the type. | API Guidelines C-VALIDATE / C-NEWTYPE `[WEB]` |
| 3 | **Make illegal states unrepresentable** | Use enums and newtypes so invalid combinations cannot be constructed at all. | API Guidelines, type-safety chapter `[WEB]` |
| 4 | **Unsafe is a contract, not a mood** | Smallest possible block, wrapped in a safe API, with a `SAFETY:` comment naming the invariant it upholds. | The Rust Book, ch. 20 `[WEB]` |
| 5 | **Miri is the referee** | Run the test suite under Miri; a clean run raises confidence but never proves soundness. | Miri README `[WEB]` |
| 6 | **Semver is machine-checked** | Run `cargo semver-checks` against the last release before publishing; MSRV bumps are not major. | cargo-semver-checks README `[WEB]` |
| 7 | **Errors split by audience** | `thiserror` for libraries (typed, matchable); `anyhow` for applications (context-rich, opaque). | thiserror / anyhow docs `[WEB]` |
| 8 | **The reference implementation is the oracle** | Read vanilla before writing your version; compare outputs with a harness, not by eye. | Horizon CONTRIBUTING `[WEB]` |
| 9 | **Keep a golden corpus** | Every input that ever broke you becomes a permanent regression fixture. | cargo-fuzz corpus + `tmin` `[WEB]`; proptest failure persistence `[WEB]` |
| 10 | **Shrink before you debug** | Minimise the failing input first; the minimal case usually names the bug. | proptest shrinking `[WEB]`; `cargo fuzz tmin` `[WEB]` |
| 11 | **Small diffs win** | One logical change per PR; review quality rises and risk falls with size. | Google eng-practices `[WEB]`; Horizon size labels `[WEB]` |
| 12 | **Measure, then optimize** | Profile and benchmark before touching code; put before/after numbers in the PR. | Rust Performance Book `[WEB]`; Horizon `[WEB]` |
| 13 | **Zero-cost is a claim to verify** | Prefer the abstraction, inspect the generated code, remove it only with evidence. | Rust Performance Book `[WEB]` |
| 14 | **Dependency hygiene** | `default-features = false`, opt in to exactly what you need; features are additive and a downstream user cannot turn yours off. | Bevy plugin guide `[WEB]` |
| 15 | **Lints are a floor, not a ceiling** | `clippy::all` in CI; add `pedantic`/`restriction` lint by lint with a reason, never wholesale. | Clippy documentation `[WEB]` |

---

## 2. Rust craft checklist for `ojbs-*` crates

### Naming
- Types are `UpperCamelCase`, functions and locals `snake_case`, constants `SCREAMING_SNAKE_CASE`. `[WEB]` API Guidelines, naming chapter.
- Getters carry no `get_` prefix (`fn position(&self)`), setters are `set_<field>`. Valence enforces this too. `[WEB]`
- Quantities use a `_count` suffix, not a `num_` prefix: `block_count`, not `num_blocks`. `[WEB]` Valence.
- One concept, one word, across all crates: don't let `frame`, `tick` and `step` mean the same thing in three crates. `[INFERRED]`

### Module layout
- Top-down: the parent item appears above the children that implement it, so a file reads start to finish. `[WEB]` Valence.
- Private by default; `pub(crate)` before `pub`; a module's public surface is deliberate, not accidental. `[INFERRED]`
- One concern per file; a 500-line `main` is a smell. Keep `lib.rs` thin: re-exports plus crate docs. `[INFERRED]`
- Generated code lives in `generated/` and is never hand-edited; mappings live in `mappings/`, one module per MC version. `[DOC]` research/18.

### Error types
- One `Error` enum per library crate, `#[non_exhaustive]`, variants for real failure modes only. `[WEB]` thiserror.
- `#[from]` only when the conversion is semantically correct; otherwise map explicitly and keep the source. `[WEB]` thiserror.
- `source()` must chain to the root cause; `Display` is for humans, `Error` is for code. `[WEB]` thiserror / anyhow.
- `anyhow` only in binaries (`ojbs-launch` main, `ojbs-agent` main), never in a `pub` library API. `[WEB]` anyhow.
- No `unwrap`/`expect` in library code outside tests; `expect` in a binary must say what invariant was assumed. `[INFERRED]`

### Generics vs `dyn`
- Generics in hot inner loops (codecs, math, render batches) where monomorphization pays. `[INFERRED]`
- `dyn` at plugin/registry edges and wherever monomorphization would explode compile time. `[INFERRED]`
- Closed variant set → enum dispatch; open set → trait object. Decide once and write it down. `[INFERRED]`

### Lifetimes and ownership
- Parse borrowed bytes into owned data at the boundary; do not carry `&'a [u8]` into async tasks or threads. `[INFERRED]`
- Spawned tasks need `'static`; make that visible in the function signature instead of cloning inside. `[INFERRED]`
- Prefer message passing between tick and render; `Arc` only at the cross-thread edge, never `Arc<Mutex<WholeState>>`. `[INFERRED]`
- If a lifetime appears in a public API, ask whether it can be elided or owned instead. `[INFERRED]`

### Unsafe policy
- Pure crates carry `#![forbid(unsafe_code)]`; crates that need it keep unsafe in one `ffi`/`raw` module. `[WEB]` The Book, ch. 20.
- Every `unsafe` block has `SAFETY:` explaining the invariant; every `unsafe fn` documents `# Safety`. `[WEB]` The Book.
- `unsafe_op_in_unsafe_fn = "deny"`; Miri runs on the test suite nightly. `[WEB]` Miri README.
- Maintain an unsafe inventory (`grep -rn "unsafe" crates/`) and review it on every release. `[INFERRED]`

### Docs
- Crate-level `//!` states purpose, architecture, entry points, and what is not supported. `[INFERRED]`
- Every public item documented, complete sentences, intra-doc links. `[WEB]` Valence.
- Fallible functions document `# Errors`; panicking functions `# Panics`; unsafe functions `# Safety`. `[WEB]` API Guidelines, documentation chapter.
- Doctests are tests: keep them runnable and few, not decorative. `[INFERRED]`

### Testing
- Unit tests in `#[cfg(test)]` next to the code; integration tests in `tests/`; whole-system tests in a named place. `[WEB]` Valence.
- Codec round-trip: `decode(encode(x)) == x` with proptest over generated inputs. `[WEB]` proptest.
- Every parser has a fuzz target; every found crash is committed to the corpus. `[WEB]` cargo-fuzz.
- Protocol work gets a differential harness against the reference (Java oracle vs Rust probe). `[WEB]` Horizon.
- Golden files for wire bytes and render output; regenerate only with a reviewed diff. `[INFERRED]`

### Benches
- `benches/` with criterion or divan; one bench per hot path (frame build, packet decode, Molang eval, atlas pack). `[INFERRED]`
- Record baseline numbers in the PR; no optimisation without a before/after. `[WEB]` Rust Performance Book.
- Bench in release with the workspace profile; `lto = "thin"` changes results. `[DOC]` root `Cargo.toml`.

### CI and lints
- Jobs: `fmt --check`, `clippy -- -D warnings`, `test --workspace`, doctests, MSRV, Miri (nightly), `cargo semver-checks`, `cargo deny`.
- `[workspace.lints]` in the root manifest, not per-crate `#![deny]` drift. `[INFERRED]`
- `clippy::all` denied; `pedantic` warned; `restriction` only for lints with a written reason. `[WEB]` Clippy docs.

---

## 3. Minecraft-client craft

**Tick loop**
- Logic runs at a fixed 20 TPS tick; rendering runs as fast as it can and interpolates between the last two ticks with a partial-tick alpha. Never advance game state from the render thread. `[INFERRED]` from vanilla tick/render split; `[DOC]` research/25.
- One owner per piece of state: the tick loop owns the world, the render thread owns GL objects. Crossing is a message, not a shared mutable reference. `[INFERRED]`
- Bound every loop over outside data (entities, packets, chunks); a corrupted count is a refused frame, not a hang. `[DOC]` research/09 (frame caps), `[INFERRED]`.

**Packet handlers**
- One handler per packet id; parse into a typed struct; unknown id is an error reply or a logged drop, never a panic. `[INFERRED]`
- Length-prefix first, cap check second, allocate third. Never allocate from an untrusted length. `[DOC]` research/01, research/09.
- Keep a table of id → handler and generate HELP/summary from it so the table cannot drift. `[INFERRED]`

**State machines**
- Model the connection as an enum (`Handshake → Status/Login → Config → Play`), not a set of booleans. `[INFERRED]`
- Mirror the server's states exactly; a client that accepts a packet in the wrong state is a bug source. `[INFERRED]`
- Transitions are explicit functions with tests; no state change hidden inside a parser. `[INFERRED]`

**Interpolation**
- Store authoritative positions at tick boundaries; render interpolates. Clamp alpha to `[0,1]`; snap on teleport. `[INFERRED]`
- Interpolate what you draw (position, rotation, hitboxes), not what you simulate. `[INFERRED]`

**Render thread rules**
- No blocking I/O, no lock held across a GL call, no allocation in the per-frame hot path (pool buffers). `[INFERRED]`
- Snapshot the tick state into a render struct; render never reaches back into the world. `[INFERRED]`
- Upload on the render thread; decode on workers; hand results over by channel. `[INFERRED]`

**Caching and asset pipeline**
- Key caches by content hash, not path; a changed asset must miss. `[DOC]` research/09 (jit_index is hash+size+mtime).
- Budget every cache (bytes and entries), LRU evict, and log hit rate; an unbounded cache is a leak with good PR.
- Validate and normalise once at load; bake models/atlases once; draw only pre-baked data. `[INFERRED]`

**Obfuscation-safe code**
- Never hardcode an obfuscated class, field or method name outside a mapping table. One table module per MC version, generated from mappings (Lorenz/Enigma/solstice), reviewed like data. `[DOC]` research/18; `[WEB]` Lorenz, Enigma.
- Code refers to symbolic names (`LocalPlayer`, `view_matrix`) through the table; a version bump changes the table, not the logic. `[DOC]` research/19, research/28.
- Verify a mapping against two jars before banking it; a single-source name is `[UNVERIFIED]`. `[DOC]` research/09 evidence tags.

**GL state discipline**
- One state guard owns binds, blend, depth, cull and scissor; save/restore around third-party code. `[INFERRED]`
- Sort/batch by state; redundant binds are the classic frame-time tax. Profile first. `[INFERRED]`
- Delete textures/buffers/VAOs on teardown; an ordered teardown is part of the feature. `[INFERRED]`

**Profile before optimising**
- Split CPU vs GPU time, measure frame percentiles (p50/p95/p99), not one average. `[WEB]` Rust Performance Book.
- OptiFine-specific: Fast Render disables shaders on 1.7–1.12 and breaks HUD caching; don't benchmark with it on and generalise. `[DOC]` research/15.

---

## 4. Repo-level habits

**CHANGELOG**
- Keep a Changelog shape (`Added/Changed/Fixed/Removed`), newest first, entries written for users, not commits. `[WEB]` keepachangelog.com.
- One line per user-visible change with the PR number; internal refactors stay out. `[INFERRED]`
- Generate release notes from PR labels where possible; never hand-write what a label already says. `[WEB]` Horizon release labels.

**Issue labels**
- Three axes: `kind` (bug/parity/perf/feature/tooling/docs), `area` (launcher, render, hud, protocol…), `size` (XS…XL). Plus status (`needs-proof`, `in progress`, `blocked`). `[WEB]` Horizon.
- `good first issue` is reserved for uncontroversial, low-context work. `[WEB]` Valence.
- Claiming: `/claim` on the issue, draft PR early, release after inactivity. Agents claim the same way. `[WEB]` Horizon.

**Review**
- Review for design, functionality, complexity, tests, naming, comments, style, documentation. `[WEB]` Google eng-practices.
- Small CLs; the reviewer's job is the diff, not the author. `[WEB]` Google.
- `COMMENT` for routine suggestions, `REQUEST_CHANGES` only for hard blockers; a stale request is dismissed with the fixing SHA. `[WEB]` Horizon.
- Author rule: a correction is applied, not argued. `[INFERRED]`

**Feature gates**
- Default off for anything unstable; feature names `unstable*`, `nightly`, `bench` are excluded by semver tooling by convention. `[WEB]` cargo-semver-checks.
- Features are additive: enabling one must not break another combination; CI checks `--all-features` and `--no-default-features`. `[WEB]` Bevy plugin guide.

**MSRV**
- Declare `rust-version` in the workspace manifest and test it in CI. `[INFERRED]`
- An MSRV bump is not a major version bump; document it in the changelog. `[WEB]` cargo-semver-checks FAQ.

**Versioning and release**
- SemVer for anything published; `0.x` means minor releases may break, and the README says so explicitly. `[WEB]` SemVer / Cargo semver reference.
- Workspace version in one place; tags `vX.Y.Z`; release artifacts built from a clean checkout, not a dev tree. `[INFERRED]`
- `cargo semver-checks` runs before the release PR merges. `[WEB]`
- Release notes are the changelog section, plus the label-derived grouping. `[INFERRED]`

---

## 5. Apply this in ojbs this month

1. Pin the toolchain and add a Miri component → `rust-toolchain.toml`.
2. Add workspace lints (`unsafe_op_in_unsafe_fn`, `clippy::all` deny) → root `Cargo.toml` `[workspace.lints]`.
3. Put `#![forbid(unsafe_code)]` on pure crates → `crates/ojbs-core/src/lib.rs`, `crates/ojbs-hud/src/lib.rs`.
4. Centralise obfuscated names into per-version tables → `crates/ojbs-agent/src/mappings/`.
5. Add the Molang conformance corpus from `molangkit`/`mocha` → `crates/ojbs-render/src/molang.rs` tests.
6. Add golden wire fixtures for Apollo/protocol bytes → `crates/ojbs-core/src/protocol/tests/`.
7. Add proptest round-trip for every packet codec → same module.
8. Add a fuzz target for each asset/resource-pack parser → `fuzz/fuzz_targets/`.
9. Add the nightly Miri CI job → `.github/workflows/ci.yml`.
10. Add `cargo semver-checks` before release → `.github/workflows/ci.yml`.
11. Add `cargo-deny` for licences/advisories → `deny.toml`.
12. Replace `String` errors with per-crate enums → `crates/ojbs-*/src/error.rs`.
13. Keep `anyhow` only at binary roots → `crates/ojbs-launch/src/main.rs`, `crates/ojbs-agent/src/main.rs`.
14. Write crate-level architecture docs → every `crates/ojbs-*/src/lib.rs`.
15. Enforce top-down module order in the biggest crate → `crates/ojbs-render/src/`.
16. Add a frame-build benchmark with a baseline → `crates/ojbs-render/benches/`.
17. Add a GL state guard with save/restore → `crates/ojbs-render/src/gl/state.rs`.
18. Move render data behind a snapshot channel → `crates/ojbs-hud/src/` + `crates/ojbs-render/src/`.
19. Put a byte budget on the cosmetic cache → `crates/ojbs-cosmetics/src/cache.rs`.
20. Start the CHANGELOG and label scheme → `CHANGELOG.md`, `.github/`.

---

## 6. Sources

All URLs accessed **2026-12-18** unless noted. `[WEB]` = public web; `[DOC]` = local repo doc.

**Rust language and API craft**
- `[WEB]` The Rust Book, §20.1 Unsafe Rust, and §20 on advanced features — https://doc.rust-lang.org/book/ch20-01-unsafe-rust.html
- `[WEB]` Rust API Guidelines (index, naming, type safety, dependability C-VALIDATE) — https://rust-lang.github.io/api-guidelines/ , https://rust-lang.github.io/api-guidelines/dependability.html
- `[WEB]` Clippy documentation (lint categories and levels) — https://doc.rust-lang.org/clippy/
- `[WEB]` The Rustonomicon (unsafe, aliasing, exception safety) — https://doc.rust-lang.org/nomicon/
- `[WEB]` The Rust Performance Book (Nethercote et al.) — https://nnethercote.github.io/perf-book/
- `[WEB]` rust-lang/rust CONTRIBUTING and contributor guide pointers — https://github.com/rust-lang/rust/blob/main/CONTRIBUTING.md
- `[WEB]` Tokio tutorial and topics (async, channels, graceful shutdown, testing) — https://tokio.rs/tokio/tutorial
- `[WEB]` Bevy plugin/ecosystem guide (feature hygiene, small crates, SemVer) — https://bevy.org/learn/quick-start/plugin-development/
- `[WEB]` Serde overview and data model (zero-reflection design) — https://serde.rs/
- `[WEB]` thiserror documentation (library error derive) — https://docs.rs/thiserror
- `[WEB]` anyhow documentation (application error + context) — https://docs.rs/anyhow
- `[WEB]` cargo-semver-checks README (semver linting, MSRV policy) — https://github.com/obi1kenobi/cargo-semver-checks
- `[WEB]` Miri README (UB detection, limitations, CI snippet) — https://github.com/rust-lang/miri
- `[WEB]` proptest book (properties, shrinking, failure persistence) — https://proptest-rs.github.io/proptest/
- `[WEB]` cargo-fuzz README (libFuzzer workflow, corpus, `tmin`) — https://github.com/rust-fuzz/cargo-fuzz
- `[WEB]` The Rust Fuzz Book — https://rust-fuzz.github.io/book/cargo-fuzz.html

**Minecraft ecosystem**
- `[WEB]` Valence CONTRIBUTING (top-down modules, naming, tests, dependency versions) — https://github.com/valence-rs/valence/blob/main/CONTRIBUTING.md
- `[WEB]` Azalea (multi-crate Minecraft client; workspace, changelog, toolchain pinning) — https://github.com/azalea-rs/azalea , https://azalea.rs/
- `[WEB]` Horizon CONTRIBUTING (vanilla-as-spec, parity harnesses, PR size/labels, proof) — https://github.com/horizon-rust/horizon/blob/main/CONTRIBUTING.md
- `[WEB]` Fabric Wiki, Introduction to Mixins (injectors vs redirectors vs overwrite) — https://wiki.fabricmc.net/tutorial:mixin_introduction
- `[WEB]` Enigma (Java deobfuscation/remapping tool) — https://github.com/FabricMC/Enigma
- `[WEB]` Lorenz (mapping model and formats) — https://github.com/LunarClient/Lorenz
- `[WEB]` Mercury (remapping framework built on Lorenz) — https://github.com/LunarClient/Mercury
- `[WEB]` Paper documentation root (server performance guidance; the optimising page was not reachable this date) — https://docs.papermc.io/
- `[WEB]` OptiFine project site (behaviour lives mainly in changelogs; see research/15) — https://optifine.net/
- `[DOC]` research/09-intel-sweep.md (Lunar versions, runtime stack, evidence-tag discipline).
- `[DOC]` research/15-web-intel-sweep.md (OptiFine xdelta patches, Fast Render behaviour, Apollo module exceptions).
- `[DOC]` research/18-oss-harvest.md (Lunar OSS licences; mapping-table-per-version rule).
- `[DOC]` research/19-lunar-platform-mappings.md and research/28-lunar-class-report.md (mapping practice).

**General engineering**
- `[WEB]` Google Engineering Practices, code review overview and reviewer/author guides — https://google.github.io/eng-practices/review/
- `[WEB]` Rich Hickey, "Simple Made Easy" (InfoQ, 2011) — https://www.infoq.com/presentations/Simple-Made-Easy/
- `[WEB]` Keep a Changelog — https://keepachangelog.com/
- `[WEB]` Semantic Versioning 2.0.0 — https://semver.org/
- `[WEB]` Cargo reference, SemVer compatibility chapter — https://doc.rust-lang.org/cargo/reference/semver.html
- `[INFERRED]` Tick/render separation, cache budgets, snapshot channels: synthesis from the sources above plus `[DOC]` research/25-render-pipeline-bible.md and research/02-render-ui-architecture.md.

**Not reachable this date:** Pomme repository (`github.com/PommeProductions/pomme`) and the Paper optimising page returned fetch errors; no claims about them are banked here.
