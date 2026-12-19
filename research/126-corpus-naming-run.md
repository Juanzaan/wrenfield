# 126 - Corpus naming run: mapping inventory and `srcmap` over the full Lunar tree

[LOCAL] Everything here was read or run on this machine. The Lunar install was only ever
read; every output tree and mapping file lives in `%TEMP%`, none in the repo. Survey date:
2026-12-19.

## 0. TL;DR

- **309 `.kin` files** live in `lunar-platform-mappings-v1_8.jar`. Every one is
  Minecraft-side (vanilla / Forge / OptiFine / Authlib / library merge tables), not Lunar
  client classes. Three loose `.kin` copies in `%TEMP%` are byte-identical to jar payloads.
- The **Lunar-side mapping sets** are not `.kin`: the Lunar Mapping Project `.mapping` tree
  (3,978 files, MIT) and the Lunar-Client-Reversal 2.22.35-2637 export (TSV, GPL
  reference-only).
- **No shipped Lunar set shares a class key with the 2.23.41 corpus** - measured, not
  assumed. LMP and Reversal overlap the corpus in 0 class paths; the vanilla `.kin` sets
  also overlap 0.
- The only table keyed to the current corpus is the repo's own `research/lunar-map` /
  `%TEMP%\swarm\map-*` name research. Merged and applied with `ojbs-decomp srcmap`:
  **1,451 of 12,238 files renamed, 0 collisions, 0 ambiguous members**.
- Named tree: `%TEMP%\lunar-full-src-named`. Report:
  `%TEMP%\naming-run\current-report.json`.

## 1. The corpus

| | |
|---|---|
| Tree | `%TEMP%\lunar-full-src` (12,238 `.java`, 68,559,465 B) |
| Origin | decompiled `lunar.jar`, 19,465 classes (`research/123`) |
| Build | `lunarVersion=2.23.41-2651`, `gitHash=76adddb`, `production=true` (`lunarBuildData.txt` in `lunar.jar`) |
| Namespaces present | `com/moonsworth` (Lunar), `com/lunarclient` (Apollo), shaded third-party libs (`com/google`, `org/jgrapht`, `net/kyori`, ...) |
| `net/minecraft` | **absent** - Minecraft itself is not in `lunar.jar` |

Class names are Lunar's per-build obfuscation: random lowercase names such as
`com/moonsworth/lunar/client/aaiarmxvstntog/fpvdcfmoeaspxy`.

## 2. `.kin` inventory

### 2.1 In `lunar-platform-mappings-v1_8.jar`

`%USERPROFILE%\.lunarclient\offline\multiver\lunar-platform-mappings-v1_8.jar` (17,748,244 B)
holds **309 `.kin` entries**. `META-INF/lunar-inflight-mc.kin-index` maps 109 module/platform
lines onto 9 deduplicated payloads (`research/19` §1). The 1.8-relevant payloads:

| Entry | Classes | Left (key) | Right (value) |
|---|---:|---|---|
| `v1_8_inflight_vanilla.kin` | 2,092 | merged runtime | vanilla 1.8.9 source |
| `v1_8_inflight_optifine.kin` | 2,095 | merged runtime | OptiFine source |
| `v1_8_inflight_forge.kin` | 2,125 | merged runtime | Forge source |
| `v1_8_inflight_optiforge.kin` | 2,121 | merged runtime | Forge+OptiFine source |
| `forge/mcp_searge_1.8.9.kin` | 2,517 | Notch/obf | SRG (`field_`/`func_`) |
| `lunar/lunar_named_b5_1.8.9.kin` | 2,517 | Notch/obf | MCP named |
| `lunar/lunar2searge_1.8.9.kin` | 2,046 | MCP named | SRG |
| `lunar/searge2lunar_1.8.9.kin` | 2,046 | SRG | MCP named |

The remaining entries are Authlib and library mappings for the other supported Minecraft
versions. In the 1.8 payloads every class on the named side is `net/minecraft/...`
(`research/19` §3), and that survey records **no Lunar client class entries in any file**.

### 2.2 Loose `.kin` on the machine

No `.kin` exists under `%USERPROFILE%\.lunarclient` outside the jar. Three sit in `%TEMP%`:

