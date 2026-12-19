# 100 - JVM tuning intel for Minecraft 1.8.9 clients (Java 8 - Java 25)

**Date:** 2026-12-18. **Scope:** web + GitHub + local repo reads only. **Writes:** this file only.
**Scratch:** `%TEMP%\swarm\intel2\`. Nothing downloaded was executed; no jars/installers/binaries run.
**Delta vs `research/91-intel-performance.md` §1.4 / §2.12:** 91 already holds Aikar's flag set, the
Java 8 vs Java 25 runtime lane, the Silence Hub GC table and Lunar's `memorySavings` MXBean ratios.
This dossier does **not** repeat those tables as new; it cites them and adds what 91 lacked:
Lunar's own Java 17 migration and launcher-side GC-flag mechanism, the exact per-JDK flag matrix
(which flags exist / are experimental / were removed), Java 8 update-level concerns (`jre-legacy`
ships 8u51, not 8u5xx-current), GC-logging syntax per JDK, HotSpot thread-priority mapping on
Windows, Windows timer-resolution semantics, and the measured benchmark corpus with its caveats.

**Tags.** `[WEB]` = verified this pass against the cited URL/API/source; `[DOC xx]` = already
established in research file xx (not re-verified here); `[LOCAL]` = read from this repo's source;
`[INFERRED]` = deduction, not directly observed; `no-data` = searched, nothing found.

---

## 0. Headline

- **Our launcher already ships a tuned G1 preset** `[LOCAL]` (`-XX:+UseG1GC`,
  `-XX:MaxGCPauseMillis=20`, `-XX:G1NewSizePercent=20`, `-XX:G1ReservePercent=20`,
  `-XX:ParallelGCThreads=<cores clamped 1..4>`, `-XX:+PerfDisableSharedMem`) when low-latency mode
  is enabled (`enabled` defaults to **false**). Missing versus the corpus: no `-Xms`/`AlwaysPreTouch`,
  no `DisableExplicitGC`, no `ParallelRefProcEnabled`, no `-XX:ConcGCThreads`, no GC log flags, no
  `-XX:+DisableAttachMechanism`, no `G1HeapRegionSize`, no `InitiatingHeapOccupancyPercent`.
- **Lunar Client runs 1.8.9 on Java 17, not Java 8** — official patch notes (#21, 2023-05-08)
  upgraded legacy versions (1.7 / 1.8 / 1.12) to Java 17; the launcher pulls
  `zulu17.70.201-ca-jre17.0.21.1-win_x64` `[WEB][DOC 43]`. Our launcher pins 1.8.9 to Java 8
  (`jre-legacy`) `[LOCAL]`. That divergence decides which flag sets are legal for each side.
- **Lunar's GC selector does nothing on 1.8.9**: support page says the GC choice (Automatic / ZGC /
  G1) only exists on Minecraft 26.1+; "Older Minecraft versions always use G1" `[WEB]`. The JVM
  flag set still comes from the launch API's `extraArguments` → `metadataArguments`, filtered per
  running Java by the launcher `[DOC 43]`.
- **Flag matrix matters on Java 8**: `-XX:+UseG1GC` is not the default (Parallel GC is), G1 flags
  such as `G1NewSizePercent` are `EXPERIMENTAL` on 8u through 25u and need
  `-XX:+UnlockExperimentalVMOptions` `[WEB]`; `AggressiveOpts` and `UseFastAccessorMethods` vanish
  from 17u onward `[WEB]`; generational ZGC (`ZGenerational`) exists in 21u and is gone by 25u
  (JEP 474 made generational the default in JDK 23) `[WEB]`; compact headers are a product flag
  only in JDK 25 (`UseCompactObjectHeaders`, JEP 519) `[WEB]`.
- **Measured caveat stays**: JVM tuning mostly moves pauses and 1%/0.1% lows; average FPS barely
  moves, and ZGC can cost FPS on client hardware `[WEB]`. Benchmark on the same machine, multiple
  runs; run-to-run spread up to ~25% in the Lazarus numbers `[WEB]`.

---

## 1. Sources

| # | Source | URL | Verified |
|---|---|---|---|
| S1 | Aikar — G1GC flags for Minecraft | https://aikar.co/2018/07/02/tuning-the-jvm-g1gc-garbage-collector-flags-for-minecraft/ | Full server flag set, rationale, GC logging for Java 8–10 and 11+ `[WEB]` |
| S2 | brucethemoose — Minecraft-Performance-Flags-Benchmarks README | https://github.com/brucethemoose/Minecraft-Performance-Flags-Benchmarks | Client G1 set, Java 8 set, code-cache/JIT flags, caveats (StringDedup slower, ZGC client FPS hit, ThreadPriorityPolicy needs sudo on Linux, JVM tweaks barely move avg FPS) `[WEB]` |
| S3 | trq-lol/lol.trq.lazarus `docs/benchmarks.md` + `docs/compatibility.md` | https://github.com/trq-lol/lol.trq.lazarus | GC benchmark table on Java 25 / RTX 4070 and macOS M2; compatibility of Forge 1.8.9 on Temurin 17.0.19 / Corretto 21.0.9 / 25.0.4 `[WEB]` |
| S4 | OpenJDK jdk8u HotSpot sources | https://raw.githubusercontent.com/openjdk/jdk8u/master/hotspot/src/share/vm/runtime/globals.hpp , `.../gc_implementation/g1/g1_globals.hpp`, `.../runtime/os_windows.cpp` | Flag existence/defaults/experimental tags; Windows thread-priority tables `[WEB]` |
| S5 | OpenJDK jdk17u / jdk21u / jdk25u HotSpot sources | https://raw.githubusercontent.com/openjdk/jdk17u/master/src/hotspot/share/runtime/globals.hpp , `.../gc/g1/g1_globals.hpp`, `.../gc/shared/gc_globals.hpp`, `.../gc/z/z_globals.hpp` (same layout for 21u/25u) | Flag presence/removal/experimental status across 17, 21, 25 `[WEB]` |
| S6 | Lunar support — Changing the Garbage Collector | https://support.lunarclient.com/solutions/changing-the-garbage-collector | GC selector only 26.1+; older versions always G1; custom `-XX:+UseZGC`/`-XX:+UseG1GC` via JVM Arguments `[WEB]` |
| S7 | Lunar support — How to fix FPS issues | https://support.lunarclient.com/solutions/how-to-fix-fps-issues-in-lunar-client | RAM guidance 3/8, 4/16, 6/32+ GB; rarely >6 GB; never >half RAM; Memory Savings `[WEB]` |
| S8 | Lunar blog — How to boost FPS | https://lunarclient.com/news/how-to-boost-fps-on-minecraft-with-lunar-client | Older page: memory limit caps at 4 GB `[WEB]` (2021-era guidance) |
| S9 | Lunar Client patch notes #21 (2023-05-08) | lunarclient.com news | "Upgraded to Java 17 on legacy versions (1.7, 1.8, 1.12)" `[WEB]` |
| S10 | Mojang runtime index `all.json` (via version_manifest_v2.json) | https://launchermeta.mojang.com/mc/game/version_manifest_v2.json → java-runtime index | `jre-legacy = 8u51-cacert462b08` (2025-10-06); `java-runtime-beta/gamma = 17.0.21.1-1`; `java-runtime-delta = 21.0.13.1-1`; `java-runtime-epsilon = 25.0.5.1-1` (2026-11-30) `[WEB]` |
| S11 | Adoptium API release list (JDK 8, Windows x64 JRE) | https://api.adoptium.net/v3/info/release_names?...version=%5B8%2C9%29 | Latest listed: `jdk8u514-b01`, then 8u512-b09, 8u504-b01, 8u502-b07, … `[WEB]` |
| S12 | Microsoft Learn — `timeBeginPeriod` | https://learn.microsoft.com/en-us/windows/win32/api/timeapi/nf-timeapi-timebeginperiod | Per-process since Win10 2004; Win11 occlusion/minimize rule; default tick and power notes `[WEB]` |
| S13 | Bruce Dawson — Windows timer resolution: the great rule change | https://randomascii.wordpress.com/2020/10/04/windows-timer-resolution-the-great-rule-change/ | Default 15.625 ms tick context; per-process resolution change `[WEB]` |
| S14 | lwjgl3ify-1.8.9 README | https://github.com/Nume704/lwjgl3ify-1.8.9 | Java 17+ launch needs: `--add-opens` list (33), `-Djava.system.class.loader`, `-Djava.security.manager=allow` `[WEB]` |
| S15 | LWJGL 2.9.3 `Sync.java` (master / `lwjgl2.9.3` tag) | https://raw.githubusercontent.com/LWJGL/lwjgl/lwjgl2.9.3/src/java/org/lwjgl/opengl/Sync.java | `Thread.sleep(1)` + `Thread.yield`, `"LWJGL Timer"` daemon thread `[WEB]` |
| S16 | GLFW `win32_init.c` | https://raw.githubusercontent.com/glfw/glfw/master/src/win32_init.c | No `timeBeginPeriod` call `[WEB]` |
| S17 | OpenJDK JEP 519 (Compact Object Headers) / JEP 450 / JEP 474 | https://openjdk.org/jeps/519 , /jeps/450 , /jeps/474 | JEP 519 product in 25; 450 experimental in 24; 474 generational ZGC default in 23 `[WEB]` |
| S18 | Local repo + prior dossiers | `research/91`, `research/43`, `research/70`, `research/80`, `research/85`, `crates/ojbs-launch`, `java/ojbs-helper` | Current launcher flags, arg order, merge, helper half, Lunar launch-data mechanism `[LOCAL][DOC]` |

---

## 2. What our launcher currently sets

### 2.1 Exact launch plan and argument order

From `crates/ojbs-launch/src/launch.rs::build_plan` (lines 481–798) `[LOCAL]`:

1. Java selection is **pinned to Java 8** (`jre::LEGACY_COMPONENT = "jre-legacy"`,
   `crates/ojbs-launch/src/jre.rs:48`). Order: explicit `--java` (warns if not Java 8) → bundled
   Java 8 under `<mc_root>/runtime/jre-legacy` → system Java 8 → otherwise install Mojang
   `jre-legacy` if downloads allowed, else fail. A modern JDK never silently launches 1.8.9
   (`launch.rs:632–680`).
2. Lunar menu jars under `.lunarclient/offline/multiver` are only appended to the classpath when
   the chosen runtime reports ≥ Java 17 (`lunar_menu_runtime_ok`, `launch.rs:682–720`) — so on
   pinned Java 8 the Lunar menu jars are skipped and the ojbs menu is used.
3. JVM args built in order:
   - `-Xmx<req.xmx>` (first flag; `launch.rs:581`)
   - optional log4j client argument (`-Dlog4j.configurationFile=…`-style, from the version JSON logging block; guard `launch.rs:582–594`)
   - `-Djava.library.path=<natives_dir>` (`launch.rs:723`)
   - `-Dminecraft.launcher.brand=ojbs-launch` (`launch.rs:724`)
   - `-Dminecraft.launcher.version=<CARGO_PKG_VERSION>` (`launch.rs:725–728`)
   - `-agentpath:<agent dll>[=<options>]` when an agent path is set (`launch.rs:729–744`)
   - `req.extra_jvm_args` — the CLI/user list **already containing user args**, then merged
     low-latency args appended (`launch.rs:745`, `main.rs:736–740`)
   - `-cp <classpath>` (`launch.rs:779–781`)
   - main class (`launch.rs:782`)
   - game args + display args (`launch.rs:769–783`)
4. `spawn` runs the planned command with inherited stdio and `cwd = game_dir` (`launch.rs:802–811`).

### 2.2 Low-latency JVM flag preset (source of truth)

`crates/ojbs-launch/src/launch.rs:240–370`, constants at `240–264`, `LowLatencySettings::jvm_args`
at `323–370` `[LOCAL]`. Emitted **only when `settings.enabled == true` and `gc_preset == true`**:

```text
-XX:+UnlockExperimentalVMOptions
-XX:+UseG1GC
-XX:MaxGCPauseMillis=20
-XX:G1NewSizePercent=20
-XX:G1ReservePercent=20
-XX:ParallelGCThreads=<cores>
-XX:+PerfDisableSharedMem
```

- `ParallelGCThreads` = `cores.clamp(1, GC_THREADS_MAX)` where `GC_THREADS_MAX = 4`
  (`launch.rs:264`, `316–318`) — hard-capped at 4 so GC threads do not fight a 1.8.9 render thread.
- Then, independent of `gc_preset`, 8 properties are appended as `-Dojbs.*=…`:
  `ojbs.lowLatency=on`, `ojbs.fpsCap=<resolved>`, `ojbs.vsync=on|off`,
  `ojbs.prerenderedFrames=<n≥1>`, `ojbs.exclusiveFullscreen=on|off`,
  `ojbs.timerResolution=on|off`, `ojbs.rawInput=on|off`, `ojbs.gcPreset=on|off`
  (`launch.rs:241–255`, `347–368`).
- Resolved FPS cap: explicit `fps_cap` clamped to min(`FPS_CAP_MAX = 1000`, refresh); `0` auto =
  `refresh - FPS_CAP_HEADROOM(3)` with floor 1; refresh fallback `60` when
  `EnumDisplaySettingsW` fails or returns 0/1 (`launch.rs:257–262`, `306–312`, `400–427`).

**What the preset does NOT set today** `[LOCAL]`: no `-Xms`, no `-XX:+AlwaysPreTouch`, no
`-XX:+DisableExplicitGC`, no `-XX:+ParallelRefProcEnabled`, no `-XX:ConcGCThreads`, no
`-XX:G1HeapRegionSize`, no `-XX:InitiatingHeapOccupancyPercent`, no `-XX:G1HeapWastePercent`, no
`-XX:G1MixedGCCountTarget`, no `-XX:+UseStringDeduplication`, no `-Xloggc`/`-Xlog:gc*`, no
`-XX:+DisableAttachMechanism`, no `-XX:ThreadPriorityPolicy`, no `-XX:ReservedCodeCacheSize`.

### 2.3 Merge / dedupe semantics (why user flags win)

`launch.rs:435–477` `[LOCAL]`:

- `jvm_flag_key("-Dname=value")` → `-Dname`; `-XX:+Flag`, `-XX:-Flag`,
  `-XX:Name=value` → `-XX:Name`; option names are compared **after** stripping `+`/`-` and
  `=value`. Anything else (`-Xmx…`, `-cp`, `-agentpath…`) returns `None` and dedupes only on exact
  string equality.
- `merge_jvm_args(existing, additions)` appends an addition only if its key is not already present;
  the existing argument always wins. `main.rs:736–740` calls it with the user's
  `cli.extra_jvm_args` first, so a user `-XX:MaxGCPauseMillis=50` or `-XX:+UseZGC` suppresses the
  preset twin.
- CLI switches (`main.rs:185–206, 309–388`): `--low-latency` / `--latency`, `--no-low-latency`,
  `--gc-preset` / `--no-gc-preset`, `--print-latency-plan`; persisted values come from our own
  `launcher.json` GUI config. `LowLatencyConfig` (`crates/ojbs-launch/src/gui/config.rs:116–180`)
  mirrors defaults: `enabled=false`, `fpsCap=0`, `vsync=false`, `preRenderedFrames=1`,
  `exclusiveFullscreen=false`, `timerResolution=true`, `gcPreset=true`, `rawInput=true`;
  `sanitize()` clamps cap to 1000 and pre-rendered frames to 1..8.

### 2.4 Default `-Xmx` chain

`main.rs:716–720` `[LOCAL]`: `--xmx` → Lunar `launcher.json` `settings.allocatedMemory` converted
to `"<n>M"` (`crates/ojbs-launch/src/profile.rs:22–27`, `xmx()`) → hard fallback `"2G"`.
So a machine with the official Lunar launcher configured for 3 GB gets `-Xmx3072M` (3072 MB →
`"3072M"`); with no Lunar settings the launcher uses 2 GB. No `-Xms` is ever synthesized.

### 2.5 Game-side helper half (what the properties drive)

`java/ojbs-helper/src/OjbsHelper.java` `[LOCAL]`:

- Property constants at `7938–7951`, `LL_FPS_CAP_MAX = 1000` (`7954`),
  `LL_TIMER_MILLIS = 1` (`7956`), `LL_SPIN_NANOS = 1_000_000L` (`7958`), fence timeout bounds
  1–8 ms (`7960–7961`), native classes `ojbs.ingame.Boot` then `ojbs.Hooks` (`7965`).
- Feature state is independent and fail-safe: 6 features (`timer`, `vsync`, `fullscreen`,
  `raw-input`, `fence`, `limiter`), each counted off after repeated errors
  (`7977–7991`); disabled feature bytes never throw into the game.
- **Timer** (`llApplyTimer`, `8127–8148`): reflectively looks up `timerResolution(boolean)` on the
  bridge; if absent, falls back to `timeBeginPeriod(int)`/`timeEndPeriod(int)`; calls
  `timeBeginPeriod(1)` via the JNI bridge, releases on shutdown (`llReleaseTimer`, `8150–8160`).
  The JNI natives are declared in `java/ojbs-helper/src/ojbs/ingame/Boot.java:945–952` and
  implemented in Rust in `crates/ojbs-agent/src/native.rs:705–760` (`begin_timer_period` /
  `end_timer_period` / `timer_resolution` calling winmm through `win32` bindings; not GLFW).
- **Limiter** (`llLimitFrame`, ~`8366`): deadline computed from `System.nanoTime()`, sleeps until
  the deadline (or near), then spins/yields with a ≤1 ms busy budget (`LL_SPIN_NANOS`) so a frame
  is not late by a whole 15.6 ms tick; Lua/LWJGL's own `Sync.sync` does `Thread.sleep(1)` +
  `Thread.yield` with a 1 ms running average (`S15`).
- Vsync via LWJGL2 `Display.setVSyncEnabled` → `wglSwapIntervalEXT` (`8162–8173`); exclusive
  fullscreen via `Display.setFullscreen(true)` restored on shutdown (`8176–8189`); raw input via
  `RegisterRawInputDevices` through the bridge; pre-rendered frames ≤1 arms a one-frame-in-flight
  `ARB_sync` fence; the HUD FBO cache keeps its own 20 Hz redraw floor (`7920–7936`).

---

## 3. Lunar Client observations (official, public)

| Item | Finding | Source / tag |
|---|---|---|
| Runtime on 1.8.9 | Java 17: "Upgraded to Java 17 on legacy versions (1.7, 1.8, 1.12)" (2023-05-08) | S9 `[WEB]` |
| Exact JRE shipped | `zulu17.70.201-ca-jre17.0.21.1-win_x64\bin\javaw.exe (17.0.21.1)`; download URL `https://cdn.azul.com/zulu/bin/zulu17.70.201-ca-jre17.0.21.1-win_x64.zip`, fallback `jre-cache.lunarclientprod.com` | `[LOCAL] main.log` via research/43 lines 77–82 `[DOC 43]` |
| GC selector in UI | "Changing the Garbage Collector" setting (Automatic / ZGC / G1) exists only on Minecraft 26.1+; **"Older Minecraft versions always use G1, so this setting has no effect on them"**; custom `-XX:+UseZGC` or `-XX:+UseG1GC` can be typed in JVM Arguments | S6 `[WEB]` |
| How GC flags actually arrive | Launch response `jre.extraArguments` becomes `metadataArguments`; launcher `Hnn` patches them per running Java (GC flag set `Dnn`, removed `-XX` option map `Mnn`, `Unn` drops options the current Java no longer supports), placed first in the JVM argument vector | research/43 §2 lines 84–88 `[DOC 43]` |
| Arg order in Lunar | metadata/JVM flags → `-Xmx<allocatedMemory>m`, optional `-Xms<min(minimumMemory, allocatedMemory)>m` → `-Dlunar.dataDir` … `-Djava.library.path` → `-XX:+DisableAttachMechanism` (unless `enable-attach` setting on; also exported through `_JAVA_OPTIONS`/`JAVA_TOOL_OPTIONS`/`JDK_JAVA_OPTIONS`) → core/minidump flags → profile/user JVM args (variable substitution) → `-cp` → main class → program args | research/43 §2 lines 86–110 `[DOC 43]` |
| Attach mechanism | `-XX:+DisableAttachMechanism` by default in Lunar 1.8.9 launches; user reports show `-Xms3G -Xmx3G -XX:+DisableAttachMechanism` as default args | `[DOC 43]`; Hypixel forum report (2021) `[WEB]` |
| Heap / RAM guidance | 3 GB for 8 GB RAM, 4 GB for 16 GB, 6 GB for 32 GB+, **rarely more than 6 GB**, never more than half of system RAM; "Memory Savings" toggle exists | S7 `[WEB]` |
| Older RAM guidance | Cap at 4 GB on older page | S8 `[WEB]` |
| Memory Savings in-client | `PerformanceSettings` calls `HotSpotDiagnosticMXBean.setVMOption("MinHeapFreeRatio","30")` / `("MaxHeapFreeRatio","40")` when `memorySavings` on (off: 40/70) | research/70 M7 `[DOC 70]` |

