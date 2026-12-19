# 106 - Intel: bytecode transformer tooling (Rust crates, Java references, JVMTI agents)

Date: 2026-12-18. Author: web-intel agent 5. New file only; no code, no `crates/`, no `java/`, no existing `research/*.md` touched. Downloaded nothing executable; every source below was read over HTTP (crates.io API, docs.rs, GitHub raw/API, asm.ow2.io).

**Tags.** `[WEB]` = read from the URL named. `[INFERRED]` = my reading for our repo. `no-data` = searched, nothing found.

**Avoids duplication.** `research/54` (web harvest), `63` (Apollo protos), `88` (Lunar ecosystem), `93` (proto inventory), `99` (Rust crate ecosystem), `100` (JVM tuning), `101` (1.8.9 modding) were read first. `99` §2.1 already listed `cafebabe 0.9.0` and `classfile-parser 0.3.8` in one line each; this file expands the whole classfile-editing space, adds writer/verifier crates, Java-side references and JVMTI transformer agents, and maps each to our primitives (`research/59` §10, `research/74`). No other overlap.

---

## 0. TL;DR

1. **Our baseline (verified in this repo):** `ojbs-agent` depends only on `jvmti-bindings 3` + local `ojbs-*` crates (`crates/ojbs-agent/Cargo.toml:11-19`). Classfile parse/emit is our own: `crates/ojbs-decomp/src/{classfile.rs,bytecode.rs,emit_classfile.rs}`; the transformer is `crates/ojbs-agent/src/transformer.rs` (362,903 B) with caps `MAX_RULES=64`, `MAX_CLASS_BYTES=64 MiB`, `MAX_OUT_BYTES=64 MiB`, `MAX_TRANSFORMS_PER_CLASS=16`, `MAX_PATCHES_PER_METHOD=32`, `MAX_INSERT_BYTES=4096`, `MAX_INSN_SCAN=65535` (`transformer.rs:12-16,245-259`). **No classfile crate is in any Cargo.toml.**
2. **Best pure-Rust classfile *writer/verifier* found: `ristretto_classfile 0.36.0`** (Apache-2.0 OR MIT, MSRV 1.100.1, 43K SLoC, published 2026-12-06, from the `theseus-rs/ristretto` JVM) `[WEB]`. It has `ClassFile::from_bytes`/`to_bytes`/`verify`, `ConstantPool::add_*`, `Instruction`, `MaxStack`/`MaxLocals` traits, `VerifyMode`, `attributes`, `mutf8`. It is the only crate that both writes and *verifies*.
3. **Other writers exist but are weaker or licensed out:** `jclass 0.1.7` (Apache-2.0, parse *and* edit, `JClassInfo::from_reader` / `write_to`) `[WEB]`; `java-bytecode 0.3.0` (MIT OR Apache-2.0, raw+simple, byte-exact roundtrip, no StackMapTable validation) `[WEB]`; `noak 0.7.0` (MIT OR Apache-2.0, reader+writer, explicitly "Stack Map Frames are not automatically generated") `[WEB]`; `java-classfile 0.1.0` and `java-remapper 0.1.0` are **GPL-3.0-or-later** - read ideas, do not copy code `[WEB]`.
4. **Parse-only (not enough for us):** `cafebabe 0.9.0` (0BSD, Java 21 format, zero-copy `Cow<str>`) `[WEB]`, `classfile-parser 0.3.8` (MIT) `[WEB]`, `classfile 0.8.3` (MIT, `no_std` parser+validator, `dlunch/RustJava`) `[WEB]`.
5. **`asm-rs` is a false lead:** crates.io `asm-rs 0.2.1` is deprecated and re-exports `asm-kit` - a **CPU assembly** engine for x86/ARM/RISC-V, not Java ASM `[WEB]` https://github.com/hupe1980/asm-kit. `jbuild 0.1.11` is a Cargo-like Java build tool, no bytecode API `[WEB]`.
6. **`jvm-hook-rs` and `bytecode-rs` are `no-data`:** HTTP 404 on crates.io and no matching GitHub repo in three searches.
7. **`jekyll` is `no-data`** as a JVMTI/bytecode project: GitHub repo search for "jekyll bytecode", "jekyll jvm", "jekyll classfile", and "jekyll language:rust" returns only static-site tooling (e.g. `alexeygrigorev/rustkyll`) `[WEB]`. The closest live agents are `jvmti2`, `rvmti`, `CRUSSTY` and `mcjolt` (§4).
8. **Java-side reference that maps 1:1 to our rule engine: ASM `org.objectweb.asm.tree`** - `ClassNode`, `MethodNode`, `InsnList`, `AbstractInsnNode`, `MethodInsnNode`, `FieldInsnNode`, `JumpInsnNode`, `LabelNode`, `FrameNode`, `TryCatchBlockNode`, `LdcInsnNode`, `VarInsnNode`, `IincInsnNode`, `TypeInsnNode`, `InvokeDynamicInsnNode` `[WEB]` https://asm.ow2.io/javadoc/org/objectweb/asm/tree/package-summary.html.
9. **Lunar's own hook vocabulary is Mixin 0.8.7 + MixinExtras** (`101`:194 `[LOCAL 09]`; MixinExtras latest `0.5.5`) `[WEB]`. `research/74` §4 already counts the gap: 423 `@WrapOperation`/`@WrapWithCondition`/`@WrapMethod` uses and 201 `@ModifyExpressionValue`/`@ModifyVariable`/`@ModifyArg(s)`/`@ModifyConstant` uses unsupported by our transformer.
10. **Best native transformer references for stackmap-aware editing:** `acuarica/jnif` (C++11, MIT, data-flow analysis for stack map generation, `ClassFile::computeSize`/`write`) `[WEB]`; `klirii/JBIL` (C++, MIT, `ClassFile.hpp` + `Bytecodes.hpp`, constant-pool add/find); `JavaPerformance/jvmti`'s own `classfile` parser; and our `jvmti-bindings 3` already ships that parser module `[WEB]`.

