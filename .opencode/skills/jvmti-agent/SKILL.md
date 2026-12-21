---
name: jvmti-agent
description: Work on the ojbs JVMTI agent that hooks Minecraft 1.8.9 - -agentpath options, capabilities, ClassPrepare breakpoints, ClassFileLoadHook transforms, mixin=/member=/unit= rule syntax, callback descriptors and class-loader visibility. Use when patching classes in-game or debugging why a hook or rule did not fire.
---

# JVMTI agent (`ojbs_agent.dll`)

Rust `cdylib` loaded into the 1.8.9 JVM with
`-agentpath:<path>\ojbs_agent.dll=key=value,key=value`. It does two different jobs:

1. **Breakpoint hooks** - read `this`/arguments at runtime, no bytecode change.
2. **Class-file transforms** - rewrite class bytes in `ClassFileLoadHook` before verification.

## Load and options

```powershell
cargo build -p ojbs-agent --offline
# launcher passes it through:
.\target\debug\ojbs-launch.exe launch --account lunar `
    --agent .\target\debug\ojbs_agent.dll `
    --agent-options "hooks=frame|entity,transform=mixin=ave#av()V:head:ojbs.Hooks.onFrame:this=true"
```

| Option | Meaning |
|---|---|
| `inspect=<p1>\|<p2>` | class-name prefixes to inspect (default `net/minecraft/` and `com/moonsworth/`) |
| `show=<p1>\|<p2>` | prefixes to log individually |
| `log=classes\|all\|off`, `methods` | logging detail |
| `dump=<dir>` | raw class bytes under `<dir>/<internal/name>.class` |
| `hooks=chat\|payload\|send\|tick\|frame\|entity` | breakpoint set (`all`, `none`; `frame` arms `ave.h()V`, `entity` arms `biu.a(Lpk;DDDFFZ)Z`) |
| `state=<file>`, `apollo-state=<file>`, `apollo=<file>` | JSON snapshots (atomic writes); `state=` also arms the inbound whole-packet hook and merges the world-tracker summary into the snapshot |
| `register=off` | disable `REGISTER` + `PlayerHandshakeMessage` on join |
| `transform=<list>` | `\|`-separated rules, applied in order |
| `rules=<file>` / `patches=<file>` | rule file armed at load; default is the embedded `patches/lunar-v1_8.rules`; `rules=off` disables |
| `replay=<file.mcpr\|.rewind>[,limit=N][,snapshot=S]` | record plugin traffic and tick markers |

## Lunar's agent checks (research/150 §2.6, §4)

Lunar looks for injected agents; these are the documented checks and bypasses
(Weave-Loader v1.4.1, `lunar-patcher`):

- The official game argv carries `-XX:+DisableAttachMechanism`, and Lunar sets
  `_JAVA_OPTIONS` / `JAVA_TOOL_OPTIONS` / `JDK_JAVA_OPTIONS`. The maintained lcqt2
  fork strips the flag and those env vars from the child before splicing
  `-javaagent:` before `-cp` (`gui/inject/main-inject.cjs:140-153`).
- The agent check Weave defeats is `RuntimeMXBean.getInputArguments()`: retransform
  `sun/management/RuntimeImpl` (`canRetransform=true`), return a copy with every
  string containing `javaagent` removed, then drop the transformer
  (`ArgumentSanitizer.kt:10-60`). Extend the filter to `agentpath` for our JVMTI
  case; verify with the dry-run harness.
- Ichor prebakes classes into bake caches before the agent sees them; Weave sets
  `-Dichor.prebakeClasses=false` on Lunar (`Agent.kt:51-58`).
- Weave loads mods from `~/.weave/mods` (`weave.mods.directory`,
  `weave.mods.override`).

## Capabilities

`Agent_OnLoad` adds exactly what the two mechanisms need:
`can_generate_all_class_hook_events`, `can_generate_breakpoint_events` (when any breakpoint
hook is armed) and `can_access_local_variables`. A rejected capability logs
`running degraded: ...` and lets the VM start; only a missing JVMTI environment aborts
`Agent_OnLoad`.