**Reading** `[INFERRED]`: Lunar's own 1.8.9 stack is a Java 17 JVM with G1, launched with
`-XX:+DisableAttachMechanism`; its GC-specific flags are delivered by the launch API and filtered
by Java version, which explains why the public GC picker is documented as 26.1+ only. Our pinned
Java 8 path cannot use Lunar's Java 17 flags verbatim (`ZGenerational`, compact headers, `-Xlog:`
syntax all differ).

---

## 4. Runtime landscape and per-JDK flag availability

### 4.1 Runtimes in the field (`[WEB]` S10, S11)

| Runtime | Version | Notes |
|---|---|---|
| Mojang `jre-legacy` (what our launcher installs) | `8u51-cacert462b08` (listed 2025-10-06) | An 8u51-based Java 8 with refreshed CA certs; 8u51 line is from 2015. This is *not* a current 8u build. |
| Adoptium Temurin 8 (for reference) | latest `jdk8u514-b01` (API list, 2026-12-18) | 8u514 vs 8u51 is over 460 update releases of security/cert/backport changes. |
| Mojang `java-runtime-beta` / `gamma` | `17.0.21.1-1` (2026-11-30) | Zulu 17.0.21.1 is what Lunar ships for 1.8.9. |
| Mojang `java-runtime-delta` | `21.0.13.1-1` (2026-11-30) | Java 21 LTS lane. |
| Mojang `java-runtime-epsilon` | `25.0.5.1-1` (2026-11-30) | Java 25 lane: compact headers product, generational ZGC default. |
| Forge 1.8.9 on modern JDK | Temurin 17.0.19, Corretto 21.0.9, Corretto 25.0.4 all boot with Mixin 0.7.11 + OptiFine HD U M5 on Windows 10, world loads | Lazarus `docs/compatibility.md` `[WEB]` S3. Stock 1.8.9 needs compatibility patches (Lazarus, or `lwjgl3ify-1.8.9` with 33 `--add-opens`, `-Djava.system.class.loader`, `-Djava.security.manager=allow`) `[WEB]` S14. |

