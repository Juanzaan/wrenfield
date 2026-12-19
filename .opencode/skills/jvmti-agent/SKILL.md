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
| `state=<file>`, `apollo-state=<file>`, `apollo=<file>` | JSON snapshots (atomic writes) |
| `register=off` | disable `REGISTER` + `PlayerHandshakeMessage` on join |
| `transform=<list>` | `\|`-separated rules, applied in order |
| `rules=<file>` / `patches=<file>` | rule file armed at load; default is the embedded `patches/lunar-v1_8.rules`; `rules=off` disables |
| `replay=<file.mcpr\|.rewind>[,limit=N][,snapshot=S]` | record plugin traffic and tick markers |

## Capabilities

`Agent_OnLoad` adds exactly what the two mechanisms need:
`can_generate_all_class_hook_events`, `can_generate_breakpoint_events` (when any breakpoint
hook is armed) and `can_access_local_variables`. A rejected capability logs
`running degraded: ...` and lets the VM start; only a missing JVMTI environment aborts
`Agent_OnLoad`.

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

Breakpoints are keyed by `jmethodID`; arming is idempotent and logged once.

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
| `crates/ojbs-agent/src/native.rs` | native kernels |
| `crates/ojbs-agent/src/replay_recording.rs` | `.mcpr` / `.rewind` writer |

```powershell
cargo test -p ojbs-agent
cargo build -p ojbs-agent --offline
powershell -NoProfile -ExecutionPolicy Bypass -File tools\live-test.ps1 -DryRun
```

Rules: never lower a cap to make a rule fit; a rule that cannot bind is skipped, never
fatal; one failing rule leaves the class unchanged; rules target vanilla notch names, so
OptiFine-suffixed methods (`$v1_8`) need OptiFine applied first; cite class + method with
`[LOCAL]`/`[INFERRED]`; never paste Lunar code bodies into the repo.
