# REVIEW — ojbs v0.1 → v0.2 (independent second pass)

Reviewer: external architect review. Date: 2026-12-17.
Scope: workspace at `C:\Users\jpzan\Downloads\ojbs-lunarclient making` — `ojbs-agent` runtime hooks, `ojbs-launch` Java runtime auto-install, docs claims. No files outside this report were modified.

**Verdict: fix-first.** The agent hook layer is solid and verified on both Java 8 and 17. One High-severity launcher defect defeats the headline v0.2 feature (Java 8 auto-install) on any machine that has a modern JDK in `JAVA_HOME`/`PATH` — including this one. Everything else is Medium/Low.

## Findings

| # | Severity | Area | Finding |
|---|---|---|---|
| 1 | **High** | launcher | `find_java` prefers `JAVA_HOME`/`PATH` over the Java 8 runtime; auto-install only fires when *no* Java exists |
| 2 | Medium | agent | Breakpoint callback does blocking file I/O on the game thread (`store_chat_waypoints`) |
| 3 | Medium | agent | `extract_coords` requires a comma, but Lunar's pattern has `,?` — space-separated triples are missed |
| 4 | Medium | agent | Any capability/event setup failure returns `JNI_ERR`, aborting JVM startup instead of degrading |
| 5 | Low | agent | JNI local refs from `GetLocalObject`/`GetObjectClass` are not deleted in callbacks (frame teardown saves it) |
| 6 | Low | launcher | `ensure_file` remove-then-rename can fail on a locked file and leaves `.ojbs-tmp` behind |
| 7 | Low | launcher | `size_matches(path, None)` accepts any existing file as valid |
| 8 | Low | docs | README test count (128) and ROADMAP "Java 8 target unverified" are stale; both now verified |
| 9 | Low | agent | `payload-out` breakpoint is armed on the generic `bcy.a(Lff;)V`, so every outbound packet pays a JVMTI call |

### 1. High — Java selection bypasses the new Java 8 installer
`crates/ojbs-launch/src/jre.rs:48-92` resolves in this order: explicit → `mc_root/runtime/<component>` → `JAVA_HOME` (`:72`) → `PATH` (`:79`). `crates/ojbs-launch/src/launch.rs:287-300` only installs `jre-legacy` when `find_java` returns `Err` **and** `req.java.is_none()` (`:289`). Any JDK on the machine short-circuits both.

Evidence (this machine, `JAVA_HOME=C:\Users\jpzan\tools\jdk-21.0.12.1+1`):

```
ojbs-launch plan --mc-root C:\Users\jpzan\AppData\Roaming\.minecraft --account offline:Reviewer
java        C:\Users\jpzan\tools\jdk-21.0.12.1+1\bin\java.exe
command     ...\jdk-21...\bin\java.exe -Xmx2G ... net.minecraft.client.main.Main ...
```

No `runtime\jre-legacy` exists under that `.minecraft`; the installer never ran. Mojang pins Java 8 for 1.8.9 (`jre-legacy`), and the launcher's own error text says "Install a Java 8 runtime for 1.8.9" (`jre.rs:89`). I did not reproduce an in-game crash on 21 (no web access, did not boot the game), but the feature is dead on arrival for the common "developer with a modern JDK" case, and 1.8.9 on 21 is unsupported.

Fix direction: when the discovered runtime is not 8-compatible (or always, unless `--java` is explicit), prefer/install `jre-legacy`; at minimum fail with a clear "Java 8 required, pass `--java` or allow download" instead of launching on 21.

### 2. Medium — disk I/O inside a breakpoint callback
`crates/ojbs-agent/src/lib.rs:273-275` calls `store_chat_waypoints`, which loads and saves `waypoints.json` (`lib.rs:281-330`, save at `:326`) while the game thread is stopped in the JVMTI breakpoint handler. A slow disk or antivirus scan injects that latency straight into the client tick. The store mutex is also held across the save. Move persistence to a worker thread/queue; the callback should only enqueue.

### 3. Medium — coordinate scanner narrower than Lunar's patterns
`crates/ojbs-agent/src/hooks.rs:218` and `:225` require `,` between components. `ARCHITECT-CHECK.md` §3.3 quotes Lunar's `coordinates` regex as `...),? ...` — comma optional. Harness (compiled against the real `hooks.rs`) rejects:

```
"Rally: 100 64 -200" -> []
"X: 1 Y: 2 Z: 3"     -> []
"1, 2, 3"            -> [Coords { 1, 2, 3 }]
"[100, 64, -200]"    -> [Coords { 100, 64, -200 }]
```

README:285 and ROADMAP:42-43 claim parity with `waypoint-patterns.json`. Either accept the optional comma/space form or soften the docs. Note the HCF bracket form does work, and decimals/negatives work.

### 4. Medium — optional agent can abort the JVM
`crates/ojbs-agent/src/lib.rs:544, 557, 561, 565, 569, 577` return `jni::JNI_ERR` on `GetEnv(JVMTI)`, `AddCapabilities`, `SetEventCallbacks`, class-hook enable, lifecycle enable and breakpoint-event enable failures. `JNI_ERR` from `Agent_OnLoad` aborts VM startup. For an observer/utility agent, a missing optional capability (another agent/debugger holding it, restricted VM) should log and continue with hooks disabled, not prevent the game from starting. Keep `JNI_ERR` only for "cannot get JVMTI at all".

### 5. Low — undeleted local refs
`packet` (`lib.rs:232, 335, 363`), `packet_cls`/`cls` (`:238, 341, 369`), `component` (`:245`), the slot-0 ref in `on_tick` (`:396`) and `cls` in `component_text` (`:441`) are never `DeleteLocalRef`'d, although `result`/`value`/`buf` are. Verified non-fatal: 2,000,000 tick breakpoints under `-Xcheck:jni` completed with zero JNI warnings, so the VM frees callback locals on return. Still worth fixing for hygiene/portability; do not hold refs across callbacks.

### 6–7. Low — installer edge cases
`crates/ojbs-launch/src/download.rs:101-104` deletes the destination then renames the temp file; if the destination is locked (runtime in use) the rename fails and `<name>.ojbs-tmp` is left behind. `size_matches(path, None)` (`:34-42`) returns true for any existing file; harmless for the runtime manifest (all files carry size+SHA-1, verified) but weak for callers that omit size.

### 8. Low — stale docs
- `README.md:51-52` says 128 tests; the main bench now reports 136 (agent 11, core 33). My run at review start passed 128/128.
- `ROADMAP.md:54-55` still lists "Java 8 runtime target verification" as open. I ran the harness on the installed `jre-legacy` 8u51: agent loaded, chat/payload/tick hooks fired, `-Xcheck:jni` clean. That item can be closed.
- `ARCHITECT-CHECK.md:364-367` is accurate about the 192-file/143 MB install, but its note that `JAVA_HOME` was present is exactly the trap in finding 1.

### 9. Low — per-packet JVMTI cost
`bcy.a(Lff;)V` is the generic outbound path; the breakpoint fires for every packet and `on_payload_out` calls `GetClassSignature` before filtering (`lib.rs:369-375`). Fine for now, but it is a per-packet VM call on the game thread.

## Verified good

