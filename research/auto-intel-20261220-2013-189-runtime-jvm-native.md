# auto-intel 20261220-2013 - 1.8.9 performance: runtime/JVM flags and native-kernel absorption

Date: 2026-12-20. One focused intel/steal/RE pass in `ojbs-lunarclient making`, Windows.
One new file, this one. Nothing under `crates/`, `java/`, `assets/` or existing `research/*.md`
was modified. No downloaded binary was executed. Scratch directory `%TEMP%\swarm\auto` was not
needed: API JSON and pages were parsed in memory.

**Stop check:** `docs/SWARM-STOP` does not exist `[LOCAL]` (checked 2026-12-20 20:1x).

**Rotation choice.** `research/*.md` was listed first (160 files). Eight topic buckets each
already have an `auto-intel-*` pass; the three newest passes cover 1.8.9 renderer hot paths
(`auto-intel-20261220-1934`), launcher/network internals (`auto-intel-20261220-0020`) and OSS
1.8.9 client architecture (`auto-intel-20261219-2313`). After skipping those, the thinnest
bucket is **1.8.9 performance mods / native techniques**: 9 research filenames match the
performance keywords (vs Apollo 11, cosmetics 17, HUD/menu 37, mappings 81). The previous
performance pass (`auto-intel-20261219-2018`) covered Modrinth ecosystem state, the Ornithe
renderer stack, PolyPatcher's technique list, OptiFine, LWJGL3/raw input/reflex/upscaling,
and today's renderer pass covered GL state, per-frame allocation and the culling stack.
This pass deliberately takes a different slice: **JVM/runtime flag economics, what Lunar
itself passes to the JVM, and native-kernel absorption**.

**Tags:** **[WEB]** read from the live URL/API this pass; **[LOCAL]** read in this checkout or
on this machine; **[INFERRED]** reasoned from the sources, not measured at runtime.

---

## 0. Verdict

- A full 1.8.9 optimization catalogue is **397 Modrinth projects** in the `optimization`
  category with a 1.8.9 version `[WEB]` - the scene is not thin, our parity work is.
- The shipped 1.8.9 performance stack (PolyPatcher) is **36 performance toggles, 12 on by
  default**, and its two font toggles (`Optimized Font Renderer`, `Cache Font Data`) are
  default-on - independent confirmation of `84:46`/`84:178`, where our HUD lacks the font
  display-list and measure caches `[WEB]` + `[LOCAL]`.
- **Lunar's own 1.8.9 JVM flag block is 10 flags** (`genesis.rs:85-94`), including
  `G1HeapRegionSize=32M`, `+ParallelRefProcEnabled`, `+DisableExplicitGC`,
  `+UseStringDeduplication` and `+OptimizeStringConcat` - five knobs our low-latency preset
  does not emit by default `[LOCAL]`.
- Oracle's G1 defaults show what those flags actually change: pause target **200 ms** (ours
  20, Lunar 50), young floor **5%** (both set 20), reserve **10%** (both set 20), region goal
  **~2048 regions** (Lunar pins 32 MB) `[WEB]`.
- **Matrix 84:70 is stale.** It says the eight low-latency properties have "no game-side
  consumer ... unshipped"; `OjbsHelper.java:12614-13348` now implements and frame-hooks all
  of them `[LOCAL]`.
- **Matrix 84:59 is right about the state, stale about the path.** The native kernels are
  still inert, but `tools/native-bench/` no longer exists in this checkout while 84:59,
  `docs/NATIVE-ACCEL.md` and `research/136` still cite its `RESULTS.md` `[LOCAL]`.

---

## 1. Live 1.8.9 optimization ecosystem

Source: `https://api.modrinth.com/v2/search` with facets
`[["versions:1.8.9"],["categories:optimization"]]`, sort `downloads`, limit 20, fetched
2026-12-20 `[WEB]`.

- **397 total hits** (`total_hits: 397`).
- Download counts below are **project-total across all game versions**, not 1.8.9-only
  `[INFERRED]`; every project listed declares a 1.8.9 version in its `versions` array `[WEB]`.

