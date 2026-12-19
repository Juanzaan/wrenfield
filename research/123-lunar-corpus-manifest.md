# 123 - Lunar corpus manifest and full decompile

[LOCAL] Read-only research over the local Lunar Client install and the repo's own asset trees. Per `ASSETS-LOCAL-ONLY.md`: private project, not distributed. The decompiled tree is Lunar-derived and lives only in `%TEMP%`, never in the repo.

Survey date: 2026-12-19. Install: `%USERPROFILE%\.lunarclient`. JDK 21 (`C:\Users\jpzan\tools\jdk-21.0.12.1+1`), Vineflower `%TEMP%\lunar-tools\vineflower.jar` (1,847,869 B).

## 1. Jar manifest

All jars under `.lunarclient` outside the bundled JRE, SHA-256 of the file as installed. Class count = `.class` entries; entries = all zip entries.

| Jar (relative to `.lunarclient`) | Bytes | SHA-256 | Classes | Entries |
|---|---:|---|---:|---:|
| `offline\multiver\lunar.jar` | 70,770,282 | `E855043DE60EE24FE4EFDF04BC412DDBFBAFF837B94E8351C60C3A4D4A103E6A` | 19,465 | 20,893 |
| `offline\multiver\genesis-0.1.0-SNAPSHOT-all.jar` | 12,032,548 | `8331EE2D588FC5EB07764A9000431CB0D36DDF3E7A0E4D0D4E395595E3FF958A` | 7,580 | 7,658 |
| `offline\multiver\legacy-0.1.0-SNAPSHOT-all-nomappings.jar` | 33,414,196 | `84C371BFE85F8101491776ACC1E4EDA8023D164D9380457D8365E82313DF0C96` | 4,714 | 5,601 |
| `offline\multiver\lunar-lang.jar` | 3,732,399 | `18819CC86E84E81A9D0B62BC2F053988723E3F14B028999EBD36CEDA842ADC32` | 0 | 35 |
| `offline\multiver\lunar-platform-mappings-v1_8.jar` | 17,748,244 | `BA6A94081BED8FEB8D1EB2801B2F8B34D2B138E4C6DDC2A8D912A876A5FBD2ED` | 23 | 384 |
| `offline\multiver\OptiFine_v1_8.jar` | 2,584,186 | `D57B7FD7BD519BBE4FDBF36CCEEBFB64D459B7713E1AFB0BF6549C21B476A028` | 467 | 2,683 |
| `offline\multiver\optifine-0.1.0-SNAPSHOT-all.jar` | 93,438 | `39A26BFB9A994731C173C0587797ACCE67D0103C5BA3C979B734468207D9D825` | 48 | 72 |
| `offline\multiver\common-0.1.0-SNAPSHOT-all-nomappings.jar` | 80,289 | `F7A915C8421641434F20A604AD1EE8D2B0F09816B77CBC1EA1CA26919F7CC7F6` | 40 | 44 |
| `jre\c4515e20...\zulu17.70.201-ca-jre17.0.21.1-win_x64\lib\jrt-fs.jar` | 110,516 | `22E370CE3DE784F2A5B9F3DD7E82BBB43EE760E02CD7F935FBB02314D51A88BB` (JRE runtime file, not Lunar content) | 0 | - |
| **Total (8 Lunar jars)** | **140,455,582** | | **32,337** | **37,370** |

Notes.

- `lunar-altmanager` is not present as a jar in this install; nothing else Lunar-shipped turns up as a jar besides the eight above.
- Non-jar Lunar archives also live in the install and are out of scope for this table: `launcher-cache\ui-<sha>.zip` (4 x ~2.46 MB launcher UI bundles), `offline\multiver\cache\72c13d03\*\bake.zip` (4 x ~44 MB baked assets), `client-natives-win-x86-v1_8.zip`, `ul-natives-x86-win.zip`, `ul-resources.zip`, `webosr-natives-x86-win.zip`.
- `lunar.jar` build stamp from the extracted `lunarBuildData.txt`: branch `master`, full hash `76adddb84219b4173b378fe1fd1c8e15edda4ff0`, production build.
- The previous corpus number in the research set (19,499 classes, `lunar.jar` 70,850,623 B) was Lunar 2.23.41 as read on 2026-12-18/19 (`research/28`, `research/52`, `ARCHITECT-CHECK.md`). Today's install is a different build: 70,770,282 B and 19,465 classes. Both are true statements about different files; 19,465 is the current corpus and the one decompiled below.

## 2. Reversal tree