## JVM 8 / 17 / 21 matrix (`research/intel-future-jvm-internals.md`)

The helper and agent must load on all three; the game lane is Java 8, the Lunar menu/HUD lane
is Zulu 17.

- **Version constants.** `JNI_OnLoad` (the `System.loadLibrary` hook) must return
  `JNI_VERSION_1_8` (`0x00010008`) to run on 8, 17 and 21; `JNI_VERSION_10` succeeds on 17/21
  but fails on 8 with `JNI_EVERSION` (-3). Our `-agentpath` entry is `Agent_OnLoad`, which
  returns `JNI_OK`, not a version (`research/136`). Ask for `JVMTI_VERSION_1_0` in `GetEnv` -
  it is the portable request; a release-specific version fails on an older VM.
- **Class file versions** are 52 (Java 8), 61 (17), 65 (21). A helper class that mentions a
  Java 9+ type (`VarHandle`, `Module`, `Lookup.defineClass`) in its descriptor or body fails at
  class load with `NoClassDefFoundError`, not at the call site. Put 9+ code in a separate
  class loaded only after a version check.
- **Module walls** apply to named modules, not the game. Minecraft and our jars are on the
  class path (unnamed module), and `Module.isOpen` is always true for an unnamed module.
  `--add-opens` is for JDK internals (`java.base/java.lang`), not `net.minecraft.*`. Prefer
  `Instrumentation.redefineModule` or JVMTI `AddModuleOpens` over launcher flags.
- **`ClassFileLoadHook` output must be JVMTI-allocated** (`Allocate`); the VM frees it with
  `Deallocate`. `crates/ojbs-agent/src/lib.rs` `set_transformed_class` is the owner - never
  hand it Rust-owned memory.
- **Retransform is body-only** (see `jvm-bytecode-verification`): no new fields or methods, no
  signature/modifier/inheritance changes, no `NestHost`/`NestMembers`/`Record`/
  `PermittedSubclasses` changes.
- **CDS.** An agent that appends to the bootstrap path kills app-class sharing, and dumping
  with a native JVMTI agent was unsupported before JDK 26. Train without the agent, run with
  `-Xshare:auto` (never `-Xshare:on`), and log `-Xlog:cds`.
- **JDK 24+ native access (JEP 472).** Loading the agent library or declaring native methods
  may warn unless the launcher passes `--enable-native-access=ALL-UNNAMED`. JNI itself is not
  deprecated.
- **JDK 21 virtual threads.** `GetAllThreads` returns platform threads only, and many JVMTI
  functions return `JVMTI_ERROR_UNSUPPORTED_OPERATION` for a virtual thread. Never assume a
  callback thread is a platform thread.
- **`Unsafe` is on a removal path** (JEP 471/498). Do not add memory-access `Unsafe`; on 9+ use
  `MethodHandles.privateLookupIn` + `VarHandle`, on 8 keep reflection in one Java-8-only class.

## Breakpoints (`ClassPrepare`)

`ClassPrepare` fires when a class is loaded and linked but before it is initialized. The
agent matches the class against the notch names in `crates/ojbs-agent/src/hooks.rs`,
resolves the target with `GetMethodID`, and calls `SetBreakpoint`. On a `Breakpoint` event
it reads `this` and the arguments through JNI local-variable access.

| Target | Hook |
|---|---|
| `bcy.a(Lfy;)V` | chat |
| `bcy.a(Lgg;)V` | inbound custom payload |
| `bcy.a(Lff;)V` | outbound packet (`im` = C17 custom payload) |
| `ave.s()V` | tick |
| `ave.h()V` | frame (HUD/menu/helper) |
| `biu.a(Lpk;DDDFFZ)Z` | per-entity render dispatcher |
| `ek.a(Lio/netty/channel/ChannelHandlerContext;Lff;)V` | inbound whole packet, armed by `replay=` or `state=` (`wants_packet_in`) |

