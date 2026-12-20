# 145 - SLAP's 2021 mapping table merged into the name set

[LOCAL] Scratch research over `%TEMP%` trees, with `ojbs-decomp` as the tool. SLAP
(Solar-MC/SLAP) is read-only reference material: nothing from it ships in a binary,
and this file records only counts, format facts and name spot checks. No Lunar
source enters the repo.

## 1. Inputs

| Side | Path | Note |
|---|---|---|
| SLAP | `%TEMP%\swarm\slap\SLAP-master` | GitHub `Solar-MC/SLAP`, `master`, fetched from codeload as a zip; 396 `.mapping` files under `mappings/` |
| Corpus | `%TEMP%\lunar-full-src` | installed 2.23.41 corpus, Vineflower output, 12,238 `.java` + 14 others |
| Current map | `%TEMP%\swarm\transfer\lunar-2.23.41.kin` | 806 class entries, research/133 |
| Installed evidence | `%TEMP%\swarm\slap\installed.tsrg` | 233 class leaf names assembled from `map-menu-ui/rows.json` (177), `map-modules/modules_joined.csv` (156), `map-render-engine/strict-pairs.tsv` + `mutual-best.tsv` (248 claims, deduplicated) |
| Tool | `target\debug\ojbs-decomp.exe` | new `slap` subcommand (`crates/ojbs-decomp/src/slap.rs`) |

SLAP has no LICENSE file, an empty README (`# SLAP`), no Lunar version marker, and
was last touched 2021-06-02 [LOCAL, research/139]. It is a second opinion on Lunar's
2021 names, not a source to vendor.

## 2. The `.mapping` format and the parser

[LOCAL] Every one of the 396 files follows the same tab-indented grammar:

```
CLASS com/lunar/class_68 com/lunar/bridge/ItemStackBridge
	FIELD field_2591 lunarClient Lcom/lunar/class_286;
	METHOD bridge$areItemsEqual (Lcom/lunar/class_68;)Z
		ARG 1 stack
	METHOD bridge$getItemDamage bridge$getItemDurability ()I
	CLASS class_1148 ItemStackType
		FIELD field_272 SPEAR Lcom/lunar/class_68$class_1148;
```

- `CLASS <obf> [<named>]` opens a class at column zero; an indented `CLASS` is an
  inner class, relative to the parent (`Outer$Inner` on both sides).
- `FIELD <obf> [<named>] <descriptor>` and `METHOD <obf> [<named>] <descriptor>` hang
  off the innermost class; `ARG <index> <name>` hangs off the method above it.
- The file path is the package (`mappings/com/lunar/bridge/ItemStackBridge.mapping`),
  and it is the named fallback when a root `CLASS` row has no named column - only
  when the path leaf differs from the obf leaf, so `class_1052.mapping` stays
  unnamed while `BridgeManager.mapping` names its class.

Row survey [LOCAL]: 411 `CLASS` (352 root named, 11 inner named), 866 `FIELD`
(865 named), 969 `METHOD` (663 named), 402 `ARG`. There are no blank lines, no
comments and no other row kinds. Packages: 137 bridge + 7 bridge/impl + 1
bridge/util, 207 under `com/lunar/common`, 33 at `com/lunar`, 3 third-party
`mchorse`/`com/moonsworth/client`, 6 Mixin callback.

`SlapCorpus::parse_dir` walks for `*.mapping` (sorted, depth- and count-capped),
parses each file fail-closed - an unknown row, a bad indentation, a malformed
descriptor or an `ARG` without a method is an error naming file and line - and
keeps the tree. `SlapCorpus::to_mappings[_with]` flattens it into the crate's
`Mappings` model, which writes TSRG, Tiny v1/v2 and SRG; `.kin` remains an input
format only (`Mappings::render` says so).

## 3. Conversion counts

| Metric | All rows | Bridge namespace only |
|---|---:|---:|
| Classes | 363 | 363 |
| Fields | 865 | 0 |
| Methods | 663 | 7 |
| Rows without a named column (skipped) | 307 | 307 |

