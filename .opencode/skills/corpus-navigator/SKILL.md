---
name: corpus-navigator
description: Navigate the named Lunar corpus - lunar-full-src, lunar-full-src-named-v2, lunar-index-v2.bin, the ojbs-decomp index/search/verify/remap/diff/graph/decompile commands, mapping transfer .kin, and the claims-ledger workflow. Use when finding a Lunar class in 12k+ obfuscated files, rebuilding an index, applying mappings, or verifying a constant before shipping.
---

# Corpus navigator (Lunar decompiled tree)

Lunar's installed `lunar.jar` decompiles to 12,238 `.java` files (19,465
classes, 68,559,465 B). Build `2.23.41-2651`, `gitHash 76adddb`. The tree is
Lunar-derived: keep it in `%TEMP%`, never the repo.

## Corpora on this machine

| Corpus | Path | What it is |
|---|---|---|
| Obfuscated decompile | `%TEMP%\lunar-full-src` | 12,238 `.java` + `_javap` fallbacks; package dirs preserved, class names per-build random |
| Named v1 | `%TEMP%\lunar-full-src-named` | `srcmap` with 610 class rows: 1,451 files renamed, 0 collisions |
| Named v2 | `%TEMP%\lunar-full-src-named-v2` | 2.23.41 names transferred from 2.22.35 `.kin`: 1,415 files renamed, 31,431 identifiers, 0 collisions |
| Named v3 | `%TEMP%\lunar-full-src-named-v3` | v2 plus 312 member rows (`combined-v2.tsrg`): 33,854 identifiers |
| Search index | `%TEMP%\lunar-index-v2.bin` | 12,238 classes, 13,365,643 B, built over v2 |
| Mapping input | `%TEMP%\swarm\transfer\lunar-2.23.41.kin` | 806 class entries (523 full renames + 283 package-context) |

`lunar-full-src` includes `com/moonsworth` (Lunar, 5,393 files),
`com/lunarclient` (Apollo, 2,855) and shaded third-party libs. `net/minecraft`
is absent - Minecraft itself is not in `lunar.jar`.

## Build and invoke

`crates/ojbs-decomp` is the tool. The **release binary is stale** (no
`srcmap`): build and use the debug one.

```powershell
cargo build -p ojbs-decomp --offline
target\debug\ojbs-decomp.exe <command> ...
```

Commands (full usage in `crates/ojbs-decomp/src/main.rs`):

| Command | Use |
|---|---|
| `list <jar> [--filter S] [--limit N]`, `stat <jar>` | inventory and package counts |
| `dump <jar> <class> [--no-insns]` | disassemble one class |
| `json <jar> [--insns] [-o FILE]`, `gen <jar> --out DIR` | structured exports |
| `graph --dir DIR [--focus CLASS --hops N] [--query KIND --name NAME] [--dot\|--svg] [--json]` | dependency graph over a source tree |
| `diff <a.jar\|dir> <b.jar\|dir> [--only added\|removed\|changed] [--methods] [--filter S] [--json]` | jar/tree diff |
| `decompile <class\|jar\|dir> --out DIR [--vineflower JAR] [--java PATH] [--keep-names] [--max-classes N]` | drive Vineflower |
| `mappings <mappings.kin> [--format tsrg\|tiny\|tiny1\|srg] [--out FILE]` | render a mapping set |
| `remap <jar\|dir> <mappings.kin> --out <path> [--format ...]` | rename a jar or tree |
| `srcmap <src-dir> <mappings> --out <dir> [--report report.json] [--dry-run]` | apply class mappings to source (dry-run first, always) |
| `export <jar> [--entry NAME] [--format ...]` | mappings implied by a jar |
| `index [<src-dir>] [--out FILE] [--rebuild]` | build the search index |
| `search --index FILE [--class REGEX] [--string S]... [--member NAME] [--ref CLASS] [--limit N] [--json]` | fast corpus query |
| `search <jar\|dir> [--string S]... [--class REGEX] [--member NAME] [--descriptor SUBSTR] [--method-body REGEX]` | direct scan |
| `verify <jar\|dir> <claims.json> [--json] [--limit N]` | machine-check a claims ledger; non-zero exit on FAIL |

## Mapping transfer (.kin)

Lunar regenerates obfuscation every build, so no shipped mapping shares a class
key with a fresh corpus. Cross-build transfer is structural matching (Reversal
2.22.35 names onto 2.23.41), emitted as a `.kin`; `srcmap` applies it. The
platform `.kin` payloads under `lunar-platform-mappings-v1_8.jar` are
Minecraft-side and overlap the corpus 0 - applying one renames 0 classes but
rewrites ~15,923 ordinary identifiers. Zero class overlap means stop.

Merge policy: normalise the obf side to a full corpus path (exact, then unique
suffix), strip `main/java`/`reference/java` from the named side, keep a class
only when all rows agree, drop targets claimed by more than one obf class.

## Claims ledger workflow

A claim that ships (doc, constant, code assertion) goes in a JSON ledger and is
verified against the artifact:

```json
{"claims": [
  {"id": "C1", "kind": "class",  "owner": "com.moonsworth.lunar.client.ui.hud.HudElementBase"},
  {"id": "C2", "kind": "method", "owner": "...", "name": "setScale", "desc": "(F)V"},
  {"id": "C3", "kind": "string", "owner": "...", "value": "lunar:apollo"}
]}
```

Kinds: `class`, `method`, `field`, `string`, `constant`, `extends`, `implements`.
Optional per-claim `jar` overrides the artifact. `verify` prints PASS/FAIL/
UNKNOWN per id and exits non-zero on any FAIL. Run it before shipping a claims
doc; a FAIL means the claim is wrong, not the tool.

## Rules

- Read-only on the install; outputs in `%TEMP%`.
- Directory names in a named corpus are not package names - `srcmap` moves
  siblings with a mapped package. Trust the `package` declaration.
- The Reversal tree is 2.22.35: algorithms transfer, exact names do not.
- Name collisions are real: `ModManager` and `KeyBindManager` return 0 hits
  because the transfer did not pair their obfuscated owners.
- Quote the build stamp with any count; class counts move per release.