Breakpoints are keyed by `jmethodID`; arming is idempotent and logged once.

### Network breakpoint rules (`research/118`)

- `bcy` inbound handlers run on the **Netty event-loop thread**, before
  `PacketThreadUtil` (`fh.a`) hands the packet to the game thread and throws
  `ThreadQuickExitException`. At a breakpoint head, read packet fields and copy
  bytes only - never touch `Minecraft`, `World`, entities, screens or the player.
  Enqueue with `Minecraft.addScheduledTask` if you need game-thread state.
- Game-owned `ByteBuf`/`PacketBuffer` (`gg.b`, `im.b`) are not yours: copy with
  `getByte`/`getBytes` (non-consuming), never `read*`, never retain/release/store.
- `ff.b(em)` serializes the body into a **fresh** scratch `PacketBuffer` per
  callback; the buffer is not thread-safe.
- Never throw from a breakpoint callback - it kills the Netty thread and the
  connection.
- Injecting a packet by calling the method you are hooked on re-enters the hook.
  Guard by channel/flag (the REGISTER/Apollo path does), not by "am I inside".
- Singleplayer runs client and integrated server in one JVM with two
  `NetworkManager`s (`ek`); a breakpoint on `ek.a(ctx, ff)` fires for both. Filter
  by direction (`fg.a`/`fg.b`), `ek.c` state or `Channel.remoteAddress()`.
- One capture, many consumers: read id/state/body once (`capture_packet`) and fan
  out - replay takes every packet, the world tracker only `Play` state (a login or
  status body just fails the typed decoder).
- Heavy work off the Netty thread: the breakpoint does `try_send` into a bounded
  `sync_channel` (256 slots) and nothing else; the consumer thread owns the state.
  A full queue drops packets and is counted, logged throttled (1st, then every
  1000th) - never block, decode or allocate-in-a-loop on Netty.
- Caps at the boundary: outer frame 2,097,151 bytes, decompressed frame
  2,097,152, `S3F` payload 1,048,576, `C17` payload 32,767, one replay record
  2 MiB (`replay_recording::MAX_RECORD_BYTES`).

## Transforms (`ClassFileLoadHook`)

The hook receives every inspected class before the JVM verifies it. Order inside the
callback: filter by prefix -> optional dump -> parse with `ojbs-decomp` -> run the
`Transformer` rule registry -> `SetClassFileLoadHookEvent::set_transformed_class`. Any rule
error is logged once and the **original bytes are kept** - a bad rule degrades to vanilla,
it never produces a broken JVM. The patched class is re-parsed and structurally verified
before it is returned.

## Rule syntax

Rules ride `transform=` (`|`-separated) or one per line in a rules file (`#` comments).

```text
mixin=<class>#<method><desc>:<point>:<callback>[:<options>]
mixin=<class>:<method>:<desc>:<point>:<callback>[:<options>]
member=<class>#field:<name>:<desc>[:static]
member=<class>#method:<name><desc>:<callback>[:static]
member=<class>#interface:<name>
unit=random[:filter=<prefix>][:exclude=<prefix>][:callback=<class>#<method>()D][:impl=<class>]
unit=gl-guard[:filter=<prefix>][:guard=<class>#<method>()V]
unit=gson-fix[:filter=<prefix>][:callback=<class>#<method>(Lcom/google/gson/stream/JsonReader;)C]
```

`<class>` is a notch name (`ave`) or an internal JVM name. Points:

| Point | Matches |
|---|---|
| `head` | offset 0, before the first instruction |
| `tail` | the last return |
| `return` / `return:<n>` | every return, or the n-th (0-based) |
| `invoke:<owner>#<name><desc>` | an invocation (`owner.name<desc>` also accepted) |
| `field:<owner>#<name>:<desc>[:get\|put]` | a field access |
| `new:<type>` | a `new` |
| `constant:"<text>"` / `constant:<int>` | a pushed constant |

Options: `ordinal=<n>`, `mode=inject|redirect|return|arg|constant|overwrite`, `arg=<n>`,
`cancellable=true`, `this=true`.

