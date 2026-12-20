# 146 - `lunar_named_b5_1.8.9.kin` and the four v1_8 inflight sets: direct overlap test

Read-only research. One new file created; nothing under `crates/`, `java/` or the Lunar
install was modified. The platform jar was opened with a .NET zip reader (no `jar` on
this shell's PATH) and every `.kin` entry was extracted flat into
`%TEMP%\swarm\b5\` (scratch). TSRG renders went to `%TEMP%\swarm\b5\tsrg\`.

Tags: `[LOCAL]` = read directly from a local artifact; `[INFERRED]` = deduced from
names, counts or call sites; `[WEB]` = public documentation.

## 0. Inputs

| Input | Detail | Tag |
|---|---|---|
| `%USERPROFILE%\.lunarclient\offline\multiver\lunar-platform-mappings-v1_8.jar` (17,748,244 bytes) | read-only source; entries include `lunar/lunar_named_b5_1.8.9.kin` (835,944 B) and `v1_8_inflight_{vanilla,optifine,forge,optiforge}.kin` (4,489,663 / 4,532,108 / 5,840,582 / 5,869,062 B) plus 300+ other `.kin` sets | [LOCAL] |
| `%TEMP%\lunar-full-src` | 2.23.41 decompile corpus, 12,252 files indexed by path stem | [LOCAL] |
| `%TEMP%\lunar-re` | second local tree, 20,892 files (20,890 unique stems) | [LOCAL] |
| `target\debug\ojbs-decomp.exe` | existing debug binary; `mappings` command, `--format tsrg --out` | [LOCAL] |

Extraction is flat, so same-named entries from different jar directories overwrite each
other in scratch. The five sets this note is about are uniquely named at the jar root,
so none of them was affected.

## 1. What each set is

Rendered with `ojbs-decomp.exe mappings <set>.kin --format tsrg --out <set>.tsrg` `[LOCAL]`:

| Set | Classes | Fields | Methods | Clashes |
|---|---:|---:|---:|---:|
| `lunar_named_b5_1.8.9` | 2,517 | 8,737 | 15,072 | 900 |
| `v1_8_inflight_vanilla` | 2,092 | 3,716 | 45,442 | 131 |
| `v1_8_inflight_optifine` | 2,095 | 3,870 | 45,831 | 131 |
| `v1_8_inflight_forge` | 2,125 | 3,698 | 53,153 | 118 |
| `v1_8_inflight_optiforge` | 2,121 | 3,821 | 53,459 | 118 |

Sample rows `[LOCAL]`:

```text
lunar_named_b5_1.8.9.kin
a net/minecraft/util/EnumChatFormatting
	A fancyStyling
	B controlString
	C colorIndex
	D $VALUES
	a BLACK
	b DARK_BLUE

v1_8_inflight_vanilla.kin (forge/optifine/optiforge heads are identical)
net/minecraft/advancements/CriteriaTriggers net/minecraft/stats/AchievementList
	achievementList$v1_8 achievementList
	acquireIron$v1_7 acquireIron
	bakeCake$v1_7 bakeCake
	bookcase$v1_7 bookcase
```

## 2. Namespace direction

| Set | Left side | Right side | Direction |
|---|---|---|---|
| `lunar_named_b5` | 2,507 of 2,517 unprefixed obf short names (`a`, `A`, `b`); the other 10 are already packaged `net/minecraft/...` (`client/main/Main`, `realms/RealmsConnect`, `server/MinecraftServer`, ...) | all 2,517 `net/minecraft/...` MCP-style names (`EnumChatFormatting`, `ItemLeaves`, `CommandEmote`) | **obf -> MCP named** |
| four `v1_8_inflight_*` | all `net/minecraft/...` named (2,092-2,125) | all `net/minecraft/...` named, different names (`CriteriaTriggers` -> `AchievementList`) with `$v1_7`/`$v1_8` member qualifiers | **named -> named**, a Minecraft-version migration map |

`b5` is not a Lunar set at all: it is a Minecraft 1.8.9 obfuscation-to-named map. Its
class/field/method counts (2,517 / 8,737 / 15,072) are exactly those of
`forge/mcp_searge_1.8.9.kin` in the same jar (2,517 / 8,737 / 15,072, 931 clashes), and
all 2,517 left keys are shared with it `[LOCAL]` - the same obf key space aimed at MCP
names (`b5`) instead of searge names (`mcp_searge`). `[INFERRED]` The `v1_8_inflight_*`
sets likewise describe Minecraft-side class renames between 1.8 variants, not Lunar
classes; both sides stay inside `net/minecraft`.

## 3. Overlap with the installed corpus

Method: parse every TSRG class line, take the left key, normalise the corpus to
path stems (extension and `_javap` suffix stripped, `/` separators) and test set
membership `[LOCAL]`.

| Set | Classes | Left keys in `lunar-full-src` | Left keys in `lunar-re` | Either |
|---|---:|---:|---:|---:|
| `lunar_named_b5_1.8.9` | 2,517 | 0 | 0 | 0 |
| `v1_8_inflight_vanilla` | 2,092 | 0 | 0 | 0 |
| `v1_8_inflight_optifine` | 2,095 | 0 | 0 | 0 |
| `v1_8_inflight_forge` | 2,125 | 0 | 0 | 0 |
| `v1_8_inflight_optiforge` | 2,121 | 0 | 0 | 0 |

Reverse test, right-side keys against the same corpora: 0 for every set as well.

Why zero: the corpus is Lunar's own jar (`com/moonsworth`, `com/lunarclient` and shaded
libs) with Lunar's per-build obfuscation; it contains no `net/minecraft` classes, while
every key in these five sets resolves inside `net/minecraft`. `b5`'s left keys are
mostly bare single letters, which cannot match a packaged corpus path.

## 4. srcmap dry-run

Not run. Step 4 is conditional on real overlap, and the measured overlap is exactly
zero for all five sets in both corpora, both directions. A dry run would rename 0
classes.

## 5. Verdict

- None of the five is a useful mapping source for the Lunar corpus. Exact result:
  **0 class keys of 2,517 (`b5`), 2,092 / 2,095 / 2,125 / 2,121 (inflight) exist in
  `lunar-full-src` or `lunar-re`.** This confirms the earlier "0 overlap" conclusion
  for this `.kin` set directly, not via LMP or the Reversal TSV.
- They are Minecraft 1.8.9 mapping sets: `b5` obf -> MCP names, the four inflight
  sets named -> named across 1.8 loader variants.
- Per research/143, Genesis merges named+inflight with Lorenz at launch, but this
  evidence shows those sets only cover Minecraft-side names; they cannot name a
  Lunar class.

## 6. If you want to use them anyway

- For Minecraft 1.8.9 class work (not Lunar): `lunar_named_b5` gives MCP names for the
  same obf keys that `forge/mcp_searge_1.8.9` maps to searge. Pick one target naming.
- `lunar2searge_1.8.9` / `searge2lunar_1.8.9` (2,046 classes, searge <-> Lunar MC
  names) chain with the searge side; `b5` chains with the MCP-named side.
- The four `v1_8_inflight_*` sets are for diffing MC classes across
  vanilla/forge/optifine/optiforge - useful when the same MC class differs per loader.
- For the Lunar corpus the transfer set stays `%TEMP%\swarm\transfer\lunar-2.23.41.kin`
  (806 class entries); these platform sets add nothing to it.