Member rows total 1,835. The bridge policy keeps only `bridge$...` member rows -
Lunar's stable bridge vocabulary, the one member namespace the 2021 table shares
with the current corpus. It matters: 1,528 distinct SLAP member names carry a
differing target, 8 of them occur in the corpus, and 7 are `bridge$` rows. The
eighth is `values -> validNames` (2,004 occurrences), an enum method name that
would rename every ordinary `values` token in the tree.

## 4. Merge and precedence

Policy, as implemented in `merge_with_precedence` and documented in the module:
**installed-build evidence > current maps > SLAP vintage**. Sources are claimed
key by key (class = obf name, field = owner/name, method = owner/name+descriptor)
in precedence order; the first claim keeps the key, later equal values count as
agreements, later different values are recorded as conflicts and dropped. A named
class target is owned by one obf key; a lower row that would map a second class
onto it is dropped and listed as a named collision.

| Metric | Value |
|---|---:|
| Sources (installed / current / SLAP) | 233 / 806 / 363 class rows |
| SLAP member rows kept | 7 methods |
| Agreements | 135 |
| Conflicts | 22 |
| Global member clashes | 0 |
| Named-target collisions | 11 |
| Merged set | 1,233 classes, 0 fields, 7 methods |

All 22 conflicts are `installed.tsrg` vs the transferred `.kin` on the same class
key; none involve SLAP, because no SLAP class key exists in either other set.
Examples: `xydcqjzbovxjgc` kept as `cosmetics/LunarRenderTypes` over
`cosmetics/CosmeticPreviewManager`; `wlyizrobmjjeup` kept as
`config/profile/ShaderKey` over the untransferred obf leaf; `hjyejlokuuhmu`
kept as `config/option/ToggleGroupOption` over `thjyejlokuuhmu`. The 11
collisions (e.g. `CheckboxWidget`, `ExpandableListOptionWidget` with three keys,
`ModifierKeybindOption`/`SimpleKeybindOption` claimed both ways) are the same
installed-vs-current disagreement seen from the target side; precedence keeps one
owner each. The scratch assembly of the installed tables itself hit 7
disagreements first-wins (`FontRenderer` vs `CachedFontImpl`,
`FramebufferCache` vs `FramebufferCapture`, ...).

SLAP contributes no class rename to this corpus: its keys are SLAP-local
`com/lunar/class_N` names (and `field_N`/`method_N` members), which do not exist in
the 2.23.41 corpus - no file is `class_*` and no member is `field_*`/`method_*`
[LOCAL, grep over 12,238 files]. Only 3 of SLAP's 352 named root classes coincide
with a v2 name after `com/lunar/` -> `com/moonsworth/lunar/` normalization
(`ItemStackBridge`, `GameRendererBridge`, `Matrix3fBridge`), and they agree.

## 5. The corpus run

```
ojbs-decomp slap %TEMP%\swarm\slap\SLAP-master --installed installed.tsrg ^
    --current %TEMP%\swarm\transfer\lunar-2.23.41.kin --bridge-only ^
    --out %TEMP%\swarm\slap\merged-v3.tsrg --report merge-report.json
ojbs-decomp srcmap %TEMP%\lunar-full-src merged-v3.tsrg ^
    --out %TEMP%\lunar-full-src-named-v3 --report srcmap-v3-report.json
ojbs-decomp index %TEMP%\lunar-full-src-named-v3 --out %TEMP%\lunar-index-v3.bin
```