---

## 1. Repo baseline - what we already have (no changes made)

| Piece | Path | Facts |
|---|---|---|
| JVMTI/JNI bindings | `crates/ojbs-agent/Cargo.toml:12` | `jvmti-bindings = "3"` (3.0.2, MIT OR Apache-2.0) |
| Classfile parser | `crates/ojbs-decomp/src/classfile.rs` | hand-rolled; `MAX_CLASS_BYTES` shared with transformer |
| Bytecode decoder | `crates/ojbs-decomp/src/bytecode.rs` | instruction decode |
| Classfile emitter | `crates/ojbs-decomp/src/emit_classfile.rs` | hand-rolled writer |
| Transformer | `crates/ojbs-agent/src/transformer.rs` | rule registry, `MethodPatcher::insert_before_frame`, StackMapTable re-encode, full re-verify |
| Rule set | `crates/ojbs-agent/patches/lunar-v1_8.rules` | 73 rules / 16 classes / 56 hook callbacks (`research/74` §3) |
| Embedded helper | `java/ojbs-helper/src/Hooks.java` | included via `HELPER_HOOKS_SOURCE` |

`[INFERRED]` Adding a classfile crate to the agent is a real dependency cost (the agent is a `cdylib` loaded into the JVM); a crate is worth it only if it replaces a piece we cannot verify ourselves - writer, verifier, or frame computation.

---

## 2. Rust crates - classfile parse / edit / write

All versions, licenses and dates from `https://crates.io/api/v1/crates/<name>` on 2026-12-18 `[WEB]`.

