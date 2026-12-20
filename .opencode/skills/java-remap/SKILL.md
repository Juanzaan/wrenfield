---
name: java-remap
description: Rename classes, fields and methods in Java jars using obfuscation mappings. Use when deobfuscating Minecraft clients or any Java artifact and you have SRG/TSRG/Tiny/Enigma/Lorenz mappings. Covers mapping formats, SpecialSource, Tiny Remapper, Lorenz/Atlas/Mercury, solstice, and how to verify a remap.
---

# Java remap

Remapping turns `bfk.a(IFJ)V` into `net/minecraft/client/renderer/EntityRenderer.renderWorldPass(IFJ)V`.
Do it before decompiling when you have mappings; do it after when you only need a few classes.

## Mapping formats

| Format | Shape | Where from |
|---|---|---|
| SRG | `CL: a net/minecraft/client/Minecraft`, `FD: b/c net/...`, `MD: d/e (I)V net/...` | MCP `joined.srg` |
| TSRG | header `tsrg2 left right`, tab-indented member blocks | Mojang proguard converted, MCPConfig |
| Tiny v1/v2 | tab-separated `obf named` columns with a header naming namespaces | Fabric yarn/intermediary, Quilt |
| Enigma | Tiny with mapping metadata comments, edited by hand | Fabric Enigma editor |
| Lorenz | Lunar's in-memory mapping model (fields/methods/params per class) | `LunarClient/Lorenz`, community sets |
| KIN | Lunar's binary rename table: `0x05E8F046` magic, class records with nested inners, field/method rows with full JVM descriptors | `lunar-platform-mappings-v1_8.jar` (309 payloads) |

Namespace pairs you will meet for 1.8.9: `obf -> srg -> mcp` (MCP), `obf -> intermediary -> yarn -> named`
(Fabric-era), `obf -> mojang` (modern, proguard), `obf -> named` (Lunar via Lorenz/solstice).

One feature has up to four internal spellings (`research/104`): lang id `HYPIXEL_BEDWARS`,
Apollo module id `hypixel-bedwars`, class `ModHypixelBedwars`, game-data key `BEDWARS`. A remap
only touches classes and members - a string key like `BEDWARS` is not renamed, so a grep for
one spelling after remapping is a false negative. Search all four.

## Route 0 - our Rust remapper (preferred)

`ojbs-decomp` remaps jars and class directories natively, reads Lunar's `.kin` directly and
needs no JVM:

```powershell
cargo run -p ojbs-decomp -- remap "$env:TEMP\lunar.jar" <mappings.kin> --out "$env:TEMP\lunar-remapped.jar"
cargo run -p ojbs-decomp -- remap "$env:TEMP\lunar-classes" <mappings.kin> --out "$env:TEMP\lunar-renamed" --format tsrg

# inspect / convert a mapping set
cargo run -p ojbs-decomp -- mappings <mappings.kin> --format tsrg --out "$env:TEMP\lunar.tsrg"
cargo run -p ojbs-decomp -- export "$env:TEMP\lunar.jar" --format tiny --out "$env:TEMP\lunar.tiny"
```

- `.kin` magic is `0x05E8F046` (99,151,942), version 1; a binary payload is detected by its
  magic even when a text format was named on the command line.
- Clash policy: exact member entries are first-wins; a member name whose global
  (owner-independent) target disagrees across owners is dropped as ambiguous rather than
  guessed. Every clash is recorded and the `remap`/`mappings` summary prints the count.
- Verified on the 1.8 runtime mapping payload: 2,092 classes and 45,442 methods parse and
  remap; a class that needs no edit is returned byte for byte.
- `remap` reports `classes renamed`, `fields/methods renamed`, `skipped` and `collisions` -
  read the collisions line, a non-zero count means two targets wanted one name.

Fallbacks below only when a mapping format or a hierarchy quirk our tool does not cover.

### Route 0b - `srcmap` on a decompiled source tree

When the input is source, not a jar, `srcmap` rewrites class/package paths and identifiers:

```powershell
cargo run -p ojbs-decomp -- srcmap "$env:TEMP\lunar-full-src" `
    "$env:TEMP\naming-run\current-generation.tsrg" `
    --out "$env:TEMP\lunar-full-src-named" --report "$env:TEMP\naming-run\current-report.json"
```

Always `--dry-run` a new mapping first and read the report. Lunar regenerates names every
build, so mapping sets from another build share **0** class keys with the current corpus - a
vanilla `.kin` on the 2.23.41 tree renamed 0 classes but rewrote 15,923 identifier occurrences.
Zero class overlap is the signal to stop, not to force. Merge policy: keep a class only when
all rows agree, and drop a target claimed by more than one obf class (`research/126`).

## Cross-build name transfer (research/130)

When the mapping set is for another build, transfer it structurally instead of forcing keys.
The method that worked (Reversal 2.22.35 names onto the 2.23.41 corpus; `transfer.py`,
`validate.py`, `sample_check.py` are scratch scripts under `%TEMP%\swarm\transfer`, not in the
repo):