## Callback descriptor derivation

The callback is `<class>.<method>` or `<class>#<method>`; its descriptor is derived, never
written by hand:

| Mode | Callback descriptor |
|---|---|
| `inject` (default) | `(<target args>)V` |
| `inject` + `cancellable=true` (head only) | `(<target args>)Z` |
| `redirect` | full stack shape of the redirected site |
| `return` | `(<target args><ret>)<ret>` |
| `arg` | `(<arg type>)<arg type>` |
| `constant` | `(<constant type>)<constant type>` |
| `overwrite` | `(<target args>)<ret>` |

`this=true` prepends `L<target class>;`. A callback named in a rule must exist as a
`public static` method in `java/ojbs-helper/src/Hooks.java` (`ojbs.Hooks`) or the rule is
skipped at arm time with one log line.

## Class-loader visibility

A patched class can only call a callback host its own loader can see. Define `ojbs/Hooks`
(and the bridge interfaces) in the loader that loaded the patched class:

- at `VMInit`, in the system/application loader, before any game class links;
- at `ClassPrepare`, in that class's loader, before it is initialized.

The helper's `ojbs.ingame.Boot$ByteLoader` is a child loader - vanilla classes cannot see
anything defined there, and the first callback would die with `NoClassDefFoundError`.
Implementation: `crates/ojbs-agent/src/render.rs` (`ensure_callback_classes`,
`ensure_callback_classes_in_system_loader`, `ensure_callback_classes_in_loader`).
Verify with `-Xlog:class+load`: `ojbs.Hooks` must be loaded by the game's loader
(`sun.misc.Launcher$AppClassLoader`), never by `Boot$ByteLoader`.

## Method-body facts (1.8.9, major 52)

- Java 8 uses the type-checking verifier: any branch target needs a `StackMapTable` frame.
- Lengths, `max_stack`/`max_locals`, branches (including switch padding), the exception
  table, `LineNumberTable`, `LocalVariableTable` and `LocalVariableTypeTable` all store
  offsets that must be remapped after an insertion.
- `StackMapTable` frames are `offset_delta`-encoded relative to the previous frame, so one
  insertion shifts every later delta; a new branch target needs a new full frame.
- Frame-preserving edits only: replace an instruction with the same length and stack
  effect, redirect an invoke with an identical descriptor, or insert straight-line
  stack-neutral code at an existing frame boundary. `insert_before_frame` refuses offset 0
  unless a frame exists there; a cancellable head inject emits a new frame and is refused in
  constructors and when a branch already targets offset 0.
- Caps: 64 rules, 64 MiB in/out, 16 transforms per class, 32 patches per method, 4 KiB
  inserted per method, 65,535 instructions scanned per method.

## Java runtime pitfalls (`research/110`)

- `GetStaticMethodID` **initialises the class** (JLS 12.4.1); `GetMethodID` does not. A lookup
  before the GL context/window exists can permanently poison a class with
  `NoClassDefFoundError: Could not initialize class X` - defer static lookups until the game is up.
- Check every lookup result and clear the pending exception; `ExceptionDescribe` prints and clears.
- There is no JVMTI `DefineClass`: that is JNI. A `NULL` loader means bootstrap, not "caller's loader";
  pass the game/app loader for helper code. Parent-first delegation is one-way.
- Never define a class that is already loaded: `LinkageError: loader constraint violation`.
- After retransform, a cached `jmethodID` is re-pointed at the new version; the old version gets a
  new id (`IsMethodObsolete`). Breakpoints in the class are cleared.
- Retransform may change bodies, constants and attributes only. Error codes: 60 bad format,
  62 fails verification, 63 method added, 64 schema changed, 66 hierarchy changed, 67 method
  deleted, 68 unsupported version, 70 class modifiers, 71 method modifiers, 79 unmodifiable,
  101 absent information (e.g. no LocalVariableTable). Atomic per call.