### 4.2 Flag availability matrix (verified against OpenJDK sources, `[WEB]` S4/S5)

Confirmed by searching `runtime/globals.hpp`, `gc/shared/gc_globals.hpp`,
`gc/g1/g1_globals.hpp`, `gc/z/z_globals.hpp`, and (for 8) `gc_implementation/g1/g1_globals.hpp`:

| Flag | 8u | 17u | 21u | 25u | Notes |
|---|---|---|---|---|---|
| `UseG1GC` | yes | yes | yes | yes | Java 8 default collector is Parallel; G1 must be selected. |
| `UseZGC` | no | yes | yes | yes | Java 11+ only. |
| `ZGenerational` | — | no | yes (product, default false in 21u) | no | Removed after JDK 23 made generational ZGC default (JEP 474) `[WEB]` S17. |
| `UseCompactObjectHeaders` | — | no | no | yes (product; default false) | JEP 450 experimental in 24, JEP 519 product in 25 `[WEB]` S17. |
| `G1NewSizePercent` | yes, `EXPERIMENTAL` | yes, `EXPERIMENTAL` | yes, `EXPERIMENTAL` | yes, `EXPERIMENTAL` | Needs `-XX:+UnlockExperimentalVMOptions` on every one of 8/17/21/25. Default 5. |
| `G1MaxNewSizePercent` | yes, `EXPERIMENTAL` | present | present | present | Default 60 in 8u. |
| `AlwaysPreTouch` | yes | yes | yes | yes | Product bool, default false. |
| `DisableExplicitGC` | yes | yes | yes | yes | Product bool, default false. |
| `ParallelRefProcEnabled` | yes | yes | yes | yes | Product bool, default false. |
| `ExplicitGCInvokesConcurrent` | yes | yes | yes | yes | Product bool, default false. |
| `PerfDisableSharedMem` | yes | yes | yes | yes | Product bool, default false. Note: default is false → perf data goes to shared memory file unless set true. |
| `ThreadPriorityPolicy` | yes (product int, default 0) | yes (default 0) | yes (default 0) | yes (default 0) | Product int. |
| `UseStringDeduplication` | yes | yes | yes | yes | Product bool, default false; see caveat in §12. |
| `UseDynamicNumberOfGCThreads` | yes (product, default true in 17–25 sources) | yes (default true) | yes (default true) | yes (default true) | |
| `G1SATBBufferEnqueueingThresholdPercent` | yes | yes | yes | yes | Present in G1 globals. |
| `AggressiveOpts` | yes | **absent** | **absent** | **absent** | Removed after Java 8 line. |
| `UseFastAccessorMethods` | yes | **absent** | **absent** | **absent** | Removed after Java 8 line. |
| `ReservedCodeCacheSize` | yes | yes | yes | yes | Present in runtime globals across all four. |