| project | downloads | last modified | 1.8.9 role |
|---|---:|---|---|
| Entity Culling (tr7zw) | 201,330,258 | 2026-12-08 | async occlusion, client |
| Crash Assistant | 23,219,546 | 2026-12-10 | crash GUI + log analysis |
| AI Improvements | 15,146,803 | 2026-10-03 | server-side AI |
| Alternate Current | 12,853,052 | 2026-12-19 | redstone algorithm, server |
| Ksyxis | 9,769,517 | 2026-10-08 | world-load chunk removal |
| FPS Reducer | 8,294,889 | 2026-12-18 | idle throttling |
| Async Logger | 3,306,317 | 2026-10-14 | async log4j appender |
| CrashPatch (Polyfrost) | 2,136,311 | 2026-12-15 | crash guard |
| FoamFix | 1,419,728 | 2023-11-10 | memory dedup |
| PolyHitbox | 1,180,219 | 2026-12-20 | hitbox render |
| Polydium (VulkanMod+) | 1,135,736 | 2026-12-20 | Vulkan backend |
| QuickQuit | 854,068 | 2024-03-04 | 1.8.9-only, resource-load exit |
| Reflex AntiLag | 755,753 | 2026-12-20 | Reflex / Anti-Lag 2 / pacing |
| Velox Caelo | 615,282 | 2024-07-01 | 1.8.9-only OptiFine CIT optimizer |
| Windows Priority Boost | 396,649 | 2026-08-04 | game registration / priority |

What is new versus the 2026-12-19 pass: PolyHitbox and Reflex AntiLag were touched today,
Alternate Current yesterday, and Polydium now lists the whole modern version range with
1.8.9 in the same project `[WEB]`. The 1.8.9-only niche tools (QuickQuit, Velox Caelo) are
still maintained by nobody and downloaded by hundreds of thousands - demand outlives supply.

---

## 2. PolyPatcher technique inventory

Source: `https://raw.githubusercontent.com/Sk1erLLC/Patcher/master/README.md` (master,
fetched 2026-12-20) `[WEB]`.

Performance section: **36 toggles**, **12 marked `*default`**: Entity Culling, Smart Entity
Culling, Don't Cull Player Nametags, Don't Cull Entity Nametags, Don't Cull Armorstand
Nametags, Static Particle Color, Downscale Pack Images, Optimized Font Renderer, Cache Font
Data, Optimized World Swapping, Low Animation Tick, Batch Model Rendering. `HUD Caching` is
listed as **Experimental** (it reuses HUD frames; choppy animations are the stated cost).
Counts are `[INFERRED]` from the fetched README list.

Other non-obvious items on that list:

- **Limit Chunk Updates** + **Chunk Update Limit** - a per-second cap on chunk rebuilds.
- **Optimized World Swapping** - removes GC and screen churn when switching worlds.
- **Unstacked Items** - draws a ground stack once instead of up to 5 copies.
- **Downscale Pack Images** - pack icons to 64x64 to cut memory.
- **Max Particle Limit** and **Static Particle Color** - skip per-frame particle lighting.
- **Batch Model Rendering** - one draw call for models.
- The Replacement Mods list names **MemoryFix**, **MouseDelayFix**, **HUDCaching** and
  **NoScroll** as absorbed - evidence that 1.8.9's memory/latency wins were small,
  independent patches before they were consolidated.

Mapping to the gap register (`research/46:231-241`): HUD caching (231, we have the FBO),
entity distance culling (232), lazy chunk budget (236), chunk update merge (238), particle
optimisations (239) and dynamic FPS (240) are all still open rows that Patcher covers.

---

## 3. JVM flag economics: Oracle 8 defaults vs Lunar vs us

Oracle defaults: `https://docs.oracle.com/javase/8/docs/technotes/guides/vm/gctuning/g1_gc_tuning.html`
(Table 10-1, fetched 2026-12-20) `[WEB]`. Lunar's set: `crates/ojbs-launch/src/genesis.rs:85-94`
`[LOCAL]`. Ours: `crates/ojbs-launch/src/launch.rs:440-444, 604-613, 468-481` `[LOCAL]`.

| knob | Oracle 8 G1 default | Lunar 1.8.9 launch | ojbs low-latency preset |
|---|---|---|---|
| collector | G1 not default on 8 | `+UseG1GC` | `+UseG1GC` |
| `MaxGCPauseMillis` | **200** | **50** | **20** (clamp 5-200, A/B 20/37/50) |
| `G1NewSizePercent` | **5** (experimental) | **20** | **20** |
| `G1ReservePercent` | **10** | **20** | **20** |
| `G1HeapRegionSize` | 1-32 M, goal ~**2048 regions** | **32 M** | not set |
| `ParallelGCThreads` | up to 8 cores = n, else ~5/8 n | not set | `clamp(cores,1,4)` |
| `ConcGCThreads` | ~1/4 of parallel | not set | max 2 (opt-in) |
| `InitiatingHeapOccupancyPercent` | **45** | not set | not set |
| `DisableExplicitGC` | off | **on** | opt-in (default off) |
| `ParallelRefProcEnabled` | off | **on** | opt-in (default off) |
| `UseStringDeduplication` | off (needs the flag) | **on** | not emitted |
| `OptimizeStringConcat` | off | **on** | not emitted |
| `AlwaysPreTouch` | off | not set | opt-in with `-Xms` = `-Xmx` |
| `G1MixedGCLiveThresholdPercent` | 85 | not set | not set |
| `G1HeapWastePercent` | 5 | not set | not set |

