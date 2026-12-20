# 130 - Cross-build name transfer: Lunar 2.22.35 names onto the 2.23.41 corpus

[LOCAL] Scratch research over two decompiled source trees in `%TEMP%`. Nothing here ships in a binary and no Lunar source is copied into the repo; this file and the tool artifacts outside the repo are the only outputs.

## 1. Inputs

| Side | Path | Classes | Note |
|---|---|---:|---|
| Named | `%TEMP%\lunar-full-src-named` | 12,238 `.java` | Reversal 2.22.35 names |
| Obfuscated | `%TEMP%\lunar-full-src` | 12,238 `.java` | installed 2.23.41 corpus (Vineflower output) |
| Tool | `target\debug\ojbs-decomp.exe` | - | `srcmap` subcommand, reads `.kin` |

Both trees carry exactly the same 12,238 class paths' worth of files: 10,787 paths exist on both sides, 1,451 paths differ on each side [LOCAL]. That makes the named tree a re-named view over the same class inventory rather than an independently decompiled build [INFERRED]. 6,965 shared paths already carry readable leaf names on both sides (third-party libraries); the transferable Lunar names sit in the 1,451 renamed paths.

## 2. Method

`transfer.py` (scratch, `%TEMP%\swarm\transfer\transfer.py`), deterministic, bounded:

1. **Fingerprint per class** - parse each `.java` once: string literals (comments and char literals excluded), field/method/constructor descriptor multiset (types normalized to their leaf; primitive and CamelCase names kept, lowercase obfuscated leaves collapsed to `#`), hierarchy shape (kind, super, interfaces), referenced class-name shape (same leaf normalization), and 5-gram token shingles in two normalizations (exact and shape). Files are capped at 64 MiB and 40,000 classes; shingle sets are capped at 4,096 by lowest hash.
2. **Identity anchors** - classes at the same relative path pair up first (10,787). Their structural score is recorded; 293 score below 0.30 (tiny shells with no members or strings) and stay flagged as weak anchors rather than trusted silently.
3. **Greedy structural matching** - for the remaining 1,451 x 1,451 classes, candidates are proposed from inverted indexes (member signatures, long strings, named refs, superclass, shingle hashes), capped at 64 per class. Score = 0.28*member + 0.24*string + 0.14*hierarchy + 0.10*refs + 0.24*shingles. A pair is accepted only as mutual best with score >= 0.55 and a >= 0.02 margin over the second-best free candidate.
4. **Propagation** - after each round, package-correspondence votes and matched-parent evidence (named class extends X, obf class extends the counterpart of X) add a small prior; up to 4 rounds.
5. **Emission** - `.kin` entries are written only for real renames. A readable target leaf is a full rename; an obfuscated leaf is emitted as package context only when the target package has >= 2 readable siblings and the score is >= 0.70.

## 3. Artifacts

