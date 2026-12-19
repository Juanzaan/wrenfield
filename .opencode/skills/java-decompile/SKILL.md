---
name: java-decompile
description: Decompile Java class files or jars into readable source. Use for obfuscated Minecraft/Lunar classes, scratch harnesses, or any Java artifact that needs reading. Covers Vineflower/CFR/Procyon, flags that matter for obfuscated bytecode, batch strategy and online services to crib technique from.
---

# Java decompile

Decompilers do not execute code: they read class files and print Java. Still, never run
an untrusted jar's `main`; only feed its bytes to a decompiler.

## Tool matrix

| Tool | License | Notes |
|---|---|---|
| [Vineflower](https://github.com/Vineflower/vineflower) | Apache-2.0 | Best default. Maven `org/vineflower/vineflower`. `-dgs=1` generics, `-jrt=1`, `-hes=1` hide empty super, `-dbf=1` only in forks (deobf fixes). |
| [CFR](https://www.benf.org/other/cfr/) | MIT | Single jar, very tolerant of weird bytecode. `--comments false`. |
| [Procyon](https://github.com/mstrobel/procyon) | Apache-2.0 | Second fallback, good with lambdas. |
| [Recaf](https://github.com/Col-E/Recaf) | MIT | GUI with an embedded decompiler, bytecode editing and class search. |
| [jddlab](https://github.com/Stanislav-Povolotsky/jddlab) | MIT | Docker lab bundling FernFlower/Vineflower/CFR/Procyon and a deobf skill worth reading for technique. |
| REidf (online) | service | Online Java deobfuscator/analysis suite; useful for a second opinion on a hard class, but never paste private code into a web service. |

## Batch strategy

Whole-jar decompiles produce hundreds of MB of noise. Work in batches:

1. Extract classes (`lunar-deobf/scripts/extract.ps1`).
2. Find the hit classes by string constant (`lunar-deobf`).
3. Copy hits into a flat work dir preserving paths.
4. Decompile that dir.
5. Read the `.java`, cross-check numeric constants with `javap -c`.

### Whole-jar runs (the Lunar corpus, `research/123`)

- Vineflower on JDK 21, `-dgs=1`, `-Xmx2g` per worker; 39 batches of at most 500 classes in
  package-path order, 3 workers.
- Cut batches only between outer-class groups: Vineflower folds `Foo$1.class` into `Foo.java`,
  so splitting them makes two workers clobber one file.
- Stage with hard links under a short root (`%TEMP%\lb\bNNN\c`). The longest entry path was 198
  chars; a deeper staging root crosses MAX_PATH 260 and hard-link creation fails.
- Output `%TEMP%\lunar-full-src`: 12,238 `.java` from 19,465 classes. 14 classes had
  method-level failures with `javap -p -c` fallbacks in `_javap\`; only one failed whole.
- Read `%TEMP%\lb\bNNN\{out,err}.log` when a class is missing - a silent partial batch is the
  usual cause.

## Local tools

- Vineflower is already downloaded: `%TEMP%\lunar-tools\vineflower.jar` (1.11.1 is what the
  recent Lunar extracts used).
- JDK 21: `C:\Users\jpzan\tools\jdk-21.0.12.1+1\bin\java.exe` (pass it with `-Java` when the
  script cannot find a JVM).
- `ojbs-decomp` is pure Rust: `list`, `stat`, `dump`, `json`, `verify`, `graph`, `search` and
  `diff` parse class files with no JVM at all. Reach for it first when you only need
  signatures, constants or a dependency graph:
  `cargo run -p ojbs-decomp -- search <jar|dir> --string cosmetics/models --limit 20`.
- For attributes (`StackMapTable`, `LocalVariableTable`, line numbers) use
  `javap -v -p`; a decompiler hides exactly the details a bytecode edit needs.

## Script

```powershell
& .opencode\skills\java-decompile\scripts\decompile.ps1 -Input "$env:TEMP\lunar-hits" -Out "$env:TEMP\lunar-src"
# -Tool vineflower|cfr|procyon  -Java <java.exe>
```

Or drive the local Vineflower through our own CLI:

```powershell
cargo run -p ojbs-decomp -- decompile "$env:TEMP\lunar-hits" --out "$env:TEMP\lunar-src" `
    --vineflower "$env:TEMP\lunar-tools\vineflower.jar" `
    --java "C:\Users\jpzan\tools\jdk-21.0.12.1+1\bin\java.exe"
# useful limits: --keep-names --no-comments --max-classes N
```

The script downloads the chosen decompiler into `%TEMP%\lunar-tools` once, then runs it.

## Reading obfuscated output

- Names are random: follow behavior, not names. Start at `main`, public entry points, or the class you found by string.
- Constant numbers are the payload: `0.0625` = 1/16, `16.0` = Bedrock block scale, `1e-5`/`5e-4` = solver tolerances.
- Decompilers sometimes produce invalid Java for hostile bytecode. If Vineflower fails, try CFR, then Procyon; if all fail, read `javap -c`.
- If output is full of string-decryptor calls, go to `java-string-deobf`.
- Two decompilers disagreeing is a finding: cross-check the class shape with `javap` before trusting either.
- Decompiled code is evidence, not truth: cite class + method, and verify a constant in the constant pool.

## Reference tooling (from `research/106`)

- `ristretto_classfile 0.36.0` (Apache-2.0 OR MIT) is the only pure-Rust classfile crate that
  both writes and **verifies** - use it as a test oracle, not a runtime dependency.
- `java-bytecode 0.3.0` does byte-exact raw round trips - a good emitter regression corpus.
- `noak 0.7.0` documents what a naive writer gets wrong (no automatic stack-map generation).
- ASM `tree` node names (`MethodInsnNode`, `FrameNode`, `TryCatchBlockNode`, ...) are the
  checklist vocabulary for our own rule engine.
- `java-classfile` and `java-remapper` are GPL-3.0-or-later: read ideas, never copy code.