| File | Bytes | SHA-256 | Identical to |
|---|---:|---|---|
| `%TEMP%\probe.kin` | 4,489,663 | `7A10F02C...9A2E3C22` | `v1_8_inflight_vanilla.kin` |
| `%TEMP%\optifine.kin` | 4,532,108 | `6127DF08...9031C6C` | `v1_8_inflight_optifine.kin` |
| `%TEMP%\mcp_searge.kin` | 825,826 | `062EA796...97556A7` | `forge/mcp_searge_1.8.9.kin` |

## 3. Lunar-side mapping sets (non-`.kin`)

| Set | Location | Shape | Version it names |
|---|---|---|---|
| Lunar Mapping Project (MIT) | `%TEMP%\swarm\auto\lmp\mappings-main.tar.gz` (863,742 B), extracted to `%TEMP%\lmp-extract\mappings-main` | 3,978 `.mapping` files; 3,978 top-level `CLASS` rows, 5,835 `CLASS` lines at any depth | 1.8.9-era Lunar; no version stamp |
| Lunar-Client-Reversal snapshot (GPL, reference only) | `%TEMP%\swarm\web\Lunar-Client-Reversal\tools\mappings-snapshot` | TSV exports: `classes.tsv`, `class-renames.tsv`, `inferred-renames.tsv`, `normalize-renames.tsv`, `package-renames.tsv`, `members.tsv` (10.8 MB), `member-renames.tsv` (23.9 MB) | Lunar 2.22.35-2637 |
| Reversal named tree | `%TEMP%\swarm\web\Lunar-Client-Reversal\src` | `main/java` 3,613 files, `reference/java` 5,778 files | Lunar 2.22.35-2637 |
| Current-corpus name research | `research/lunar-map/*.md` + `%TEMP%\swarm\map-*` tables | Markdown/TSV/JSON rows, class level | Lunar 2.23.41-2651 |

The LMP obfuscated names use a `com/moonsworth/lunar/<UPPERCASE>/...` synthetic package;
the Reversal snapshot uses a different long-uppercase scheme. Neither is the current
14-letter-lowercase scheme.

## 4. Overlap with the corpus

Corpus class paths were taken from the 12,238 file names; every mapping set was checked
against its class-key column.

| Mapping set | Class keys | Keys also in the corpus |
|---|---:|---:|
| `v1_8_inflight_vanilla.kin` (left) | 2,092 | 0 |
| `mcp_searge.kin` (left) | 2,517 | 0 |
| `v1_8_inflight_optifine.kin` (left) | 2,095 | 0 |
| LMP `.mapping` (obf side) | 3,977 | 0 |
| LMP `.mapping` (named side) | 3,978 | 1 (`com/moonsworth/lunar/client/util/Ref`) |
| Reversal `classes.tsv` / `class-renames.tsv` / `inferred-renames.tsv` / `normalize-renames.tsv` / `package-renames.tsv` | 4,808 / 1,752 / 2,114 / 12,440 / 2,524 | 0 / 0 / 0 / 0 / 0 |

Lunar regenerates obfuscation names per build, which is why the overlap is zero
(`research/06`, `%TEMP%\swarm\auto-intel-20261219-1816-lunar-mappings-ecosystem.md` §2.4).

## 5. Runs

All runs used the repo's `target\debug\ojbs-decomp.exe` (`srcmap` subcommand) over the whole
12,252-file tree (12,238 `.java` plus 14 javap fallback `.txt`).

### 5.1 Run A - vanilla `.kin` (dry run, rejected)

Command: `srcmap %TEMP%\lunar-full-src %TEMP%\lunar-mappings\v1_8_inflight_vanilla.kin
--out %TEMP%\naming-run\scratch-vanilla --dry-run`

| Metric | Value |
|---|---:|
| Files read | 12,252 |
| Files that would be renamed | **0** |
| Distinct identifiers that would be rewritten | 399 |
| Identifier occurrences | **15,923** |
| Ambiguous member names | 131 |

The top rewrites are the tell: `min -> field_178387_b` (2,187), `max -> field_178388_c`
(1,822), `mc -> field_175268_g` (1,488), `data -> field_149020_k` (851), `state ->
field_78163_i` (698). The kin maps the Minecraft merge namespace; the corpus has no
Minecraft classes, so it can only damage ordinary identifiers. **Not applied.**