Also captured in jdk8u `g1_globals.hpp` defaults `[WEB]` S4: `G1NewSizePercent=5`,
`G1MaxNewSizePercent=60`, `G1ReservePercent=10`, `G1HeapWastePercent=5`,
`G1MixedGCCountTarget=8`, `G1MixedGCLiveThresholdPercent=85`, `MaxTenuringThreshold=15` is not
in that file; `G1HeapRegionSize=0` (ergonomic) in `globals.hpp`. `G1NewSizePercent` being
experimental is why our preset carries `-XX:+UnlockExperimentalVMOptions`.

---

## 5. Per-runtime recommended flag matrices

These are candidate flag sets assembled from the verified sources; **none were benchmarked for
this dossier**. Only flags legal for the row's runtime are included.

### 5.1 Java 8 lane — Mojang `jre-legacy` (8u51): what our launcher can use today

Base Aikar G1 set (server-tuned; exact list verified on S1 `[WEB]`):

```text
-Xms<heap> -Xmx<heap>
-XX:+UseG1GC -XX:+ParallelRefProcEnabled -XX:MaxGCPauseMillis=200
-XX:+UnlockExperimentalVMOptions -XX:+DisableExplicitGC -XX:+AlwaysPreTouch
-XX:G1NewSizePercent=30 -XX:G1MaxNewSizePercent=40 -XX:G1HeapRegionSize=8M
-XX:G1ReservePercent=20 -XX:G1HeapWastePercent=5 -XX:G1MixedGCCountTarget=4
-XX:InitiatingHeapOccupancyPercent=15 -XX:G1MixedGCLiveThresholdPercent=90
-XX:G1RSetUpdatingPauseTimePercent=5 -XX:SurvivorRatio=32
-XX:+PerfDisableSharedMem -XX:MaxTenuringThreshold=1
-Dusing.aikars.flags=https://mcflags.emc.gs -Daikars.new.flags=true
```