| Crate | Version | License | Last publish | Used by us? | What it solves | Read / write | Maps to our primitive |
|---|---|---|---|---|---|---|---|
| `ristretto_classfile` | 0.36.0 | Apache-2.0 OR MIT | 2026-12-06 | **No** | JVM classfile read/write/verify for Java up to 29; `ClassFile`, `ConstantPool`, `Instruction`, `Version`, `JAVA_*`, `ClassAccessFlags`, `verify()`, `VerifyMode`, `attributes`, `mutf8`; `MaxStack`/`MaxLocals` traits compute frame limits | R+W+verify | `MAX_STACK`/`MAX_LOCALS` recompute (`transformer.rs` §"max_stack / max_locals must be recomputed"), StackMapTable verification |
| `jclass` | 0.1.7 | Apache-2.0 | 2025-05-28 | **No** | "simple lib for java class file parse or edit"; `JClassInfo::from_reader`, `info.write_to` (`JavaGuard/jclass`) | R+W | Quick prototype editor; not JVMTI-grade |
| `java-bytecode` | 0.3.0 | MIT OR Apache-2.0 | 2026-10-05 | **No** | `raw` (byte-exact read/write) + `simple` (read-only view); `RawClassFile::parse`, `ParseOptions`, `RawClassFile::write`; `zip` feature for `.jmod` | R+W | Byte-exact roundtrip regression corpus for our emitter |
| `noak` | 0.7.0 | MIT OR Apache-2.0 | 2026-07-10 | **No** | Low-level classfile reader/writer; keeps unknown data; README: "Stack Map Frames are not automatically generated", writing attributes incomplete | R+W (partial) | Reference for what to *avoid* relying on |
| `classfile` | 0.8.3 | MIT | 2026-12-17 | **No** | `no_std` parser and validator for Java class files (`dlunch/RustJava`) | R only | Validation ideas |
| `classfile-parser` | 0.3.8 | MIT | 2024-10-10 | **No** | Full parse of Java classfiles (`Palmr/classfile-parser`) | R only | Nothing beyond our parser |
| `cafebabe` | 0.9.0 | 0BSD | 2025-06-03 | **No** | Java 21 format parser, typed constant-pool access, zero-copy `Cow<'a, str>` strings, minimal deps (`staktrace/cafebabe`) | R only | API ergonomics reference |
| `java-classfile` | 0.1.0 | **GPL-3.0-or-later** | 2026-09-28 | **No** | JVM classfile reader and writer (`codeberg.org/DM-Earth/classfile`) | R+W | License blocks code reuse |
| `java-remapper` | 0.1.0 | **GPL-3.0-or-later** | 2026-09-28 | **No** | Rewrites class/field/method names + descriptors in constant pool, leaves instructions untouched (`codeberg.org/DM-Earth/java-remapper`) | R+W | Compare to `ojbs-decomp/src/remap.rs`; GPL, ideas only |
| `asm-rs` | 0.2.1 | MIT OR Apache-2.0 | 2026-11-22 | **No** | **Deprecated, renamed to `asm-kit`** - CPU assembly, not Java ASM | n/a | Not applicable |
| `asm-kit` | 0.2.1 | MIT OR Apache-2.0 | 2026-11-22 | **No** | Pure-Rust multi-arch assembler (x86/x86-64/ARM/Thumb/AArch64/RISC-V); zero unsafe, `no_std` | n/a | Only if a native payload needs assembly |
| `jbuild` | 0.1.11 | Apache-2.0 | 2026-09-21 | **No** | Cargo-like Java build tool (deps, parallel builds, caching, Checkstyle) | n/a | Build ergonomics only |

### 2.1 Rust JVMTI binding crates (adjacent to the agent)

| Crate | Version | License | Used by us? | Notes |
|---|---|---|---|---|
| `jvmti-bindings` | 3.0.2 | MIT OR Apache-2.0 | **Yes** (`ojbs-agent`, `native-bench`) | Complete JNI+JVMTI, zero third-party deps, 156/156 JVMTI functions, 34 standard event payloads, classfile parser module, `export_agent!`. Repo https://github.com/JavaPerformance/jvmti - 36 compilable examples including a Minecraft-oriented template `[WEB]` |
| `jvmti2` | 0.0.2 | (crates.io record) | No | Safe bindings over `jvmti2-sys`, lifetime-tracked `Env`, RAII `JvmtiString`/`JvmtiArray`, `Capabilities` builder, `EventHandler` trait, `agent_onload!`/`agent_onattach!`/`agent_onunload!`, `jni-sys 0.4`; five example agents (tracing, class watcher, native spy, field guard, android recon) `[WEB]` https://github.com/jvtmi2-rs/jvmti2 |
| `jni-simple` | 0.4.0 | MIT OR Apache-2.0 | No | Simpler JNI+JVMTI wrapper, 92,282 downloads `[WEB]` |
| `jvmti` | 0.5.0 | Apache-2.0 | No | `robberphex/jvmti-rust`; README claims classfile read/parse and bytecode generation; last publish 2022, "far from complete" `[WEB]` |
| `jvmti-rs` | 0.17.0 | Apache-2.0 | No | Stale (2024-08) `[WEB]` |

**Missing names.** `jvm-hook-rs` - `no-data` (crates.io 404, no GitHub match). `bytecode-rs` - `no-data` (crates.io 404; GitHub search hit rate limit, three targeted searches found nothing).