| File | Contents |
|---|---|
| `%TEMP%\swarm\transfer\lunar-2.23.41.kin` | 806 entries, magic 99151942 (0x05E8F046), version 1, no string pool, class records only |
| `%TEMP%\swarm\transfer\report.json` | every matched pair with score and per-feature evidence, score histograms, unmatched named/obf lists, thresholds |
| `%TEMP%\swarm\transfer\summary.md` | human-readable roll-up |
| `%TEMP%\swarm\transfer\sample200\` | 200-class srcmap run, its report and `check.json` |

The `.kin` was re-read by `ojbs-decomp srcmap` (the tool's own parser), so the file is format-valid by construction.

## 4. Counts and coverage

| Metric | Value |
|---|---:|
| Named classes | 12,238 |
| Corpus classes | 12,238 |
| Identity pairs (same path) | 10,787 (88.1%) |
| Structural pairs | 1,268 (10.4%) |
| Total matched | 12,055 |
| Overall class coverage | 98.50% named / 98.50% corpus |
| Readable named classes matched | 6,917 / 6,988 (98.98%) |
| Named-only classes matched | 1,268 / 1,451 (87.4%) |
| Readable named-only classes matched | 523 / 594 (88.0%) |
| `.kin` entries | 806 = 523 full renames + 283 package-context |
| Ambiguous pairs rejected by margin | 4 |
| Matched pairs with obfuscated target leaf (not emitted) | 462 |

Score histogram of the 1,268 structural pairs: 0.5-0.6: 95, 0.6-0.7: 352, 0.7-0.8: 260, 0.8-0.9: 446, 0.9-1.0: 115.

## 5. Top matches

| Score | Corpus (obf) | Named 2.22.35 |
|---:|---|---|
| 1.000 | `com/moonsworth/lunar/client/bhpewoijxhvutg/jerkmdnjhrjkte/fptvuzeilaqkvu/clctsmiopkwrkl` | `.../fptvuzeilaqkvu/Carousel` |
| 1.000 | `com/moonsworth/lunar/client/bhpewoijxhvutg/jerkmdnjhrjkte/pltktombssqvfr/kvvaiayiwxxxpw` | `.../pltktombssqvfr/Store` |
| 1.000 | `com/moonsworth/lunar/client/knhbakrabtjpmx/mqebvoeuhoumoo/zfhgcwrhlbmdji` | `.../network/apollo/ApolloModSettingsBridge` |
| 1.000 | `com/moonsworth/lunar/client/ydptiubsdwnvdh/sahaerkfabtmlb` | `.../ydptiubsdwnvdh/RpcChannelImpl` |
| 0.988 | `com/moonsworth/lunar/client/ruwjotouvkybqe/xbfzsefmomgacn/dlwbwfliduawss/qmkwyeyntufqrx` | `.../dlwbwfliduawss/Scoreboard` |
| 0.982 | `com/moonsworth/lunar/client/xaoehfjlvlvess/wfdydhzzpdzkmp/mgdgpajtseises` | `.../wfdydhzzpdzkmp/Fps` |
| 0.975 | `com/moonsworth/lunar/client/fezrnkshcocqyz/ptqluowbnpxkso/xydcqjzbovxjgc` | `cosmetics/CosmeticPreviewManager` |
| 0.966 | `com/moonsworth/lunar/client/fezrnkshcocqyz/ptqluowbnpxkso/jdqsdivcadrhqo` | `cosmetics/emote/EmoteManager` |
| 0.963 | `com/moonsworth/lunar/client/ui/dvrqlycmoiurbq` | `com/moonsworth/lunar/client/ui/GuiResolution` |

`GuiResolution` is an independent confirmation of the method: the named tree's own import lines say `GuiResolution` where the corpus says `dvrqlycmoiurbq`, and the matcher paired the two from structure alone.

## 6. Validation

- **Skeleton ground truth** (`validate.py`): strip comments and package/import lines, replace every non-keyword identifier with `#`, keep string literals; unique 1:1 skeleton pairs are near-certain truth (1,362 of the 1,451 named-only classes; 87 ambiguous). Of the 1,362, the matcher recovered 1,239 and got **zero wrong** - precision 1.000, recall 0.910. 1,266 of the 1,268 tool pairs have agreeing skeletons; the two that do not were read by hand (e.g. `mod/misc/chat/zhjfmhvwtnzlgl`) and are the same class with different package-shortening in imports.
- **srcmap sample** (`sample_check.py`): 200 `.kin` entries stratified 40 per score decile, copied to a scratch tree, run through `ojbs-decomp srcmap` with the produced `.kin`. Result **PASS**: 200/200 files landed at the mapped path, 0 path mismatches, 0 declaration/filename mismatches, 2,368 identifiers rewritten, 0 collisions, 0 ambiguous members. The old obfuscated simple name in code went 1,365 -> 998 occurrences (the rest are references to classes outside the 806-entry map or member names); no file got more of it. `javac` parse-only diagnostics are unchanged before and after (88 pre-existing decompiler artifacts such as `field declaration must be static` in interface files, 0 new).

## 7. Failures

- 183 corpus classes (and 183 named classes) remain unmatched. 71 of the unmatched named classes are readable, dominated by `com/moonsworth/lunar/bridge/Bridge*` interfaces. They are one-to-three-member shells with no string constants, generic descriptors and near-identical token shapes, so their best score sits under the 0.55 threshold (examples: `BlockEntityRenderDispatcherBridge` 0.31, `Bridge17Extension` 0.26). They are refused rather than guessed.
- 4 candidate pairs were rejected by the margin rule: two classes scoring alike for one side.
- 293 identity anchors score < 0.30. Path equality is still strong evidence, but these pairs are structurally empty; they are used as anchors only and listed in the report.
- Member-name transfer is not attempted in the shipped `.kin` (class records only). Descriptors of overloaded members do not disambiguate reliably, and `srcmap`'s global-uniqueness rule would drop most of them; doing it right needs per-class member pairing, which is a follow-up.

## 8. How to improve

1. **Bytecode fingerprints.** The corpus class files are still in `%TEMP%\lunar-re`; constant-pool and instruction-shape hashes would separate the bridge shells far better than source tokens. Needs a 2.22.35 jar on the named side.
2. **Current build's own `.kin`.** `%USERPROFILE%\.lunarclient\offline\multiver\lunar-platform-mappings-v1_8.jar` carries this build's obf -> deobf map for 310 modules; use it as extra anchors for classes the Reversal tree never named (our `ojbs-decomp` already parses `.kin`).
3. **Graph assignment.** After the confident pairs, run a Hungarian assignment per connected component over the mutual-reference graph instead of independent greedy passes; the 4 margin rejections are exactly where this helps.
4. **Member-level pass.** For matched classes, pair members by normalized descriptor multiset and ordinal, emit them into the same `.kin`, and let `srcmap`'s uniqueness rule arbitrate.
5. **String deobfuscation first.** Lunar encrypts many string constants; running the existing string decryptors before fingerprinting would give the weakest classes real string evidence.

## 9. Reproduce

```
python %TEMP%\swarm\transfer\transfer.py      # writes the .kin, report.json, summary.md
python %TEMP%\swarm\transfer\validate.py      # skeleton precision/recall
python %TEMP%\swarm\transfer\sample_check.py  # 200-class srcmap run + parse check
```

All three are scratch scripts outside the repo. Parsing is cached (`named.pkl`, `obf.pkl`, cache version 4); a cold run is ~6 minutes on this machine, a warm one ~24 seconds.