brucethemoose's **client** G1 set (headline flags from S2 `[WEB]`):

```text
-XX:+UseG1GC -XX:MaxGCPauseMillis=37 -XX:+PerfDisableSharedMem
-XX:G1HeapRegionSize=16M -XX:G1NewSizePercent=23 -XX:G1ReservePercent=20
-XX:SurvivorRatio=32 -XX:G1MixedGCCountTarget=3 -XX:G1HeapWastePercent=20
-XX:InitiatingHeapOccupancyPercent=10 -XX:G1RSetUpdatingPauseTimePercent=0
-XX:MaxTenuringThreshold=1 -XX:G1SATBBufferEnqueueingThresholdPercent=30
-XX:G1ConcMarkStepDurationMillis=5.0 -XX:G1ConcRSHotCardLimit=16
-XX:G1ConcRefinementServiceIntervalMillis=150 -XX:GCTimeRatio=99
```

caution from the same README: Aikar's high `G1NewSizePercent` clamps `MaxGCPauseMillis` and leads
to long stutters; the client-tuned numbers above exist because of that `[WEB]`.
`G1SATBBufferEnqueueingThresholdPercent`, `G1ConcMarkStepDurationMillis`,
`G1ConcRSHotCardLimit`, `G1ConcRefinementServiceIntervalMillis` are not in the jdk8u G1 globals
list I searched in §4.2 (only `G1SATBBufferEnqueueingThresholdPercent` came back true); on 8u51
those three JFR-era flags may be absent → `[INFERRED]` verify with `-XX:+PrintFlagsFinal` on the
exact runtime before shipping them.

brucethemoose's Java 8 "performance" set (S2 `[WEB]`):

```text
-XX:+UnlockExperimentalVMOptions -XX:+UnlockDiagnosticVMOptions
-XX:+AlwaysActAsServerClassMachine -XX:+ParallelRefProcEnabled
-XX:+DisableExplicitGC -XX:+AlwaysPreTouch -XX:+PerfDisableSharedMem
-XX:+AggressiveOpts -XX:+UseFastAccessorMethods -XX:MaxInlineLevel=15
-XX:MaxVectorSize=32 -XX:+UseCompressedOops -XX:ThreadPriorityPolicy=1
-XX:+UseNUMA -XX:+UseDynamicNumberOfGCThreads -XX:NmethodSweepActivity=1
-XX:ReservedCodeCacheSize=350M -XX:-DontCompileHugeMethods
-XX:MaxNodeLimit=240000 -XX:NodeLimitFudgeFactor=8000 -XX:+UseFPUForSpilling
-XX:+UseXMMForArrayCopy
```

Caveats: `-XX:+UseNUMA` is a no-op on single-node Windows; `AggressiveOpts` and
`UseFastAccessorMethods` exist only on 8 (gone 17+, §4.2); `ThreadPriorityPolicy=1` requires
elevation on Linux per S2 `[WEB]`, on Windows it changes mapping per §9. `UseStringDeduplication`
is **not** in this list — see §12 (benched slower on S2).

### 5.2 Java 17 lane — matching Lunar's runtime (Zulu 17.0.21.1)

Legal now: G1 flags from §5.1 minus the Java-8-only flags (`AggressiveOpts`,
`UseFastAccessorMethods` are absent per §4.2 `[WEB]`). ZGC not generational (`ZGenerational`
absent in 17u source). GC logging uses `-Xlog:gc*` syntax (§8). `-XX:+UseG1GC`,
`-XX:MaxGCPauseMillis`, `G1NewSizePercent` (still EXPERIMENTAL → needs unlock flag),
`-XX:+PerfDisableSharedMem`, `-XX:+DisableExplicitGC`, `AlwaysPreTouch`, `ParallelRefProcEnabled`
all verified present in 17u sources.

### 5.3 Java 21 lane (Mojang `java-runtime-delta` 21.0.13.1)

Add `-XX:+ZGenerational` if using ZGC; `UseZGC` + `ZGenerational` both product flags, default
`ZGenerational=false` in 21u source `[WEB]` S5. JEP 474 made generational the default later
(JDK 23) `[WEB]` S17. `-Xlog:gc*` logging. Compact headers not present (`UseCompactObjectHeaders`
absent in 21u sources).

### 5.4 Java 25 lane (Mojang `java-runtime-epsilon` 25.0.5.1)

- `UseCompactObjectHeaders` is a product flag in 25u (default false) `[WEB]` S5/S17.
- `ZGenerational` absent (removed); `UseZGC` present; generational mode is the only/default ZGC.
- `G1NewSizePercent` still `EXPERIMENTAL` in 25u → still needs `-XX:+UnlockExperimentalVMOptions`.
- Stock 1.8.9 will not launch without translating module access (`lwjgl3ify-1.8.9` / Lazarus style
  patches) `[WEB]` S14; our launcher's `--java` path only logs a warning, it does not add
  `--add-opens`.