---

## 3. Java-side references

### 3.1 ASM tree API (the shape our rule engine imitates)

`[WEB]` https://asm.ow2.io/javadoc/org/objectweb/asm/tree/package-summary.html (ASM 9.x javadoc). Classes, exactly as listed:

- `ClassNode`, `FieldNode`, `MethodNode`, `ParameterNode`, `RecordComponentNode`, `ModuleNode`/`ModuleExportNode`/`ModuleOpenNode`/`ModuleProvideNode`/`ModuleRequireNode`, `InnerClassNode`
- Instruction nodes: `InsnList` ("doubly linked list of `AbstractInsnNode`"), `AbstractInsnNode`, `InsnNode`, `IntInsnNode`, `VarInsnNode`, `TypeInsnNode`, `FieldInsnNode`, `MethodInsnNode`, `InvokeDynamicInsnNode`, `JumpInsnNode`, `LabelNode`, `LdcInsnNode`, `IincInsnNode`, `MultiANewArrayInsnNode`, `TableSwitchInsnNode`, `LookupSwitchInsnNode`
- Metadata: `FrameNode` (stack map frame), `LineNumberNode`, `LocalVariableNode`, `TryCatchBlockNode`, `AnnotationNode`, `TypeAnnotationNode`, `LocalVariableAnnotationNode`, `UnsupportedClassVersionException`

`[INFERRED]` Our `MethodPatcher` equivalents are: `InsnList` -> our instruction vector, `FrameNode` -> our StackMapTable entries, `TryCatchBlockNode` -> our exception table, `LabelNode` -> branch targets. Use this class list as a checklist when naming rule-engine concepts.

### 3.2 Mixin and MixinExtras (Lunar's hook vocabulary)

| Item | Version | Source | Semantics |
|---|---|---|---|
| Mixin | **0.8.7** (Lunar runtime; latest tag `releases/0.8.7`) | https://github.com/SpongePowered/Mixin | `@Inject`, `@Redirect`, `@Overwrite`, `@ModifyArg(s)`, `@ModifyConstant`, `@ModifyVariable`, `@At` with `shift`, `ordinal`, `CallbackInfo`, `CallbackInfoReturnable`, `LocalCapture`, `@Unique`, `@Accessor`, `@Invoker`, `@Mutable`, `@Final`, `@Share` |
| MixinExtras | **0.5.5** (tags 0.5.1-0.5.5) | https://github.com/LlamaLad7/MixinExtras | `@WrapOperation`, `@WrapWithCondition`, `@ModifyExpressionValue`, `@ModifyReturnValue`, `@Expression`, `@Local` |
| `@WrapOperation` | wiki | https://github.com/LlamaLad7/MixinExtras/wiki/WrapOperation | Accepts `INVOKE`, `FIELD`, `@Constant`, `NEW`, `MIXINEXTRAS:EXPRESSION`. Handler gets the targeted instruction's arguments plus an `Operation` representing it (optionally followed by the enclosing method's parameters), and returns the wrapped operation's type. **Chains** across multiple mods, unlike `@Redirect`. |
| `@ModifyExpressionValue` | wiki | https://github.com/LlamaLad7/MixinExtras/wiki/ModifyExpressionValue | Same injection points. Handler receives the expression's resultant value (optionally followed by enclosing parameters) and returns the adjusted value. **Chains**, unlike `@Redirect`/`@ModifyConstant`. |
| Expressions | wiki | https://github.com/LlamaLad7/MixinExtras/wiki/Expressions | `@Expression` sub-points used by both annotations |

`[INFERRED]` This is exactly the "wrap" primitive missing from `research/74` §4 item 2: our `redirect` matches the site's stack shape but cannot *call the original*; a wrap needs a generated helper that receives an operation handle and can invoke it.

---

## 4. Other JVMTI agents doing bytecode transforms