### 5.2 Run B - Lunar Mapping Project (dry run, no-op)

The LMP tree was flattened to `%TEMP%\naming-run\lmp.tsrg` (3,978 `CLASS` rows).

Command: `srcmap %TEMP%\lunar-full-src %TEMP%\naming-run\lmp.tsrg --out
%TEMP%\naming-run\scratch-lmp --dry-run`

| Metric | Value |
|---|---:|
| Files read | 12,252 |
| Files that would be renamed | **0** |
| Identifier occurrences | 1 (`FatalIchorError` -> `FatalIchorError`, a no-op) |
| Ambiguous member names | 0 |

### 5.3 Run C - current-generation table (applied)

Only the repo's own name research is keyed to 2.23.41. It was merged from
`research/lunar-map/*.md` and `%TEMP%\swarm\map-*` data (`map-hud/curated.tsv`,
`map-menu-ui/rows.json`, `map-render-engine/{mutual-best,strict-pairs}.tsv`,
`map-modules/modules_joined.csv`, `map-chat-social/reversal-map.tsv`,
`map-loader-bridge-mixin-launcher-replay/bridge-rows.tsv`) by a scratch script:

1. Normalise every obf name to a full corpus class path (exact, then unique suffix).
2. Normalise the named side: strip `main/java/` or `reference/java/`, and give a bare
   simple name its Reversal package when the basename is unique in the Reversal tree.
3. Keep a class only when all rows agree on one target (highest-confidence rank first).
4. Drop a target claimed by more than one obf class.

| Merge stage | Count |
|---|---:|
| Corpus classes | 12,238 |
| Obf classes with a candidate name | 1,045 |
| Conflicting targets (same obf, different names) | 43 |
| Unique pairs | 1,002 |
| Named targets claimed by >1 obf (dropped) | 128 targets / 392 rows |
| Final class rows | **610** |

Command: `srcmap %TEMP%\lunar-full-src %TEMP%\naming-run\current-generation.tsrg --out
%TEMP%\lunar-full-src-named --report %TEMP%\naming-run\current-report.json`

| Metric (report) | Value |
|---|---:|
| Files read / written | 12,252 / 12,252 |
| Files renamed | **1,451** |
| - direct class renames | 591 |
| - package propagation (siblings moved with a mapped package) | 860 |
| Collisions | **0** |
| Distinct identifiers rewritten | 1,085 |
| Identifier occurrences | **30,530** |
| Ambiguous member names | **0** |
| `.java` files unchanged | 10,787 (4,015 of them under `com/moonsworth`) |

The named tree keeps all 12,238 `.java` files. Example renames: `xbypqowvbvnpmq ->
ToggleOption` (3,955 occurrences), `gzexorphvgcbmi -> ClientOption` (2,122),
`tywpacxvzklnav -> ColorOption` (1,423), `dzosuptqmkgobt -> ItemStackBridge` (1,184).

## 6. Spot checks (5 classes)

Checked in `%TEMP%\lunar-full-src-named` against `research/lunar-map` rows. `...` stands
for `com\moonsworth\lunar\client`.

| Obf class (corpus) | Documented name | Named-tree file | Check |
|---|---|---|---|
| `...\szqtukmelnhzeu\bxnpicdzzudabz\fffhzjqphggrtu` | `HudElementBase` (`hud.md:18`) | `com\moonsworth\lunar\client\ui\hud\HudElementBase.java` | `setScale(float)`, `getScale()` present |
| `...\szqtukmelnhzeu\bxnpicdzzudabz\qmxysybkamgmac` | `MovableHudElement` (`hud.md:19`) | `com\moonsworth\lunar\client\ui\hud\MovableHudElement.java` | file present |
| `...\muykmylajrcgzz\gsyqlcjuwlsfny` | `AbstractOption` (`config-options-keybinds.md:51`) | `com\moonsworth\lunar\client\config\option\AbstractOption.java` | `public abstract class AbstractOption<T> implements ClientOption<T>`; holds a `Codec<T>` |
| `...\muykmylajrcgzz\kipwevwasurnyo` | `OptionFactory` | `com\moonsworth\lunar\client\config\option\OptionFactory.java` | file present |
| `...\szqtukmelnhzeu\vcpaphjctnfutn` | `Framework` | `com\moonsworth\lunar\client\framework\mod\Framework.java` | file present |

