---
name: java-string-deobf
description: Defeat Java string encryption, number obfuscation and control-flow obfuscation. Use when decompiled code is full of decryptor calls or garbage constants. Covers detection, transformer frameworks (java-deobfuscator, Recaf, Threadtear), per-obfuscator transformer names, and runtime dumping in a throwaway VM.
---

# Java string / control-flow deobf

Identifier mangling is harmless; encrypted constants are what make code unreadable.
Patterns: `String s = a.b(new int[]{3,7,11})`, giant `switch` state machines, calls to
`Class.forName(...).getDeclaredMethod(...).invoke(...)`.

## Detect first

- `java -jar deobfuscator.jar --detect input.jar` (java-deobfuscator detect mode)
- Recaf: open the jar, look for a class whose only job is `String decrypt(int)`, or a
  static `String[]` table.
- Grep the strings index (`lunar-deobf/scripts/strings-index.ps1`) for `decrypt`, `decode`,
  `Base64`, `xor`, `javax.crypto`.

## Lunar 1.8.9 note

Lunar's obfuscation in the 1.8.9 multiver build is **identifier-based** - random package and
class names, no encrypted string constants observed. If a strings index shows no decryptor
calls, skip this skill and go straight to `lunar-deobf` + `java-decompile`.

Our own transformer has a string-constant rewrite unit: `StringConstantRule` in
`crates/ojbs-agent/src/transformer.rs`, configured as `string:<from>=><to>`. It edits only
`String` constants (reuses an existing Utf8, rewrites in place when safe, otherwise appends
and retargets), never descriptors, branches or frames, and re-parses the class before
returning. Use it for known plaintext swaps on a live jar, not for decrypting unknown
strings.

## Transformer frameworks

| Tool | License | What it gives you |
|---|---|---|
| [java-deobfuscator](https://github.com/java-deobfuscator/deobfuscator) | Apache-2.0 | CLI transformers per obfuscator: `stringer.StringEncryptionTransformer`, `zelix.StringEncryptionTransformer`, `allatori.StringEncryptionTransformer`, `dasho.StringEncryptionTransformer`, `stringfog.StringEncryptionTransformer`, `skidfuscator.StringEncryptionTransformer`, plus number/reflection/flow removers. |
| [Recaf](https://github.com/Col-E/Recaf) | MIT | GUI transformers (Config > Deobfuscation): string encryption, number obfuscation, control-flow, useless code removal. Good for one class or a spot fix. |
| [Threadtear](https://github.com/loerting/threadtear) | GPL-3.0 | Multi-purpose: ZKM/SB/Paramorphism string encryption, anti-debug, reflection, invokedynamic. |
| [deobf-tools](https://github.com/yxzeroo/deobf-tools) | check repo | Forked Vineflower with `-dbf=1` deobfuscation fixes. |
| [jddlab](https://github.com/Stanislav-Povolotsky/jddlab) | MIT | Dockerized toolset + technique notes. |

Run the transformer matching the obfuscator you detected. If detection is ambiguous, try
stringer first - it is the most common.

## Script

```powershell
& .opencode\skills\java-string-deobf\scripts\deobf.ps1 -InJar in.jar -OutJar clean.jar -DeobfJar "$env:TEMP\lunar-tools\deobfuscator.jar" -Transformer com.javadeobfuscator.deobfuscator.transformers.stringer.StringEncryptionTransformer
# detect only:
& .opencode\skills\java-string-deobf\scripts\deobf.ps1 -InJar in.jar -Detect -DeobfJar ...
```

The java-deobfuscator jar is built from its repo (Gradle `shadowJar`); there is no stable
Maven artifact, so pass the built jar with `-DeobfJar`.

## When no transformer fits

1. Identify the decryptor: static method taking `int`/`String`/`byte[]` and returning `String`.
2. Either write a small transformer in the java-deobfuscator framework (Apache-2.0, fine to use),
   or dump at runtime:
   - run the jar in a throwaway Windows VM with no network, a debug agent (`-agentlib:jdwp`)
     or a Java agent that rewrites `LDC` results after decryption,
   - never on the host, never with credentials.
3. Recaf lets you patch the decryptor's bytecode by hand for a handful of constants.

## Control flow

- java-deobfuscator `flow`/`uselesscode` transformers, Recaf's control-flow transformer.
- If output is still a state machine, read the `switch` as a jump table: map each state to
  the block it jumps to, then linearize by following the default path.

## Pitfalls

- Transformers can break a jar silently: always keep the original and diff class counts.
- Some decryptors need the class's static initializer to run; the java-deobfuscator framework
  handles that in its own sandbox, do not replicate it by executing the jar yourself.
- Re-decompile after every transformer run; a "clean" jar still needs a human read.
- Constant-pool edits share UTF8 entries: clone before retargeting or a literal changes too.
  Our `StringConstantRule` only rewrites `String` constants and re-parses the class; keep it
  that narrow.
- A transformer that changes frames, branches or descriptors is a bytecode edit - verify it
  (see `jvm-bytecode-verification`), never just diff the class count.
- GPL transformer sources (`java-classfile`, `java-remapper`, Threadtear) are read-only
  references; do not copy their code into our crates.