| Project | URL | Lang / license | What it does | Take for us |
|---|---|---|---|---|
| `acuarica/jnif` (Java Native Instrumentation Framework) | https://github.com/acuarica/jnif | C++11, MIT | Native bytecode rewriting: decode/analyze/edit/encode, `ClassFile cf(data,len)`, `computeSize()`, `write(newdata,newlen)`; includes **data-flow analysis for stack map generation** | The reference algorithm for recomputing StackMapTable after edits - our biggest gap (`research/59` §10.1 items 1,3) |
| `klirii/JBIL` | https://github.com/klirii/JBIL | C++, MIT | Lightweight classfile instrumentation for JVMTI retransform: constant-pool find/add, find methods, change method bytecode, dump class; `include/ClassFile.hpp`, `include/Bytecodes.hpp`; Windows x64 | Constant-pool mutation model for injected hook calls |
| `PLANETA9091/CRUSSTY` | https://github.com/PLANETA9091/CRUSSTY | Rust, MIT | JVMTI agent for Paper-family kernels: "hot-patch ClassFileLoadHook pipeline" + Rust modules; dirs `runtime/`, `modules/`, `cplug-abi/`, `cplug-sdk/`, `launcher/`, `book/`; Linux x86-64 | A live Rust ClassFileLoadHook transform pipeline, closest architecture to ours |
| `brqnko/jvm-class-dumper` `b_agent` | https://github.com/brqnko/jvm-class-dumper | Rust (agent) | `BAgentInjector` in `b_agent/src/injector.rs`: JVMTI capabilities, `retransform` loop, `bridge/` writes `.class` files, bundled `b_client` jar, `DllMain` spawns a thread for `process_attach` | Retransform-loop pattern + attaching to a running game for test iteration |
| `piolunson/mcjolt` | https://github.com/piolunson/mcjolt | Rust, license not read | CLI+GUI: inspect mod jar, Tiny v2 remap of constant pool (class names/descriptors, clone shared UTF8 entries so literals stay untouched), inject agent into running JVM via `jcmd <pid> JVMTI.agent_load` | Constant-pool remap edge case (shared UTF8) and `jcmd` attach workflow |
| `cretz/stackparam` | https://github.com/cretz/stackparam | Rust, MIT | JVMTI agent that reads method parameter metadata and rewrites stack-trace output; Rust JVMTI agent from 2017 | Historical Rust agent, not useful today |
| `rel-eng/rvmti` | https://github.com/rel-eng/rvmti | Rust, no license | "JVMTI agent in rust", 2020 | Low value; no license |
| OpenJDK demos (`java_crw_demo`, `heapTracker`, `minst`, `mtrace`, `waiters`, ...) | https://github.com/openjdk/jdk8u/tree/master/jdk/src/share/demo/jvmti | C/C++ | `java_crw_demo` is the canonical demo bytecode transformer used by hprof; `minst` instruments methods | Reference for `ClassFileLoadHook` wiring in C |
| `sachin-handiekar/jvmti-examples` ch06 | https://github.com/sachin-handiekar/jvmti-examples | C, MIT | `ch06_class_transform_agent` - class transformation and bytecode instrumentation | Teaching example |
| `parttimenerd/meta-agent` | https://github.com/parttimenerd/meta-agent | Java | Instruments agents (including native agents like async-profiler) to see how they transform bytecode | Debugging our own transform output |
| `ingokegel/jclasslib` | https://github.com/ingokegel/jclasslib | Kotlin, 3.0k stars | Bytecode editor/GUI: visualizes every classfile aspect | Eyeballing our transformed classes |

**Rust JVMTI projects summary:** `JavaPerformance/jvmti` (`jvmti-bindings`, ours), `jvmti2` (`jvtmi2-rs`), `CRUSSTY`, `mcjolt`, `stackparam`, `rvmti`, `jvm-class-dumper`. `jekyll` - `no-data`.

---

## 5. Official docs

| Doc | URL | What it defines |
|---|---|---|
| JVMTI spec (Java 21) | https://docs.oracle.com/en/java/javase/21/docs/specs/jvmti.html | `ClassFileLoadHook`, `RetransformClasses`, capabilities `can_retransform_classes`, `can_generate_all_class_hook_events`, phases, `SetEventNotificationMode` |
| JVMTI `ClassFileLoadHook` | same, anchor `#ClassFileLoadHook` | Hook fires before/after class bytes enter the VM; agent returns transformed bytes |
| JEP 484 Class-File API | https://openjdk.org/jeps/484 | Java-side standard classfile API (JDK 24+); **not usable on Java 8 runtime**, useful as a design reference |
| `java.lang.instrument.ClassFileTransformer` | https://docs.oracle.com/en/java/javase/25/docs/api/java.instrument/java/lang/instrument/ClassFileTransformer.html | Transformer contract, `canRetransform`, `transform(...)` |