- Path: `assets\lunar-metadata\reversal-2.22.35` (data assets only: cosmetics, emotes, particles, badges/sprays JSON; no Java source).
- Upstream: `ReverseEngineeringEnthusiasts/Lunar-Client-Reversal`, commit `06ad89a568f162d1436981f002291d086fc001a8` (2026-09-16), snapshot of Lunar 2.22.35-2637, GPL-3.0. Sources: `research/54-web-harvest-lunar-one.md`, `research/88-intel-lunar-ecosystem.md`, `research/108-lunar-option-widgets-ui.md`.

## 3. Proto corpus

| Tree | Files |
|---|---:|
| `research\apollo\protos` (`lunarclient\apollo\**`) | 60 |
| `research\data\lunar-protocol-protos\proto` (top-level, hand-maintained) | 4 |
| `research\data\lunar-protocol-protos\proto\extracted` | 176 |
| **Total** | **240** |

## 4. Full decompile

- Input: `%TEMP%\lunar-re`, a fresh extract of the installed `lunar.jar` (19,465 class files, 85,503,286 B of class data). The install itself is only ever read.
- Decompiler: Vineflower `%TEMP%\lunar-tools\vineflower.jar` on JDK 21, flags `-dgs=1`, `-Xmx2g` per worker.
- Batching: 39 batches of at most 500 classes, ordered by package path, 3 workers in parallel. Batches are cut only between outer-class groups, so `Foo.class` and `Foo$1.class` always land in the same batch - Vineflower folds inner classes into `Foo.java` and two batches writing it would clobber each other.
- Staging: hard links under `%TEMP%\lb\bNNN\c` keeping the package layout. The staging root is short on purpose: the longest entry path is 198 chars and MAX_PATH is 260, so a deep staging root breaks hard-link creation (the first attempt did exactly that at 263 chars).
- Output: `%TEMP%\lunar-full-src`, package dirs preserved. The tree is not in the repo - it is Lunar-derived and huge.

Result: every one of the 19,465 classes has output on disk. 12,238 `.java` files: 12,227 outer classes plus 11 inner classes Vineflower emitted standalone (`org.apache.commons.logging.LogFactory$1..6`, `LogFactoryImpl$1..3`, `SimpleLog$1`, `WeakHashtable$1`). 7,238 inner classes were folded into their outer files. Total source 68,559,465 B.

## 5. Completeness

### 5.1 Per top-level package (source files / bytes)

| Package | Files | Bytes |
|---|---:|---:|
| `com` | 9,562 | 53,084,953 |
| `org` | 1,301 | 8,690,063 |
| `vavi` | 447 | 1,200,700 |
| `javassist` | 253 | 1,274,620 |
| `toxi` | 129 | 365,617 |
| `okhttp3` | 108 | 628,421 |
| `javax` | 92 | 542,436 |
| `net` | 90 | 916,600 |
| `io` | 75 | 160,798 |
| `javazoom` | 65 | 1,235,682 |
| `ch` | 38 | 189,265 |
| `vavix` | 33 | 75,260 |
| `okio` | 31 | 174,362 |
| `co` | 14 | 20,688 |
| **Total** | **12,238** | **68,559,465** |