1. **Fingerprint** each class: string literals (comments and char literals excluded), member
   descriptor multiset (types normalised to leaf names, lowercase obfuscated leaves collapsed),
   hierarchy shape, referenced-name shape, and 5-gram token shingles in exact and shape
   normalisations. Cap files at 64 MiB / 40,000 classes and shingle sets at 4,096.
2. **Identity anchors** first: pair classes at the same relative path. Flag anchors scoring
   below 0.30 as weak rather than trusting them silently.
3. **Greedy structural matching** over the rest via inverted indexes; score =
   `0.28*member + 0.24*string + 0.14*hierarchy + 0.10*refs + 0.24*shingles`. Accept only a
   mutual best with score >= 0.55 and a >= 0.02 margin over the second-best free candidate.
4. **Propagate** package-correspondence votes and matched-parent evidence for up to 4 rounds.
5. **Emit only real renames**: a readable target leaf is a full rename; an obfuscated leaf is
   package context only when its package has >= 2 readable siblings and score >= 0.70.

Measured on 12,238 vs 12,238 classes: 10,787 identity pairs, 1,268 structural pairs, 98.50%
coverage, 806 `.kin` entries (523 full renames + 283 package context). Skeleton ground truth
(1,362 unique pairs): precision 1.000, recall 0.910, zero wrong. A 200-entry stratified `srcmap`
sample: 200/200 correct paths, 0 collisions, 0 ambiguous members, no new javac parse errors.

Rules: a mapping is a hypothesis - validate it with a skeleton ground truth and a `srcmap`
sample before trusting it; refuse ambiguous pairs by margin rather than guessing; member-name
transfer needs per-class member pairing and was not attempted in that `.kin`; the current
build's own `.kin` is extra anchor evidence; bytecode fingerprints separate one-to-three-member
bridge shells better than source tokens.

## Route A - SpecialSource (SRG/TSRG)

```powershell
& .opencode\skills\java-remap\scripts\remap.ps1 -Jar "$env:TEMP\lunar.jar" -Mappings research\mcp\1.8.9\joined.srg -Out "$env:TEMP\lunar-srg.jar" -Format srg
```

SpecialSource resolution: `--srg-in <file>` for SRG, `--srg-in <file.tsrg>` auto-detects TSRG.

## Route B - Tiny Remapper (Tiny)

```powershell
& .opencode\skills\java-remap\scripts\remap.ps1 -Jar in.jar -Mappings mappings.tiny -Out out.jar -Format tiny -From obf -To named
```

Tiny Remapper is the fastest JVM-side fallback and handles hierarchy-aware member renaming
correctly; use it when the Rust remapper cannot express the mapping set.

## Route C - Lorenz + Atlas (Lunar-native)

Atlas is Lunar's binary transformation framework; Lorenz is its mapping model. From the
Atlas README:

```java
try (Atlas atlas = new Atlas()) {
    atlas.install(ctx -> new JarEntryRemappingTransformer(new LorenzRemapper(mappings)));
    atlas.run(Paths.get("lunar.jar"), Paths.get("lunar-remapped.jar"));
}
```

Build Atlas/Lorenz with Gradle from their repos (`LunarClient/Atlas`, `LunarClient/Lorenz`, both MIT).
Mapping sets: `uranometrical/solstice` (CC0 Lunar mappings), or build our own with Enigma from
`research/19-lunar-platform-mappings.md`'s `.kin` tables (obf -> SRG -> MCP pairs are already in the Lunar install).

## Route D - Mercury (source-level)

Mercury (EPL-2.0) remaps source trees via Eclipse JDT. Only worth it if you need source-level
renames after decompiling; never paste its code into our crates.

## Verifying a remap

1. Count classes in and out: `jar tf in.jar | Measure` vs out - a remapper that silently drops entries is worse than none.
2. Spot-check the classes you care about: `javap -p -cp out.jar net.minecraft.client.renderer.EntityRenderer` must list expected members.
3. Re-grep for leftover obfuscated package names (`com/moonsworth/lunar/client/[a-z]{14}`).
4. Decompile one known class and compare behavior to the pre-remap bytecode.
5. Write the expected renames into a claims ledger and run
   `cargo run -p ojbs-decomp -- verify <out.jar> claims.json` - a rename you cannot verify is a rename you cannot claim.

## Pitfalls

- Mixing mapping namespaces (MCP names vs SRG ids) produces garbage without an error.
- Inner classes and synthetic members are often missing from community maps; expect holes.
- Remapping changes stack traces and mixin targets: keep the original jar around.
- Never remap the Lunar install itself; work on a copy in `%TEMP%`.
- Shared UTF-8 constants: two members can point at one constant-pool string. A remapper that
  rewrites the entry in place renames the other member (or a literal) too. Clone the UTF8 entry
  before retargeting (the `mcjolt` approach in `research/106`).
- Read the summary: `remap` prints classes/members renamed, skipped and collisions. Non-zero
  collisions means two targets wanted one name - resolve the mapping, do not ignore it.
- A remapped jar is not a verified jar: remapping can produce duplicate members or broken
  descriptors that only a `verify`/load pass catches.
