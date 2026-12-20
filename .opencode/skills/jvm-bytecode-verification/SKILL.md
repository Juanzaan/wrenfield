---
name: jvm-bytecode-verification
description: Verify a JVM bytecode transform before shipping it. Use when editing class bytes with the ojbs transformer, debugging VerifyError or JVMTI_ERROR_FAILS_VERIFICATION, checking StackMapTable/LVT correctness, running the mixin dry-run harness, using ristretto_classfile as an oracle, or closing a claims ledger with ojbs-decomp verify.
---

# JVM bytecode verification

1.8.9 classes are class-file major 52. The verifier is type-checking: every branch target
and handler needs a correct `StackMapTable` frame. An edit that "looks fine" in `javap -c`
can still be rejected at load.

## The failure messages

| Message | Meaning |
|---|---|
| `java.lang.VerifyError: Expecting a stackmap frame at branch target N` | a branch target has no frame, or an offset shifted |
| `java.lang.VerifyError: Bad type on operand stack` | frame types disagree with the instructions |
| `JVMTI_ERROR_FAILS_VERIFICATION` (62) | the retransform path rejected the bytes; same root cause |
| `ClassFormatError` | structurally invalid (magic, constant pool, truncated attribute) |
| `UnsupportedClassVersionError` | wrong major version |
| `JVMTI_ERROR_UNSUPPORTED_REDEFINITION_SCHEMA_CHANGED` (64) | retransform tried to add/remove/change a field |
| `JVMTI_ERROR_UNSUPPORTED_REDEFINITION_METHOD_ADDED` (63) | retransform tried to add a method |

Do not "fix" verification with `-noverify`: deprecated in JDK 13, removed in JDK 27.

## Version and redefinition limits

- Class file versions: 52 (Java 8), 61 (17), 65 (21); 1.8.9 is 52. Type checking applies to
  version 50+ and only version 50 may fall back to type inference - 52/61/65 get no second
  chance. Preserve the version and `minor_version` (65535 marks a preview class).
- Retransform may change method bodies, the constant pool and attributes only. It must not
  add, remove or rename fields/methods, change signatures/modifiers/inheritance, or change
  `NestHost`, `NestMembers`, `Record`, `PermittedSubclasses`. Violations are JVMTI errors
  63-72; 79 is an unmodifiable class (primitive, array, hidden, implementation-defined).
  Error 72 arrived with nestmates in JDK 11 - it does not exist in the Java 8 header.
- Retransformation does not run `<clinit>` (static values survive), active frames keep the old
  method version, breakpoints in the class are cleared, and HotSpot verifies the new bytes
  before installing them (`JVMTI_ERROR_FAILS_VERIFICATION`, 62).
- For a helper that must load on Java 8, keep Java 9+ types out of every class Java 8 loads:
  the failure is `NoClassDefFoundError` at class load, not at the call site.

## Our pipeline

| Path | Role |
|---|---|
| `crates/ojbs-agent/src/transformer.rs` | rule registry and `MethodPatcher`; re-parses and structurally verifies the patched class before returning; a rule error keeps the original bytes |
| `crates/ojbs-decomp/src/{classfile,bytecode,emit_classfile}.rs` | our parser, decoder, emitter |
| `crates/ojbs-agent/src/dryrun.rs` | offline mixin harness: `dryrun_rules(jar, rules) -> DryRunReport` |
| `crates/ojbs-agent/patches/lunar-v1_8.rules` | the armed rule set |

Caps in `transformer.rs`: `MAX_RULES=64`, `MAX_CLASS_BYTES=64 MiB`, `MAX_OUT_BYTES=64 MiB`,
`MAX_TRANSFORMS_PER_CLASS=16`, `MAX_PATCHES_PER_METHOD=32`, `MAX_INSERT_BYTES=4096`,
`MAX_INSN_SCAN=65535`. Never lower a cap to make a rule fit.

Two parsers exist: `ojbs_decomp::classfile` (what the transformer uses - resolves constant-pool
indices to names, decodes bytecode, capped at 64 MiB and Java 21 major 65) and
`jvmti_bindings::classfile` (a bounded read-only parser for inspection: defaults 256 MiB input,
256 MiB cumulative allocation, annotation nesting 256, attribute nesting 64; accepts newer class
files and preserves unknown attributes). Do not swap the inspector in for bytecode editing.

Dry-run statuses: `OK`, `POINT-NOT-MATCHED`, `CALLBACK-MISMATCH`, `LOCAL-RANGE-SPLIT`,
`STACK-SHAPE-INVALID`, `CLASS-MISSING`, `METHOD-MISSING`, `RULE-REJECTED`. There is no CLI
for it - run `cargo test -p ojbs-agent --offline dryrun` or add a test that calls
`dryrun_rules`.