---

## 6. Java 8 update-level concerns

- Mojang's `jre-legacy` is **8u51** with a 2025-10-06 CA cert refresh (`8u51-cacert462b08`) `[WEB]`
  S10. Adoptium's current 8u line is `jdk8u514-b01` `[WEB]` S11.
- Consequences `[INFERRED]`:
  - Security/certificate/backport fixes from 8u51 through 8u514 are absent from `jre-legacy`
    except the cert bundle. TLS/cert issues in old Mojang Java and Java 8 desktop apps are the
    usual symptom; Minecraft 1.8.9 itself is offline after auth, so gameplay impact is small.
  - `-XX:+UseStringDeduplication` (G1-only), G1 refinements, `-XX:+AlwaysActAsServerClassMachine`
    and later ergonomics fixes may behave differently on 8u51 than on 8u514. The §4.2 presence
    check was on **jdk8u master**, not 8u51 specifically — flag existence on 8u51 for newer
    backports is `[INFERRED]`, verify with `java -XX:+PrintFlagsFinal -version` against the exact
    installed `jre-legacy\bin\javaw.exe` before relying on a flag.
  - `jre-legacy` is x64 Windows-only as installed by Mojang's runtime component; it is not a
    general JDK, so `jcmd`/`jfr` tooling may be limited.
- Options: (a) keep `jre-legacy` pin for compatibility and validate every flag with
  `-XX:+PrintFlagsFinal`; (b) allow an explicit `--java <Temurin 8u5xx>` (already supported and
  warns only if not Java 8) — no launcher change needed to use a current 8u JRE; (c) consider
  making the Java 17 Lunar lane (or a 17+ runtime detection with module opens) a first-class
  profile later (`research/91` §2.12 runtime split).
- No-data: no published benchmark comparing Mojang 8u51 vs Temurin 8u5xx on Minecraft 1.8.9 FPS
  was found this pass.

---

## 7. JIT / code-cache flags

All from brucethemoose README (S2 `[WEB]`) unless noted:

| Flag | Purpose | Availability |
|---|---|---|
| `-XX:ReservedCodeCacheSize=350M` (S2 uses 350M; some guides 240M–400M) | Sized JIT code cache to avoid full-cache flush / interpreter fallback on long sessions | `ReservedCodeCacheSize` present in 8/17/21/25 sources `[WEB]` S4/S5 |
| `-XX:MaxInlineLevel=15` | Inline depth ceiling for hot 1.8.9 call chains | Java 8 diagnostic/experimental; verify with `PrintFlagsFinal` on 8u51 |
| `-XX:MaxNodeLimit=240000`, `-XX:NodeLimitFudgeFactor=8000` | C2 compile budget for large render/world methods | Not verified in §4.2 search; `[WEB]` S2 only — check `.java` flags on the target JVM |
| `-XX:-DontCompileHugeMethods` | Lets C2 compile very large methods (Minecraft chunk/render methods are large) | `[WEB]` S2 only |
| `-XX:NmethodSweepActivity=1` | Reduces code-cache sweeper work | `[WEB]` S2 only |
| `-XX:+UseFPUForSpilling`, `-XX:+UseXMMForArrayCopy` | x86 C2 codegen tweaks | `[WEB]` S2 only |
| `-XX:+UseCompressedOops` | 32-bit oop compression on heaps < 32 GB (default on Windows x64 for <32 GB heaps) | Explicit toggle is unnecessary at our 2–6 GB heaps |
| `-XX:+AlwaysActAsServerClassMachine` | Server-class ergonomics on low-core machines (including tiered compile thresholds) | Java 8-only style; not in `§4.2` search |

No measured 1.8.9 FPS table for these JIT flags was found (`no-data`); treat as stutter/smoothness
experiments and A/B on one rig.

---

## 8. GC logging strings per JDK (from Aikar S1 `[WEB]`)

Java 8–10 (unified logging does not exist yet):

```text
-Xloggc:gc.log -verbose:gc -XX:+PrintGCDetails -XX:+PrintGCDateStamps
-XX:+PrintGCTimeStamps -XX:+UseGCLogFileRotation -XX:NumberOfGCLogFiles=5
-XX:GCLogFileSize=1M
```

Java 11+ (unified logging, including 17/21/25):

```text
-Xlog:gc*:logs/gc.log:time,uptime:filecount=5,filesize=1M
```

Our launcher currently emits none `[LOCAL]`. Note: with `-XX:+UseGCLogFileRotation`, files rotate
inside the game directory; add a path next to `game_dir` if enabled from the launcher.

---

## 9. HotSpot thread priorities on Windows

Verified in OpenJDK 8u `hotspot/src/share/vm/runtime/os_windows.cpp` (`set_native_priority`
mapping) and `runtime/globals.hpp` `[WEB]` S4, plus jdk21u `ThreadPriorityPolicy` doc text S5:

- `ThreadPriorityPolicy=0` (default, "Normal"): VM avoids the highest native priority
  (`THREAD_PRIORITY_TIME_CRITICAL`) so it does not interfere with system threads. In the 8u
  `os_windows.cpp` table, Java priorities 9/10/11 map to `THREAD_PRIORITY_HIGHEST` under policy 0.
- `ThreadPriorityPolicy=1` ("Aggressive"): maps the whole Java range:
  priority 6 → `ABOVE_NORMAL`, 8/9 → `HIGHEST`, 10/11 → `TIME_CRITICAL`.
- Windows honors Java thread priorities (unlike Linux, where non-root threads in `SCHED_OTHER`
  ignore them — doc text in jdk8u/jdk21u `globals.hpp` `[WEB]`). S2 notes `ThreadPriorityPolicy=1`
  needs `sudo` on Linux for the same reason.
- `UseCriticalJavaThreadPriority` (experimental in 8u, default false): maps Java priority 10 to
  critical scheduling priority; `UseCriticalCompilerThreadPriority` optionally does the same for
  compiler threads. Under policy 1 priority 10/11 already reach `TIME_CRITICAL`.
- Our launcher does not set `ThreadPriorityPolicy` or `UseCriticalJavaThreadPriority`, and the
  Java helper does not call `Thread.setPriority` on the render thread `[LOCAL]` grep. Changing
  priority mapping is a global JVM behavior: it affects the render thread, GC threads and worker
  threads alike. On a client, the safe experiment is policy 1 only if frame pacing shows
  preemption stalls; it cannot override OS scheduling of other processes.

---

## 10. Windows timer-resolution mechanics