---

## 6. Mapping to our transformer primitives (`research/59` §10, `research/74` §1)

| Our primitive / gap | External reference | What to take |
|---|---|---|
| `insert_before_frame` (existing-frame boundary only) | ASM `InsnList.insertBefore`, Mixin `@Inject` | An instruction-list model, not just frame boundaries |
| HEAD at offset 0 needs implicit initial frame | `jnif` data-flow stack map gen; `ristretto_classfile` `MaxStack`/`MaxLocals` | Emit the implicit frame, then recompute |
| `redirect` (invoke/field/new) | Mixin `@Redirect`; MixinExtras `@WrapOperation` | Add `wrap` mode: callback gets an operation handle that can invoke the original, and chains |
| `return` (ModifyReturnValue) | MixinExtras `@ModifyReturnValue` | Already mapped; keep descriptor derivation |
| `arg` (ModifyArg) | Mixin `@ModifyArg`/`@ModifyArgs` | Park + reload locals is the same design |
| `constant` (ModifyConstant) | Mixin `@ModifyConstant`; MixinExtras `@ModifyExpressionValue` | Expression-level modify = match an expression tree, not one insn |
| `overwrite` | Mixin `@Overwrite` | Faithful port needs the original body available to the callback |
| `member=interface` | Mixin `@Unique`, `@Accessor`, `@Invoker`, `@Mutable`/`@Final` | Accessor/invoker generation and access-flag edit primitives |
| `shift=AFTER` | Mixin `@At(shift = Shift.AFTER)` | Matcher option, not a new rule type |
| `cancellable` | `CallbackInfo` / `CallbackInfoReturnable` | Boolean return + forward branch (already noted in 74) |
| Local capture (`@Share`, `LocalRef`) | Mixin `LocalCapture` | Callback binding needs read/write locals, not only parameters |
| Scale caps (`MAX_RULES=64`, 16 transforms/class, 4 KiB/method) | `research/59` L1203 | Compiled per-class patch program instead of one rule per edit |

---

## 7. Ranked top-10 - what to take next

| # | Take | Why | Effort |
|---:|---|---|---|
| 1 | **`ristretto_classfile 0.36.0` as a verifier oracle** (dev-dependency or test-only) | `verify()` + `VerifyMode` + `MaxStack`/`MaxLocals` give an independent check on our emitter; a wrong StackMapTable crashes the JVM | S |
| 2 | **ASM `tree` class inventory as the rule-engine checklist** | Names the exact node kinds our matcher should speak (`MethodInsnNode`, `FrameNode`, `TryCatchBlockNode`, ...) | S |
| 3 | **`@WrapOperation`/`@ModifyExpressionValue` semantics** | The 423 + 201 unsupported Lunar hook uses (`research/74` §4) collapse into two new primitives: `wrap` and `modify-expression` | M |
| 4 | **`jnif`'s data-flow stack-map generation** | Solves the offset-0 implicit frame and any branch retarget after insert | L |
| 5 | **`java-bytecode 0.3.0` byte-exact roundtrip as a test corpus** | Parse -> write must equal input bytes; catches emitter drift across all 323 target classes | S |
| 6 | **`CRUSSTY` ClassFileLoadHook hot-patch layout** | A working Rust JVMTI transform pipeline on Minecraft; compare module dispatch and retransform handling | M |
| 7 | **`jvm-class-dumper` `BAgentInjector` retransform loop** | How to re-trigger `ClassFileLoadHook` on already-loaded classes during dev | S |
| 8 | **`jclass 0.1.7` edit API** | Fast throwaway prototypes of a rule edit before porting it into `transformer.rs` | S |
| 9 | **`noak` writer limits** | Documents what breaks in a naive writer (no stackmap gen, jump >65535, incomplete attributes) - a failure table for ours | S |
| 10 | **`jclasslib` GUI** | Visual diff of before/after class bytes while iterating on rules | S |

**Do not take:** `asm-rs`/`asm-kit` (CPU assembly, wrong ASM), `jbuild` (build tool), `java-classfile`/`java-remapper` code (GPL-3.0-or-later), the stale `jvmti`/`jvmti-rs` bindings. `jekyll`, `jvm-hook-rs`, `bytecode-rs` - `no-data`.
