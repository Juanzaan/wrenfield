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
| Named v3 | `%TEMP%\lunar-full-src-named-v3` | installed evidence + `.kin` + SLAP bridge rows (`merged-v3.tsrg`): 1,475 files renamed, 34,283 identifiers, 0 collisions. The older member-transfer output is `...-named-v3-members-backup` |
| Search index | `%TEMP%\lunar-index-v2.bin` | 12,238 classes, 13,365,643 B, built over v2 |
| Search index v3 | `%TEMP%\lunar-index-v3.bin` | 12,238 classes, 13,380,313 B, built over v3 |
| Mapping input | `%TEMP%\swarm\transfer\lunar-2.23.41.kin` | 806 class entries (523 full renames + 283 package-context) |

`lunar-full-src` includes `com/moonsworth` (Lunar, 5,393 files),
`com/lunarclient` (Apollo, 2,855) and shaded third-party libs. `net/minecraft`
is absent - Minecraft itself is not in `lunar.jar`.

## Build and invoke

`crates/ojbs-decomp` is the tool. There is **no release binary on this machine**
(`target\release\ojbs-decomp.exe` is absent): build and use the debug one, and
rebuild after pulling - the debug binary lags new commands
(`cargo build -p ojbs-decomp --offline`).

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
| `calls <jar\|dir> --query callers\|callees\|path\|hot\|unused [ARGS] [--json] [--limit N]` | member-level call graph queries |
| `diff <a.jar\|dir> <b.jar\|dir> [--only added\|removed\|changed] [--methods] [--filter S] [--json]` | jar/tree diff |
| `decompile <class\|jar\|dir> --out DIR [--vineflower JAR] [--java PATH] [--keep-names] [--max-classes N]` | drive Vineflower |
| `mappings <mappings.kin> [--format tsrg\|tiny\|tiny1\|srg] [--out FILE]` | render a mapping set |
| `remap <jar\|dir> <mappings.kin> --out <path> [--format ...]` | rename a jar or tree |
| `srcmap <src-dir> <mappings> --out <dir> [--report report.json] [--dry-run]` | apply class mappings to source (dry-run first, always) |
| `slap <SLAP-dir> [--installed FILE] [--current FILE] [--bridge-only] [--out FILE] [--report FILE]` | merge SLAP bridge mappings with documented precedence |
| `roles [--maps FILE\|DIR]... [--corpus DIR] [--asar PATH]... [--min-confidence high\|medium\|low] [-o FILE]` | mapped-class area/role/confidence table from `research/lunar-map` |
| `export <jar> [--entry NAME] [--format ...]` | mappings implied by a jar |
| `index [<src-dir>] [--out FILE] [--rebuild]` | build the search index |
| `search --index FILE [--class REGEX] [--string S]... [--member NAME] [--ref CLASS] [--limit N] [--json]` | fast corpus query |
| `search <jar\|dir> [--string S]... [--class REGEX] [--member NAME] [--descriptor SUBSTR] [--method-body REGEX]` | direct scan |
| `verify <jar\|dir> <claims.json> [--json] [--limit N]` | machine-check a claims ledger; non-zero exit on FAIL |

## Call graph queries (`calls.rs`, commit `addfc65`)

Member-level graph over a jar or class tree, then one query:

```powershell
target\debug\ojbs-decomp.exe calls <jar|dir> --query callers <class#method> [--json] [--limit N]
target\debug\ojbs-decomp.exe calls <jar|dir> --query callees <class#method> [--json] [--limit N]
target\debug\ojbs-decomp.exe calls <jar|dir> --query path <from> <to> [--max-depth N] [--json]
target\debug\ojbs-decomp.exe calls <jar|dir> --query hot [--limit N] [--json]
target\debug\ojbs-decomp.exe calls <jar|dir> --query unused [--limit N] [--json]
```

- Selectors are `<class>#<method>`; `/` or `.` in the class part both work, and
  a selector matches **every overload** of that name.
- Edges come from real `invokevirtual/special/static/interface/dynamic`
  instructions. The owner is the constant-pool reference, so virtual dispatch
  is not resolved - an override edge points at the declared owner. Repeated
  sites between the same two methods fold into one weighted edge; an
  `invokedynamic` site has no static owner and lands under `<dynamic>`
  (`DYNAMIC_OWNER`).