- Default Windows timer tick is **15.625 ms** (64 Hz); `timeBeginPeriod(1)` raises timer
  resolution so waitable timers / `Sleep(1)` can resolve at ~1 ms `[WEB]` S12/S13.
- Microsoft doc, verbatim points (S12 `[WEB]`):
  - Before Windows 10 v2004: global setting — all processes share the lowest requested period.
  - From Windows 10 v2004: no longer global; processes that called `timeBeginPeriod` get the
    lowest requested period among callers; processes that did not call it get no guarantee beyond
    default.
  - From Windows 11: if a window-owning process becomes fully occluded, minimized, or otherwise
    invisible/inaudible to the user, Windows does not guarantee a higher resolution than default.
  - Warning from docs: higher resolution improves timeout accuracy but can reduce overall system
    performance (more scheduler switches) and prevent CPU power management from entering
    power-saving states.
- GLFW does **not** call `timeBeginPeriod` (S16 `[WEB]`), so vanilla 1.8.9 on LWJGL2/GLFW has no
  raised timer; LWJGL2's `Sync.sync(fps)` uses `Thread.sleep(1)` in a loop with a running average
  and `Thread.yield` plus a `"LWJGL Timer"` accuracy thread (S15 `[WEB]`). With a 15.6 ms tick,
  that sleep loop overshoots badly (`research/80` G4 `[DOC 80]`).
- Our helper already takes `timeBeginPeriod(1)` through the JNI bridge and matches it with
  `timeEndPeriod(1)` (`OjbsHelper.java:8127–8160`, `Boot.java:945–952`, `native.rs:705–760`)
  `[LOCAL]`, and its own limiter sleeps-then-spins on a `System.nanoTime` deadline. Because the
  call happens inside the game process, Windows 10 v2004+ grants the 1 ms period to that process;
  on Windows 11 it is revoked when the game window is fully occluded/minimized. The bridge keeps
  the period only while `timerResolution` is on and releases it on shutdown; the agent's
  `TIMER_PERIOD` static tracks the held period (`native.rs:705–733`) `[LOCAL]`.
- `-XX:+PerfDisableSharedMem` is unrelated to the Windows timer: it disables HotSpot's
  `hsperfdata` mmap file, avoiding a known pause source when other tools read perf counters
  (rationale in our preset comment `launch.rs:343–345`, flag verified in all four JDK sources).

---

## 11. Heap sizing and ergonomics

| Source | Guidance |
|---|---|
| Lunar support FPS page (S7 `[WEB]`) | 8 GB RAM → 3 GB; 16 GB → 4 GB; 32 GB+ → 6 GB; rarely >6 GB; never >half system RAM |
| Lunar older boost page (S8 `[WEB]`) | Older cap of 4 GB |
| Aikar (S1 `[WEB]`) | `-Xms` = `-Xmx`, `AlwaysPreTouch` on servers to avoid commit/page-fault stalls during play |
| Our launcher `[LOCAL]` | No `-Xms` emitted; default `-Xmx` = Lunar `allocatedMemory` or 2 GB fallback |
| Lunar `memorySavings` (`[DOC 70]`) | MXBean sets `MinHeapFreeRatio=30`, `MaxHeapFreeRatio=40` (off 40/70) |
| 8u G1 defaults (`[WEB]` S4) | `G1NewSizePercent=5` (experimental), `G1ReservePercent=10`, `G1HeapWastePercent=5`, `G1MixedGCCountTarget=8`, `G1MixedGCLiveThresholdPercent=85`, `G1HeapRegionSize=0` (ergonomic) |
| Our preset `[LOCAL]` | `MaxGCPauseMillis=20`, `G1NewSizePercent=20`, `G1ReservePercent=20`, `ParallelGCThreads=min(cores,4)`, `PerfDisableSharedMem` |

Trade-off notes `[INFERRED]`:
- `MaxGCPauseMillis=20` with `G1NewSizePercent=20` on a 3–4 GB heap means G1 grows young gen up to
  20% (≈600–800 MB) to keep pauses at 20 ms, while Aikar's server default starts at 30% and
  `research/91`'s client-tuned brucethemoose set uses 37 ms / 23%. A 20 ms target is aggressive
  for Java 8 G1 and may increase GC frequency / total GC CPU; test against 37–50 ms.
- `-Xms = -Xmx` + `AlwaysPreTouch` speeds steady-state by eliminating commit/page-fault stalls
  but raises startup time and committed RAM (Lunar's "never > half RAM" rule partially exists for
  this reason). With no `-Xms`, Java 8 starts at ergonomic initial heap (usually 1/64 of RAM) and
  grows — smooth for small sessions, extra step if growing quickly to 6 GB.
- `DisableExplicitGC` is only safe if nothing calls `System.gc()` expecting it to happen; Forge
  1.8.9 mods occasionally do. `ExplicitGCInvokesConcurrent` is the softer alternative on G1.

---

## 12. Measured benchmark corpus

All measured rows below come from third-party machines; none were run for this dossier.

### 12.1 Lazarus GC benchmark (`docs/benchmarks.md`, S3 `[WEB]`)

Machine: RTX 4070, Java 25, 1280×720, render distance 8, LWJGL3 legacy renderer; and macOS M2:

| GC | RTX 4070 (Java 25) | M2 macOS |
|---|---:|---:|
| G1 | 775 fps | 356 fps |
| Parallel | 923 fps | 375 fps |
| ZGC | 731 fps | 348 fps |
| Shenandoah | 737 fps | 349 fps |