The pre-existing `lunar-full-src-named-v3` (research/133's member-transfer output)
was renamed to `lunar-full-src-named-v3-members-backup` before the run; nothing
was deleted.

| Metric | v2 | v3 | Delta |
|---|---:|---:|---:|
| Files read / written | 12,252 / 12,252 | 12,252 / 12,252 | 0 |
| Files renamed | 1,415 | **1,475** | **+60** |
| Identifier occurrences rewritten | 31,431 | **34,283** | **+2,852** |
| Distinct identifiers rewritten | 1,131 | 1,262 | +131 |
| Collisions | 0 | 0 | 0 |
| Ambiguous members | 0 | 0 | 0 |
| Index classes / bytes | 12,238 / 13,365,643 | 12,238 / 13,380,313 | +14,670 B |

Attribution, with two dry-run controls over the same corpus:

| Set | Files renamed | Occurrences | Distinct |
|---|---:|---:|---:|
| `.kin` only (v2 reproduction) | 1,415 | 31,431 | 1,131 |
| `.kin` + SLAP | 1,415 | 31,716 | 1,138 |
| installed + `.kin` + SLAP | 1,475 | 34,283 | 1,262 |

So SLAP accounts for **+0 files, +7 distinct identifiers, +285 occurrences**, and
the installed class maps for the other **+60 files, +124 distinct, +2,567
occurrences**. The v2 reproduction is exact, which is the run's own sanity check.
30 of the 1,415 v2 renames landed on a different target in v3 (precedence), and
none lost their rename.

## 6. Spot checks

The 7 SLAP member renames that reached the corpus, with occurrence counts in v3:

| Obf (2021) | Named (2021) | Occurrences |
|---|---|---:|
| `bridge$getBiomeName` | `bridge$getName` | 6 |
| `bridge$getCurrentServerData` | `bridge$getCurrentServerInfo` | 38 |
| `bridge$getFoodLevel` | `bridge$getHungerLevel` | 5 |
| `bridge$getGameSettings` | `bridge$getGameOptions` | 187 |
| `bridge$getItemDamage` | `bridge$getItemDurability` | 28 |
| `bridge$getMaxDamage` | `bridge$getMaxDurability` | 7 |
| `bridge$setItemDamage` | `bridge$setItemDurability` | 14 |

`com/moonsworth/lunar/bridge/ItemStackBridge.java` in v2 carries
`bridge$getItemDamage` and `bridge$getMaxDamage` (1 each); in v3 both are the
`...Durability` spellings. Bridge class lookups in the index are unchanged for
`ItemStackBridge` (1 hit in both) and zero for `BridgeManager`,
`MinecraftClientBridge`, `GameOptionsBridge`, `ServerInfoBridge`, `EntityBridge`
and `WorldBridge` in both trees - SLAP's class rows are inert, as section 4 says.

## 7. Limitations

- **Namespace gap.** SLAP's left column is its own deobfuscated numbering
  (`class_68`, `field_2591`, `method_2729`), not the 2.23.41 obfuscation. Class and
  most member rows cannot be keyed to the corpus at all; only the shared
  `bridge$` vocabulary crosses. 137 of 363 class rows are bridge classes, but
  SLAP lists mostly `field_`/`method_` names, so only 17 named SLAP classes carry
  any `bridge$` member token.
- **Global member application.** `srcmap` renames member identifiers by name
  across owners when every row agrees, which is why the bridge filter is required
  and why the result is 7 names, not 1,528.
- **`ARG` rows are parsed and counted, not applied.** The `Mappings` model has no
  parameter names.
- **Installed evidence carries simple names only.** Its package came from the
  current map (documented join), so the 22 conflicts compare a leaf claim against
  a transferred full name; the higher-precedence leaf wins by policy, and 11
  target collisions are resolved rather than reported as applied.
- **Vintage mismatch.** SLAP is 2021 and has no Lunar version marker; names are
  correct where classes are stable and stale where the build moved them.
- **Structural matching was prototyped, not shipped.** Overlapping `bridge$`
  member sets proposed 6 SLAP classes with >=2 matching members (e.g.
  `MinecraftClientBridge` 35, `GameOptionsBridge` 30, `ItemStackBridge` 19).
  Where v2 already named the target, 1 agreed (`ItemStackBridge`) and 1
  disagreed (`ServerInfoBridge` vs the untransferred `dswasrvdbotaxy`). It is not
  applied: the prototype lives in `%TEMP%` and a wrong class match is worse than
  an unnamed one.
- **Unlicensed reference.** Read-only; only facts (names, counts) leave it.