- `callers`/`callees` take one target, `path` two, `hot`/`unused` none.
- `path` is iterative BFS, shortest first, capped by `--max-depth` (default 64,
  hard cap 256); overloaded endpoints are searched together and ties break by
  method identity. An unknown `from` is an error, an unreachable `to` is a null
  path.
- `hot`: in-degree counts distinct calling methods, `call_count` adds repeated
  sites; sorted by in-degree, then call count, then identity; default limit 20.
  External and dynamic targets count.
- `unused`: declared methods with no incoming edge, minus constructors, class
  initialisers and `public static void main(String[])`. It means "not called
  inside this graph", not dead code - framework and external callers are
  invisible, and reflective targets never appear as edges.
- Loading is all-or-nothing: a malformed class, invalid invocation reference,
  duplicate class or exceeded bound is an error, never a partial graph.
  Defaults 20,000 classes / 2,000,000 edges; caps 65,536 / 2,000,000; a
  directory nests at most 64 deep; `module-info.class` is skipped.
- Tests: `cargo test -p ojbs-decomp --offline` (commit `addfc65` reports 168
  tests).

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

## Mapping source scope (check before remapping)

- The platform sets under `lunar-platform-mappings-v1_8.jar` are **Minecraft-side**
  (`research/146`): `lunar_named_b5_1.8.9` (2,517 classes / 8,737 fields / 15,072 methods)
  is obf -> MCP names; the four `v1_8_inflight_{vanilla,optifine,forge,optiforge}` sets are
  named -> named 1.8 loader-variant migrations. All five overlap `lunar-full-src` and
  `lunar-re` by **0 class keys**, both directions. Applying one renames 0 classes.
- `lunar_named_b5` shares all 2,517 obf keys with `forge/mcp_searge_1.8.9` (same counts) -
  pick one target naming. `lunar2searge_1.8.9` / `searge2lunar_1.8.9` (2,046 classes)
  chain via the searge side. For the Lunar corpus the transfer set stays
  `%TEMP%\swarm\transfer\lunar-2.23.41.kin`.
- MCP 1.8.9 SRG/CSRG mirrors: `mcp.zeith.org/mcp/1.8.9`, `mcpbot.unascribed.com`,
  `mcp.golde.org` (`research/141`). Vanilla source: `Marcelektro/MCP-919`; OptiFine
  source: `Oval/OptiFine-1.8.9-M5-SRC` (inside the ZIP); LWJGL3 port:
  `yapeteam/minecraft-1.8.9-lwjgl3`.
- `Solar-MC/SLAP` carries 396 bridge `.mapping` files (2021, no licence) in
  `CLASS <obf> <readable>` + indented `METHOD`/`FIELD`/`ARG` syntax. Its left
  column is SLAP-local `class_N`/`field_N`/`method_N` numbering, so class rows do
  not key to our corpus; only the shared `bridge$` member vocabulary crosses.
  Merge with `--bridge-only` under precedence **installed evidence > current map >
  SLAP vintage** (`research/145`): +7 member names / +285 occurrences. Never apply
  its other 1,528 member names (`values -> validNames` would rename every enum
  `values`). Read-only reference; facts only leave it.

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

`verify` loads `.class` files only: point it at a jar or the extracted class
tree (`%TEMP%\lunar-re`), never a decompiled `.java` corpus - source-tree claims
can only come back UNKNOWN (`research/147`).

## Rules

- Read-only on the install; outputs in `%TEMP%`.
- Directory names in a named corpus are not package names - `srcmap` moves
  siblings with a mapped package. Trust the `package` declaration.
- The Reversal tree is 2.22.35: algorithms transfer, exact names do not.
- Name collisions are real: `ModManager` and `KeyBindManager` return 0 hits
  because the transfer did not pair their obfuscated owners.
- Member transfer is unique-fingerprint only: 312 rows from 12,055 class pairs
  (49 fields, 263 methods), constructors dominate. TSRG flattens inner-class
  nesting, so one class declaration can be renamed while its file stays put
  (1,414 path renames vs 1,415 with the `.kin`). The `.kin` path is canonical.
- Quote the build stamp with any count; class counts move per release.