Three names the dossiers know were deliberately dropped by the merge policy rather than
guessed: `pvwphlfjzuztll` (`HudAnchor`, `hud.md:20`), `zrdnggrxntpeoa`
(`TypedHudRenderer`, `hud.md:21`) and `ymcojylhbgyccw` (`ModManager` / `ModsSettings`,
`hud.md:79`, `modules.md:68`). Each collided with another row or carried two dossier
labels. Their packages still moved where the package map was unique (`pvwphlfjzuztll` and
`zrdnggrxntpeoa` are under `ui\hud`, `ymcojylhbgyccw` stayed in place), but the file names
remain obfuscated.

## 7. Limitations

- **Version mismatch.** The corpus is Lunar **2.23.41-2651**; the Reversal mappings and
  named tree are **2.22.35-2637**, and LMP is an unversioned **1.8.9-era** table. Lunar
  randomises names every build, so none of the three share a class key with the corpus.
  The current-generation table is a structural match of Reversal names onto 2.23.41, not
  an official 2.23.41 mapping.
- **Partial.** 610 class rows rename 1,451 files; 10,787 Java files stay as they are,
  4,015 of them Lunar-side. There is no complete public 2.23.41 mapping.
- **Class level only.** The applied table has no field or method rows, so members are
  untouched. The vanilla kin's member rows are what produced its 131 ambiguous names and
  15,923 identifier rewrites.
- **Package propagation.** 860 of the 1,451 renames are siblings moved because their
  package mapped uniquely, not classes named individually.
- **Licensing.** The LMP table is MIT; the Reversal snapshot is GPL-3.0 and was used as a
  reference only. Neither is copied into the repo.
- The vanilla `.kin` sets remain the right tool for work on Minecraft 1.8.9 itself, not on
  this corpus.

## 8. Where things live / reproduce

| Artifact | Path |
|---|---|
| Named tree | `%TEMP%\lunar-full-src-named` |
| `srcmap` report | `%TEMP%\naming-run\current-report.json` |
| Applied class table (TSRG) | `%TEMP%\naming-run\current-generation.tsrg` |
| Merge script (scratch) | `%TEMP%\build_current_mapping.py` |
| Vanilla dry-run report | `%TEMP%\naming-run\vanilla-dry.json` |
| LMP dry-run report | `%TEMP%\naming-run\lmp-dry.json` |
| LMP flattened table | `%TEMP%\naming-run\lmp.tsrg` |
| Extracted platform `.kin` | `%TEMP%\lunar-mappings\` |
| LMP extracted tree | `%TEMP%\lmp-extract\mappings-main` |

```powershell
# extract the 1.8 platform payloads (read-only on the install)
$jar = "$env:USERPROFILE\.lunarclient\offline\multiver\lunar-platform-mappings-v1_8.jar"
New-Item -ItemType Directory -Force "$env:TEMP\lunar-mappings" | Out-Null
Set-Location "$env:TEMP\lunar-mappings"
& "C:\Users\jpzan\tools\jdk-21.0.12.1+1\bin\jar.exe" xf $jar `
  v1_8_inflight_vanilla.kin v1_8_inflight_optifine.kin `
  v1_8_inflight_forge.kin v1_8_inflight_optiforge.kin `
  forge/mcp_searge_1.8.9.kin `
  lunar/lunar_named_b5_1.8.9.kin lunar/lunar2searge_1.8.9.kin lunar/searge2lunar_1.8.9.kin

# the only run that applies to 2.23.41
Set-Location "C:\Users\jpzan\Downloads\ojbs-lunarclient making"
target\debug\ojbs-decomp.exe srcmap "$env:TEMP\lunar-full-src" `
  "$env:TEMP\naming-run\current-generation.tsrg" `
  --out "$env:TEMP\lunar-full-src-named" --report "$env:TEMP\naming-run\current-report.json"
```