- `javac` does not emit a `LocalVariableTable` by default; never depend on it at runtime.
- Breakpoints rewrite bytecode to `_breakpoint`, deoptimise the method and block JIT while set.
  A no-op `MethodEntry` callback measured ~71 ns vs 1.44 ns baseline (~50x); `MethodEntry` +
  `MethodExit` costs thousands of percent. Use them for debugging, clear them after, and use
  instrumented guards in production.
- JNI: local refs live until the native method returns - `DeleteLocalRef` per loop or
  `PushLocalFrame`/`PopLocalFrame`; pair every `NewGlobalRef`; after an exception only
  Exception*/Release*/Delete*/MonitorExit/Push|PopLocalFrame are legal; `GetPrimitiveArrayCritical`
  sections must not call JNI or block - copy, release, then work.
- `JNIEnv*` belongs to one thread; native threads must attach and detach.
- `hs_err` triage: `Problematic frame` first (`C` our DLL, `V`/`v` VM, `j`/`J` Java), then
  `Current thread` state, `siginfo` address, Java frames, VM arguments. Run `-Xcheck:jni`.
- `jvmtiEventCallbacks` is 280 bytes on JDK 8..17 (JDK 21+ is larger); `can_generate_all_class_hook_events`
  is bit 26 of capabilities word 0; `GetLoadedClasses` returns 112 (`NOT_AVAILABLE`) inside
  `Agent_OnLoad` - use the `VM_INIT` callback instead.

## Rust <-> JVM interop discipline (`research/136`)

We depend on `jvmti-bindings 3`, not the `jni` crate. Its `JniEnv` is a thin `!Send + !Sync`
wrapper where every op is `unsafe`; inside callbacks use `CallbackContext::jni()`, which returns
`Option<&JniEnvRef>` - never manufacture an env for a callback that did not receive one (that is
the wrong-thread crash).

- **Local references are frame-scoped and finite.** The VM guarantees 16 on native entry;
  HotSpot's `-XX:MaxJNILocalCapacity` defaults to 65,536; an attached native thread frees none
  until it detaches. Bracket per-callback work in an RAII `LocalFrame` rather than relying on
  manual `delete_local_ref` (the agent now does this around breakpoint callbacks).
- **Cache classes as global refs, IDs once.** A `jclass` local dies at frame exit; `jmethodID` /
  `jfieldID` are opaque IDs - never `NewGlobalRef` them. IDs stay valid until the class unloads.
- **Exception check + clear after every throwing call.** With a pending exception only
  Exception*/Release*/Delete*/MonitorExit/Push|PopLocalFrame are legal. `RegisterNatives` throws
  `NoSuchMethodError` on a name/signature mismatch: describe and clear it on failure.
- **`GetPrimitiveArrayCritical` is a lease**: no JNI, allocation or blocking inside; release in
  LIFO order; check NULL and `isCopy`. `with_critical_array` enforces the shape by review, not
  by types.
- **`extern "system"` cannot unwind.** `catch_unwind` at every FFI entry; no `unwrap`/`expect`/
  indexing in the path; `panic = "abort"` defeats every guard.
- **Attach Rust-owned threads as daemon** (`AttachCurrentThreadAsDaemon`), detach on drop, never
  detach a VM-owned thread. A non-daemon attach keeps the VM alive.
- **Textures**: bulk `byte[]` uploads copy pixels into the Java heap and then to GL; a direct
  `ByteBuffer` (or `NewDirectByteBuffer` over Rust memory kept alive) removes one copy for large
  textures.
- **`jni` 0.22** (only if adopted outside the agent): `EnvUnowned` -> `Env` via `with_env`,
  `Global<T>` (not `Clone`; dropping may attach the thread), `Auto<T>`, `bind_java_type!`.
  `JNI_OnLoad` is a `System.loadLibrary` hook returning a JNI version (`JNI_VERSION_1_8` for the
  1.8.9 target); our `-agentpath` entry is `Agent_OnLoad`, which returns `JNI_OK`.