Caveats stated in source / derived: differences are within run-to-run noise (up to ~25% spread in
the project's runs), direction differs from the Hub pause table below; Parallel "wins" average FPS
here while ZGC/Shenandoah cut pause lows elsewhere. Stock Forge 1.8.9 on Java 8 on the same test
setup measured ≈666 fps (vanilla LWJGL2), and Forge 1.8.9 LWJGL2 488 fps vs LWJGL3 legacy 739 fps
on Java 25 — the renderer and Java version move FPS far more than the GC choice `[WEB]`.

### 12.2 Silence Hub GC table (already in `research/91` §2.12 `[DOC 91]`)

| GC / runtime | Max pause | 1% low | 0.1% low |
|---|---:|---:|---:|
| Parallel GC, Java 8 baseline | 84.6 ms | 52.4 fps | 18.2 fps |
| G1GC optimized, Java 17/21 | 14.2 ms | 114.8 fps | 64.2 fps |
| Generational ZGC, Java 21 | <0.8 ms | 168.4 fps | 142.1 fps |

Caveat: GC and Java version both change between rows, so the improvement is not attributable to
GC alone `[INFERRED]`.

### 12.3 brucethemoose caveats (S2 `[WEB]`)

- JVM tweaks mostly cut stutter; they barely move average FPS.
- `-XX:+UseStringDeduplication` benched slower on that test suite — note this contradicts the
  MC Competitive Guide advice cited in `research/91` §2.12.
- ZGC produced a significant client FPS hit on the author's 8c/16t laptop; good server pause
  behavior, worse client throughput.
- Shenandoah good on clients per that README, hurts server throughput.
- Large pages need admin on Windows.
- `ThreadPriorityPolicy=1` needs root/sudo on Linux (irrelevant for our Windows target).

### 12.4 Compatibility evidence (S3, S14 `[WEB]`)

- Forge 1.8.9 (FML 11.15.1.2318) boots to a loaded world on Temurin 17.0.19, Corretto 21.0.9, and
  Corretto 25.0.4 with Mixin 0.7.11 and OptiFine HD U M5 on Windows 10 (Lazarus compatibility doc).
- Since Java 17 module restrictions, stock 1.8.9 needs patching (`lwjgl3ify-1.8.9` lists 33
  `--add-opens`, `-Djava.system.class.loader`, `-Djava.security.manager=allow`). Our launcher's
  Java 8 pin is the zero-patch path today.

---

## 13. Ranked top-10 next actions (for our launcher / build)

Ranked by expected stability/accuracy win per effort for the `ojbs-launch` + `ojbs-helper` stack.
All are proposals, not implemented.

| # | Action | Where | Why / evidence | Effort |
|---:|---|---|---|---|
| 1 | **Validate the current preset flags on the exact `jre-legacy` 8u51 binary** via `-XX:+PrintFlagsFinal` | launcher test / docs | §4.2 was checked on jdk8u master, not 8u51; flags like `G1NewSizePercent` (experimental, needs unlock — already set), `PerfDisableSharedMem` must exist on 8u51 | S |
| 2 | **A/B `MaxGCPauseMillis` 20 vs 37 vs 50 and `G1NewSizePercent` 20 vs 23 vs 30** at fixed heap on one rig | preset constants in `launch.rs:336–337` | Our 20 ms target is more aggressive than both Aikar server (200 ms) and brucethemoose client (37 ms); 8u G1 may trade GC CPU and stutter; §11/§12 | S-M |
| 3 | **Add GC-log toggle** emitting Java 8 logging string into `<game_dir>\logs\gc.log` when a debug flag is on | `LowLatencySettings` / `jvm_args` | §8 gives exact Java 8 flags; without logs we cannot see pause causes in user reports | S |
| 4 | **Test `-XX:+ParallelRefProcEnabled`, `-XX:+DisableExplicitGC`, `-XX:+AlwaysPreTouch` (+ `-Xms` = `-Xmx`) as opt-in extras** | `LowLatencySettings` | Aikar and brucethemoose both set them; explicit `System.gc()` exists in some 1.8.9 mods so keep opt-in / pair with `ExplicitGCInvokesConcurrent` | S |
| 5 | **Ship `-XX:+DisableAttachMechanism` parity line** (optional setting) | launcher args | Lunar sets it on 1.8.9 by default `[DOC 43]`; also blocks attach-based debuggers/profilers (our own JVMTI agent is `-agentpath:` at startup, unaffected) `[INFERRED]` | S |
| 6 | **Add heap-size guidance in GUI** mirroring S7 (3 GB/8 GB, 4 GB/16 GB, 6 GB/32 GB+, never >half RAM) and show resolved `-Xmx` | GUI config | Launcher already reads Lunar `allocatedMemory` and fallback 2 GB; a 2 GB default for 8 GB machines is below current official guidance | S |
| 7 | **Check `-XX:ConcGCThreads` / `ParallelGCThreads` split and cap** | `launch.rs:316–318` | Preset caps `ParallelGCThreads` at 4 but leaves `ConcGCThreads` ergonomic; on high-core chips G1's concurrent marking threads can compete with render thread `[INFERRED]` | S |
| 8 | **Prototype Java 17+ 1.8.9 runtime lane** (Zulu/Temurin 17, `--add-opens` list from lwjgl3ify, opt `-XX:+UseG1GC`/`UseZGC`) | new launcher profile | Matches Lunar's actual runtime and unlocks Java 21/25 + ZGC + compact headers later; requires runtime module opens, major effort | L |
| 9 | **Evaluate `ThreadPriorityPolicy=1` experiment** (not default) | launcher flag candidate | §9: on Windows maps priority 10/11 to `TIME_CRITICAL`; can help preemption but affects all JVM threads; test on slow-CPU rigs | S-M |
| 10 | **Keep `-XX:+PerfDisableSharedMem` and add JIT/code-cache bundle as experiment** (`ReservedCodeCacheSize=350M`, `MaxInlineLevel=15`, `-XX:-DontCompileHugeMethods` etc. after PrintFlagsFinal) | launcher flag candidates | §7; no benchmark data exists for 1.8.9; only ship after A/B | M |

*Do not do:* add `-XX:+UseStringDeduplication` by default (benched slower on S2 vs guide advice);
paste Aikar's server set wholesale into the client default (server-tuned, higher new-gen
reservation); enable ZGC on Java 8 (nonexistent) or on Java 17/21 clients without measuring the
FPS hit (S2).

---

## 14. Gaps / no-data

- No benchmark comparing **Mojang `jre-legacy` 8u51** vs current Temurin 8u5xx (or Lunar's Zulu
  17.0.21.1) on 1.8.9 client FPS/stutter.
- No published 1.8.9 benchmark isolating each G1 flag (`MaxGCPauseMillis`, `G1NewSizePercent`,
  `G1ReservePercent`, `ParallelGCThreads`) or JIT/code-cache flags.
- No measurement of our current preset vs no preset on the same rig in this pass.
- Exact presence of brucethemoose's Java 8-only JIT flags (`MaxInlineLevel`, `MaxNodeLimit`,
  `NodeLimitFudgeFactor`, `DontCompileHugeMethods`, `NmethodSweepActivity`, `UseFPUForSpilling`,
  `UseXMMForArrayCopy`, `AlwaysActAsServerClassMachine`) on the specific 8u51 binary was not
  verified (checked only against jdk8u master globals in part).
- Lunar's Java 17 launch-data `extraArguments` flag text (`Dnn`/`Mnn`/`Unn`) was not extracted from
  the Electron bundle in this pass; research/43 documents the mechanism and names only.
- No information on macOS/Linux client behavior beyond the doc notes in §9; out of scope for our
  Windows 10/11 target.