Analysis `[INFERRED]` unless tagged:

- **Region arithmetic.** At the ~2048-region goal a 4 GB heap gets 2 MB regions; Lunar's
  32 MB pin gives 128 regions at 4 GB (64 at 2 GB). Oracle defines a humongous object as
  anything larger than half a region, so Lunar's setting moves that threshold from ~1 MB
  to **16 MB** `[WEB]`(definition) + `[INFERRED]`(arithmetic). Fewer regions means less
  parallel collection granularity and more internal waste; Lunar ships it anyway, so it is
  a measurable choice, not an obvious win.
- **Young floor vs pause target.** 20% of 4 GB is 819 MB of young minimum. With a 20 ms
  target G1 is asked for short pauses while holding a large eden; Lunar pairs the same 20%
  with a 50 ms target. Our A/B spine (20/37/50) already exists - this is the argument for
  running it rather than assuming 20 wins.
- **Thread caps.** Lunar leaves `ParallelGCThreads` at the formula value (10 threads on a
  16-logical-CPU machine); we clamp to 4 on purpose (`launch.rs:443-444`: 1.8.9 world
  threads stay starved). That is a deliberate divergence from Lunar and should be recorded
  as ours, not as parity.
- **String dedup.** It is a G1-only feature that costs CPU in remark to save heap on
  duplicate strings. Lunar pays it; our preset does not emit it.
- **IHOP.** Neither side sets it; the 45% default means marking starts late for a client
  that fills the heap in bursts during world load. 40 is the usual first experiment.

---

## 4. Native kernels: measured multiples and integration state

- Measured through JNI on this machine `[LOCAL]` (`docs/NATIVE-ACCEL.md` section 6,
  `research/136-intel-rust-jvm-interop.md` sections 7-8): transform **3.70x**, mesh
  **1.25x**, hash **1.20x**, collision **1.05x**, frustum **1.00x**, light **0.72x**,
  deflate **0.82x**.
- An empty native call costs **24-32 ns** (median of four harness runs) `[LOCAL]`
  (`research/136` L8). That fixed cost is why only batch-sized work wins.
- `docs/NATIVE-ACCEL.md` states the three winning kernels are registered but inert:
  `ENABLED` is false and nothing calls `register_natives` yet `[LOCAL]`. `crates/ojbs-agent/src/native.rs`
  carries the JNI table and the FNV-1a chunk-payload hash `[LOCAL]`.
- The bench crate that produced the numbers is **absent from this checkout**: `tools/`
  contains 8 PowerShell scripts plus a README, and no `native-bench` workspace member
  `[LOCAL]`. The numbers survive in docs and research; the measurement harness does not.

---

## 5. Matrix comparison