- **Measured cost:** an empty native call is 24-32 ns (`native-bench`, now in `%TEMP%\ojbs-experiments` after `6972e63`). Wire a kernel only
  above its crossover: transform ~256 points (3.70x), mesh 1 section (1.25x), hash ~768 bytes
  (1.20x); collision ~64 boxes and frustum ~384 boxes are parity; light and deflate lose.
  One crossing per batch, never per element.
- **Two class-file parsers, different jobs:** `jvmti_bindings::classfile` is the read-only
  inspector (zero dependencies, 256 MiB input default, typed attributes through Java 28,
  unknown attributes preserved, MUTF-8 explicit). `ojbs_decomp::classfile` is what the
  transformer uses (resolves constant-pool names while parsing, decodes bytecode, 64 MiB,
  Java 21). Do not swap them without re-running the dry-run harness.

`hs_err` triage: read `Problematic frame` first - `C [ojbs_agent.dll+...]` is us (bad id, stale
ref, wrong-thread env, critical-section violation, unwind across FFI); `V [jvm.dll+...]` with
`_thread_in_native` is often JNI misuse anyway. `-Xcheck:jni` names the rule you broke.

## Files, build, tests

| Path | Role |
|---|---|
| `crates/ojbs-agent/patches/lunar-v1_8.rules` | authored 1.8.9 rule set, embedded by default |
| `crates/ojbs-agent/src/transformer.rs` | rules, patcher, verifier, caps (largest file) |
| `crates/ojbs-agent/src/lib.rs` | `Agent_OnLoad`, capabilities, events, breakpoints, options |
| `crates/ojbs-agent/src/hooks.rs` | hook flags, notch-name targets, chat waypoint parsing |
| `crates/ojbs-agent/src/render.rs` | helper definition, callback-loader rule, frame push |
| `crates/ojbs-agent/src/apollo_client.rs` | REGISTER / handshake / JSON channel |
| `crates/ojbs-agent/src/apollo_modules.rs` | decoded Apollo module state |
| `crates/ojbs-agent/src/render_scene.rs` | cosmetics textures and posed models |
| `crates/ojbs-agent/src/appearance_display.rs` | pure formatting of Route A appearance data for the helper HUD (ASCII separators - the 1.8.9 font has no em dash) |
| `crates/ojbs-agent/src/dryrun.rs` | offline mixin dry-run harness: arms a rule file against a jar or class dir, one status per rule line, never writes back |
| `crates/ojbs-agent/src/native.rs` | native kernels |
| `crates/ojbs-agent/src/replay_recording.rs` | `.mcpr` / `.rewind` writer |
| `crates/ojbs-agent/src/state_writer.rs` | world tracker off the packet stream; bounded projection merged into the `state=` JSON |

```powershell
cargo test -p ojbs-agent
cargo build -p ojbs-agent --offline
powershell -NoProfile -ExecutionPolicy Bypass -File tools\live-test.ps1 -DryRun
```

Rules: never lower a cap to make a rule fit; a rule that cannot bind is skipped, never
fatal; one failing rule leaves the class unchanged; rules target vanilla notch names, so
OptiFine-suffixed methods (`$v1_8`) need OptiFine applied first; cite class + method with
`[LOCAL]`/`[INFERRED]`; never paste Lunar code bodies into the repo.

- Run a dev launch with `-Xcheck:jni`; it catches pending-exception misuse, wrong-thread envs,
  invalid ids and critical-section violations before they become `hs_err` files.
- The game lane is Java 8 (`jre-legacy`, 8u51): G1 flags are experimental there and need
  `-XX:+UnlockExperimentalVMOptions`. Lunar's own 1.8.9 runtime is Zulu 17 - test behaviour on
  both when the bug is version-shaped.
- Verify every transformed class (see `jvm-bytecode-verification`); a `VerifyError` in game is
  a failed build, not a runtime mystery.
- Prefer the dry-run harness (`cargo test -p ojbs-agent --offline dryrun`) over a live launch for
  a rule change; use `tools\live-test.ps1` only for the integration path.