Under `com` the biggest namespaces are `com.moonsworth` (Lunar's client and libs) and `com.lunarclient` (Apollo etc.), then `com.github`, `com.google`, `com.mxgraph`, `com.eliotlash`.

### 5.2 Classes decompiled OK / failed

- 19,465 classes have output. 19,451 are fully clean.
- 14 classes carry at least one failure (Vineflower error/warning text quoted per class). All are covered by a `javap -p -c` fallback under `%TEMP%\lunar-full-src\_javap\`.

| # | Class | Failure | Fallback |
|---|---|---|---|
| 1 | `com.moonsworth.lunar.client.ui.adqgroibudgrny` | `Method $values ()[Lcom/moonsworth/lunar/client/ui/adqgroibudgrny; ... couldn't be decompiled` (silent - no `$VF` marker in the 2,301-line output) | `_javap\com\moonsworth\lunar\client\ui\adqgroibudgrny.txt` (4,448,112 B) |
| 2 | `com.github.benmanes.caffeine.cache.UnboundedLocalCache` | `Method lambda$toString$0 ... couldn't be written` | `_javap\com\github\benmanes\caffeine\cache\UnboundedLocalCache.txt` |
| 3 | `org.jgrapht.alg.matching.blossom.v5.KolmogorovWeightedPerfectMatching` | `Method lazyComputeDualSolution ... couldn't be decompiled` | `_javap\org\jgrapht\alg\matching\blossom\v5\KolmogorovWeightedPerfectMatching.txt` |
| 4 | `javazoom.jl.decoder.LayerIIIDecoder` | `Method stereo (I)V ... couldn't be decompiled` | `_javap\javazoom\jl\decoder\LayerIIIDecoder.txt` |
| 5 | `javazoom.jl.decoder.HuffCodeTab` | `Method <clinit> ()V ... couldn't be decompiled` | `_javap\javazoom\jl\decoder\HuffCodeTab.txt` |
| 6 | `org.mozilla.universalchardet.prober.sequence.Win1251BulgarianModel` | `ERROR: Class ... couldn't be fully decompiled` plus clinit warning - the only whole-class failure | `_javap\org\mozilla\universalchardet\prober\sequence\Win1251BulgarianModel.txt` |
| 7 | `org.mozilla.universalchardet.prober.sequence.HebrewModel` | `Method <clinit> ()V ... couldn't be decompiled` | `_javap\org\mozilla\universalchardet\prober\sequence\HebrewModel.txt` |
| 8 | `org.mozilla.universalchardet.prober.sequence.GreekModel` | `Method <clinit> ()V ... couldn't be decompiled` | `_javap\org\mozilla\universalchardet\prober\sequence\GreekModel.txt` |
| 9 | `org.mozilla.universalchardet.prober.sequence.CyrillicModel` | `Method <clinit> ()V ... couldn't be decompiled` | `_javap\org\mozilla\universalchardet\prober\sequence\CyrillicModel.txt` |
| 10 | `org.mozilla.universalchardet.prober.sequence.BulgarianModel` | `Method <clinit> ()V ... couldn't be decompiled` | `_javap\org\mozilla\universalchardet\prober\sequence\BulgarianModel.txt` |
| 11 | `org.mozilla.universalchardet.prober.distributionanalysis.GB2312DistributionAnalysis` | `Method <clinit> ()V ... couldn't be decompiled` | `_javap\org\mozilla\universalchardet\prober\distributionanalysis\GB2312DistributionAnalysis.txt` |
| 12 | `org.mozilla.universalchardet.prober.distributionanalysis.EUCTWDistributionAnalysis` | `Method <clinit> ()V ... couldn't be decompiled` | `_javap\org\mozilla\universalchardet\prober\distributionanalysis\EUCTWDistributionAnalysis.txt` |
| 13 | `org.mozilla.universalchardet.prober.distributionanalysis.Big5DistributionAnalysis` | `Method <clinit> ()V ... couldn't be decompiled` | `_javap\org\mozilla\universalchardet\prober\distributionanalysis\Big5DistributionAnalysis.txt` |
| 14 | `org.mozilla.universalchardet.prober.contextanalysis.JapaneseContextAnalysis` | `Method <clinit> ()V ... couldn't be decompiled` | `_javap\org\mozilla\universalchardet\prober\contextanalysis\JapaneseContextAnalysis.txt` |

Failure pattern: 13 of 14 are method-level, and most are `<clinit>` of static lookup tables in third-party charset/decoder code - the decompiled body is missing but every other member of the file is present. Only `Win1251BulgarianModel` failed as a whole class. The one Lunar-owned failure is `$values` in an enum, recoverable from the javap dump.

Notes, not failures.

- `$VF: synthetic class` on two classes: `com.moonsworth.lunar.lib.spzbikqgctnkxa.nmivkxauaxgvxj`, `com.moonsworth.lunar.lib.spzbikqgctnkxa.mvrqodqgzddrnp.pkglsouiddtsvl`.
- `$VF: Could not verify finally blocks...` (decompiled, control flow preserved via a semaphore variable): `com.moonsworth.lunar.client.zbyormkebtwscz.jlwjtrrmspauos.nklwgnrtssklts.xyrvwiaucxzalf`, `com.google.protobuf.MessageSchema`.

### 5.3 Where things live

- Decompiled tree: `%TEMP%\lunar-full-src` (12,238 files, 68,559,465 B) - TEMP only, never in the repo.
- javap fallbacks: `%TEMP%\lunar-full-src\_javap` (14 files).
- Batch logs and markers: `%TEMP%\lb\bNNN\{out.log,err.log,exit.txt}`.
- Extracted class tree: `%TEMP%\lunar-re` (19,465 classes).
- Reproducible from the jar with `%TEMP%\lunar-tools\decompile-all.ps1` then `collect.ps1`; neither script is in the repo.