## Structural limits (JVMS 4)

| Limit | Value |
|---|---|
| `code_length` | > 0 and < 65,536 |
| `max_stack`, `max_locals` | u2, at most 65,535 each |
| Method parameters | <= 255 total (long/double count 2, `this` counts) |
| Array dimensions | <= 255 |
| Constant pool entries | <= 65,535 |
| Fields / methods / interfaces | <= 65,535 each |

A method that grows past 65,536 bytes during instrumentation must be split or rejected; a jump
that no longer fits `s2` must become `goto_w` or an inverted branch.

Verification types: `top`; `oneWord` (int, float, reference); `twoWord` (long, double);
`reference` (null, uninitializedThis, uninitialized(Offset), class types). `int` stands for
boolean/byte/char/short. Only `invokespecial <init>` initialises an uninitialized value - every
alias becomes the class type at once. `uninitializedThis` must not escape before `super()`.
`athrow` needs a Throwable and a handler's `catch_type` must be a Throwable subclass.

## Verify in four layers

1. **Structural** - the patched class parses, and every claim in the ledger holds:
   `ojbs-decomp verify <jar|dir> claims.json [--json]`. Exit non-zero on a `FAIL`; `UNKNOWN`
   is not a pass.
2. **Independent frame oracle** - `ristretto_classfile 0.36.0` (Apache-2.0 OR MIT) is the only
   pure-Rust classfile crate that writes *and* verifies: `ClassFile::from_bytes`,
   `verify()` with a `VerifyMode`, and the `MaxStack`/`MaxLocals` traits. Add it as a
   dev-dependency in a test, never to the agent DLL.
3. **Byte-exact roundtrip** - `java-bytecode 0.3.0` raw parse/write (or our emitter) must
   reproduce input bytes for every untouched class. A corpus of all 323 target classes beats
   one sample.
4. **Runtime** - load in the exact JVM (Java 8 `jre-legacy` for the game, Zulu 17 for the
   Lunar menu/HUD path) and watch `latest.log` for `VerifyError`/error 62.

`java\ojbs-helper\build.ps1` compiles the helper with `javac --release 8` and asserts every
`out/*.class` is major 52 (6 classes: `OjbsHelper`, `OjbsScreen`, `OjbsWorld`,
`ojbs.Hooks`, `ojbs.ingame.Boot`, `Boot$ByteLoader`). A helper class that also loads on
Java 17 in the Lunar menu/HUD path is still major 52 and may not use Java 9+ API - the
version is the contract, not the runtime it happens to run on.

## Frame rules that bite

- `offset_delta` is relative to the previous frame: one insertion shifts every later delta.
- A new branch target needs a new full frame.
- Constructors: `uninitializedThis` must be right around the `super()` call.
- Legacy `JSR`/`RET` breaks frame computation - expand it first.
- `COMPUTE_MAXS` alone does not recompute frames; `COMPUTE_FRAMES` needs a hierarchy-aware
  `getCommonSuperClass` (override it with the game loader or a hierarchy map).
- Prefer frame-preserving edits: same-length, same-stack-effect replacement, identical
  descriptor redirect, or straight-line stack-neutral insertion at an existing frame
  boundary. `insert_before_frame` refuses offset 0 unless a frame exists there.
- Recompute `max_stack`/`max_locals` after every insertion.

## LVT and debug info

`javac` default is `-g:source,lines`: `SourceFile` + `LineNumberTable`, **no**
`LocalVariableTable`. `-g` adds vars; `-parameters` is separate and adds `MethodParameters`.
JVMTI `GetLocalVariableTable` returns 101 (`ABSENT_INFORMATION`) without the LVT. A stale
LVT range after an edit is `LOCAL-RANGE-SPLIT`: ranges must follow the edit. Never depend on
the LVT at runtime - use the method descriptor and `GetArgumentsSize`.

Inspect attributes with `javap -v -p` or `ojbs-decomp dump <jar> <class>`; a decompiler
hides exactly the detail an edit needs.

## Checklist before shipping a rule

- Original jar kept; class count in/out equal.
- One rule changed one thing; every other class byte-identical.
- Helper sources changed -> `java\ojbs-helper\build.ps1` run, all 6 classes major 52.
- `javap -v -p` on the patched class shows the expected frame at each branch target.
- All dry-run statuses are `OK` for the target jar.
- `verify` ledger passes; caps unchanged.
- Tested on the exact JVM, with the exact OptiFine/vanilla jar the game loads.