- **Build/tests:** `cargo test --workspace --offline` → 128 passed at review time (52 accounts, 10 agent, 26 core, 17 decomp, 10 hud, 13 launch). `cargo build -p ojbs-agent --offline` clean. PowerShell surfaces cargo stderr as `NativeCommandError`; exit codes were 0. (Main bench now reports 136 after the waypoint-store additions.)
- **Real 1.8.9 signatures** (`javap` on the actual 1.8.9 jar): `eu.c()/e()`, `fy.a:Leu;`, `fy.b:B`, `gg.a:String`, `gg.b:em`, `im`, `bcy.a(Lfy;)V`, `bcy.a(Lgg;)V`, `bcy.a(Lff;)V`, `ave.s()V`, `em extends io.netty.buffer.ByteBuf` with `readableBytes()I`. Slot indices are correct for instance methods (`0=this, 1=arg`).
- **Harness, default hooks (Java 17, `-Xcheck:jni`):** chat #1–#4, waypoints from labelled/bracket/decimal text, null component handled, `payload-in channel=lunar:apollo bytes=42`, `payload-out channel=REGISTER bytes=9`, clean VM-exit counters.
- **`hooks=none`:** no breakpoints armed, clean exit. **`hooks=tick`:** armed on `ave.s()V`, fired to 45. **2,000,000 tick events:** no JNI warnings, no local-ref overflow.
- **Malformed inputs:** `fy` with an `Object` field → chat hook arms but reads no text, no crash; `bcy` with no `a(Lfy;)V` → "not armed" and clean exit. Exceptions are checked and cleared on every JNI lookup path.
- **Java 8 target:** the same agent DLL loads and works on the installed Mojang `jre-legacy` 8u51 (chat 4, payload-in 1, payload-out 1, 2000 ticks, `-Xcheck:jni` clean).
- **Live Mojang runtime API:** index entry `windows-x64/jre-legacy` → `8u51-cacert462b08`, manifest 80,031 bytes, SHA-1 `03828bb8455f3cef94869286a0d941dd16933239` (matches index). Manifest has 192 files + 16 directories. `java.exe` URL returned 200, 206,432 bytes, SHA-1 `e69bffb8015f7f6d2593a357141a153208de53a0`; `rt.jar` 63,484,393 bytes.
- **End-to-end install:** `ensure_runtime` wrote 208 entries (192 files, 16 dirs) to a scratch root, and the installed `java.exe -version` reports `1.8.0_51`. `find_java` then resolves it. Manifest size/SHA-1 are checked before extraction (`runtime.rs:201-219`).
- **Path safety:** `safe_join` rejects absolute/UNC paths, drive prefixes and `..`; normal joins work. Unit test `safe_join_rejects_traversal_and_absolute` passes. Runtime writes stay under `<mc-root>/runtime/<component>`.
- **Auto-download guard:** an explicit `--java` that does not exist errors out and does **not** trigger a download (`launch.rs:289`), which is the intended behavior.
- **Concurrency:** no JNI/JVMTI calls are made while holding `hooks`/`waypoint_store` (lock scopes are short); breakpoints are keyed by distinct `jmethodID` values, and `readableBytes` resolves through the `em` superclass chain.

## Unverified

- Full game launch + server join with hooks (ARCHITECT-CHECK §7 claim). Not re-run; booting a window was out of scope for this pass.
- Behavior against Lunar's own client jar (extra classloaders/patched classes). The agent arms on class prepare, so a second `bcy` load would attempt a duplicate breakpoint; it logs and continues, but this was not exercised.
- Whether 1.8.9 actually crashes on JDK 21 in this environment. Finding 1 is about selection, not a reproduced crash.
- New `waypoints.rs` / `ojbs-core` store code added after the audit brief (out of scope; noted for follow-up).

## Commands run (representative)

```
cargo test --workspace --offline
cargo build -p ojbs-agent --offline
java -Xcheck:jni -agentpath:...\ojbs_agent.dll=hooks=chat|payload|send -cp classes Main default
java -Xcheck:jni -agentpath:...\ojbs_agent.dll=hooks=tick -cp classes TickMain 2000000
<installed jre-legacy 8u51>\bin\java.exe -Xcheck:jni -agentpath:...\ojbs_agent.dll=... Main default
ojbs-launch plan --mc-root %APPDATA%\.minecraft --account offline:Reviewer
cargo run --manifest-path probe/Cargo.toml -- install   # ensure_runtime end-to-end
curl launchermeta.../all.json ; curl piston-meta.../manifest.json ; curl piston-data.../java.exe
javap -p -classpath 1.8.9.jar eu fy gg im em bcy ave
```

Scratch artifacts and logs: `C:\Users\jpzan\AppData\Local\Temp\ojbs-review-020\` (`run-default-xcheck.log`, `run-none.log`, `run-tick.log`, `run-tick-stress.log`, `run-tick-2m.log`, `run-wrongshape.log`, `run-nomethods.log`, `run-java8-default.log`, `run-install.log`, `plan-real.log`). No Java, cargo or rustc processes were left running (checked with `Get-Process`).

## What to do next

1. Fix finding 1 before anything else: make the launcher prefer/install Java 8 unless `--java` is explicit, and reject an incompatible discovered runtime with an actionable message. This is the only blocker.
2. Move waypoint persistence off the breakpoint callback (finding 2) and decide the comma-optional form for coordinates (finding 3).
3. Downgrade optional-agent failures to "log and continue" (finding 4), then clear the local-ref and installer nits.
4. Refresh README/ROADMAP counts and close the Java 8 verification item; add the Java-selection behavior to the README's discovery section.
5. Follow-up review of the new `ojbs-core` waypoint store (atomic save, schema, duplicate policy) — added after this brief.