| matrix row | says | tree says | verdict |
|---|---|---|---|
| `84:46`, `84:178` | HUD inner caches missing (font display-list, measure cache) | Patcher ships both as default-on `[WEB]` | **confirmed, externally corroborated** |
| `84:59` | native kernels measured but not integrated | `docs/NATIVE-ACCEL.md`: inert; bench crate gone | **state confirmed, source path stale** |
| `84:70` | low-latency properties have no game-side consumer; unshipped | `OjbsHelper.java:12614-13348` consumes all 8, hooks frames at 13276/13335 | **stale - shipped since** |
| `85:130` | low-latency JVM preset: better than Lunar's launcher | unchanged, and Lunar's flags now known exactly | **holds** |
| `85:174` | G1 concurrent `System.gc()` (rank #10) | `DisableExplicitGC` is available opt-in but off by default | **partial** |
| `46:231-241` | performance transformers open | Patcher covers HUD caching, chunk limit, particles, dynamic FPS | **open rows still real** |

Exact helper evidence `[LOCAL]`: property names at `OjbsHelper.java:12627-12644`, defaults
at 12780-12786 (`lowLatency` off, `fpsCap` 0, `vsync` off, `prerenderedFrames` 1 (range 1-8),
`exclusiveFullscreen` off, `timerResolution` on, `rawInput` on), constants at 12646-12660
(`LL_FPS_CAP_MAX` 1000, 1 ms timer, 1 ms spin budget, 1-8 ms fence bounds), shutdown hook at
13150, frame begin/end at 13117/13137. Win32 calls go through the agent bridge
(`Boot.java:3547-3561`: `timeBeginPeriod`/`timeEndPeriod`/`registerRawInput`).

---

## 6. What to steal or implement next - ranked top 5

1. **HUD font display-list + measure cache.** [LOCAL+WEB] The register's own P0
   (`84:321`), and PolyPatcher ships both toggles default-on. Our HUD draws per-character
   substrings and does 12 `glGet*` per frame (`84:46`). Effort M. Files: the HUD text path in
   `java/ojbs-helper` and `crates/ojbs-hud`.
2. **Mirror Lunar's five missing G1 flags into the low-latency preset.** [LOCAL] Add
   `G1HeapRegionSize=32M`, `+ParallelRefProcEnabled`, `+DisableExplicitGC`,
   `+UseStringDeduplication`, `+OptimizeStringConcat` as defaults when low-latency is on,
   then A/B 20/37/50. Effort S. File: `crates/ojbs-launch/src/launch.rs`. The substrate rule
   says Lunar is the reference; divergence (our 4-thread clamp) gets documented as ours.
3. **Wire the transform kernel end-to-end.** [LOCAL] 3.70x is the only large stable multiple;
   wire it, measure on `jre-legacy` 8u51 (not only JDK 21), leave light (0.72x) and deflate
   (0.82x) unwired. Effort M. Files: `crates/ojbs-agent/src/native.rs`,
   `docs/NATIVE-ACCEL.md`, matrix `84:59`.
4. **Chunk-update budget / dedupe transformer.** [LOCAL+WEB] Patcher exposes Limit Chunk
   Updates + Chunk Update Limit; `46:236` (lazy chunk budget) and `46:238` (dedupe set) are
   open. Effort L. File: `crates/ojbs-agent/src/transformer.rs`.
5. **Windows process priority and power throttling.** [LOCAL+WEB] No `SetPriorityClass`
   anywhere in `crates/` `[LOCAL]`, while the 396k-download Windows Priority Boost mod proves
   the demand `[WEB]`. Set `HIGH_PRIORITY_CLASS` (or above-normal) and opt out of EcoQoS at
   launch. Effort S. File: `crates/ojbs-launch` (worker spawn).

Also on the shelf, not ranked: async logger in the agent (Async Logger, 3.3M `[WEB]`), and
re-checking `IHOP` at 40 once the pause A/B exists.

---

## 7. Sources

Web `[WEB]`:
- https://api.modrinth.com/v2/search (facets 1.8.9 + optimization, 2026-12-20)
- https://raw.githubusercontent.com/Sk1erLLC/Patcher/master/README.md
- https://docs.oracle.com/javase/8/docs/technotes/guides/vm/gctuning/g1_gc_tuning.html

Local `[LOCAL]`:
- `crates/ojbs-launch/src/genesis.rs:85-94` (Lunar's 10 JVM flags), `:60-107` (JRE order 17/21/25)
- `crates/ojbs-launch/src/launch.rs:440-444` (caps), `:468-481` (defaults), `:604-613` (GC constants), `:518-561` (flag assembly)
- `java/ojbs-helper/src/OjbsHelper.java:12614-13348` (low-latency implementation), `java/ojbs-helper/src/ojbs/ingame/Boot.java:3547-3561` (Win32 bridge)
- `docs/NATIVE-ACCEL.md` sections 1, 6-7
- `research/46-lunar-gap-register.md:231-241`, `research/84-superiority-register.md:46,59,70,178,182,321`, `research/85-launcher-parity-matrix.md:130,174`, `research/100-intel-jvm-tuning.md`, `research/136-intel-rust-jvm-interop.md`

---

## 8. Summary (10 lines)

1. 1.8.9 performance is a 397-project Modrinth category; our coverage, not the scene, is thin.
2. PolyPatcher ships 36 performance toggles, 12 default-on, including font renderer + font cache.
3. Our HUD lacking those caches (84:46) is externally corroborated, not just an internal note.
4. Lunar's 1.8.9 JVM block is exactly 10 flags, read locally from genesis.rs.
5. Five of them are absent from our preset defaults: 32 M regions, ref-proc, explicit-GC off, dedup, string concat.
6. Oracle 8 G1 defaults: 200 ms pause, 5% young, 10% reserve, ~2048 regions.
7. We run 20 ms / 20% / 20%; Lunar runs 50 ms / 20% / 20% - the A/B spine already exists.
8. Matrix 84:70 is stale: the helper now consumes all eight low-latency properties.
9. Native kernels remain inert; transform at 3.70x is the one to wire, and the bench crate is gone.
10. Top next moves: HUD font cache, Lunar G1 parity, transform kernel, chunk-update budget, Windows priority.
