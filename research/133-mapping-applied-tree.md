# 133 - The transferred map applied to the full corpus

[LOCAL] Scratch research over `%TEMP%` trees, with `ojbs-decomp` as the tool. No Lunar source enters the repo; this file is the only repo output.

## 1. Commands

```
target\debug\ojbs-decomp.exe srcmap %TEMP%\lunar-full-src %TEMP%\swarm\transfer\lunar-2.23.41.kin --out %TEMP%\lunar-full-src-named-v2 --report %TEMP%\swarm\transfer\apply-report.json
target\debug\ojbs-decomp.exe index %TEMP%\lunar-full-src-named-v2 --out %TEMP%\lunar-index-v2.bin
target\debug\ojbs-decomp.exe search --index %TEMP%\lunar-index-v2.bin --class <NAME>
python %TEMP%\swarm\transfer\member_transfer.py
target\debug\ojbs-decomp.exe srcmap %TEMP%\lunar-full-src %TEMP%\swarm\transfer\combined-v2.tsrg --out %TEMP%\lunar-full-src-named-v3 --report %TEMP%\swarm\transfer\apply-report-members.json
```

`target\release\ojbs-decomp.exe` is stale (no `srcmap` subcommand); the debug binary built from `crates/ojbs-decomp` was used throughout.

## 2. Class transfer counts

| Metric | Value |
|---|---:|
| Files read / written | 12,252 / 12,252 |
| Files renamed | **1,415** |
| Classes in the rebuilt index | 12,238 |
| Index size | 13,365,643 bytes (`%TEMP%\lunar-index-v2.bin`) |
| Distinct identifiers rewritten | 31,431 across 2,832 files |
| Collisions | **0** |
| Ambiguous members left untouched | **0** |

The `.kin` carries 806 class entries (523 full renames + 283 package-context), but 1,415 files moved because an entry's package context moves every class that shares it, and class references in file bodies are rewritten as well as the file's own name.

Top rewritten identifiers:

| Obfuscated | Named | Count |
|---|---|---:|
| `xbypqowvbvnpmq` | `ToggleOption` | 3,955 |
| `gzexorphvgcbmi` | `ClientOption` | 2,122 |
| `tywypacxvzklnav` | `ColorOption` | 1,423 |
| `dzosuptqmkgobt` | `ItemStackBridge` | 1,184 |
| `com.moonsworth.lunar.client.util.Ref` | `com.moonsworth.lunar.client.util.net.Ref` | 825 |

## 3. Unresolved

Nothing is unresolved inside the tool run - 0 collisions, 0 ambiguous members. What the map itself does not cover, from `research/130-mapping-transfer.md`:

- 183 corpus classes (and 183 named classes) have no pair; 71 of the named ones are readable, dominated by `Bridge*` one-to-three-member shells.
- 462 matched pairs have an obfuscated target leaf and were deliberately not emitted; 4 candidate pairs were rejected by the margin rule.
- 293 identity anchors are structurally empty (score < 0.30).

## 4. Spot queries

`search --index %TEMP%\lunar-index-v2.bin --class <NAME>`:

| Query | Result |
|---|---|
| `HudElementBase` | 1 hit - `com/moonsworth/lunar/client/ui/hud/HudElementBase.java`, implements `MovableHudElement` |
| `MovableHudElement` | 2 hits - the interface and `MovableHudElementImpl` |
| `CosmeticManager` | 1 hit - `com/moonsworth/lunar/client/cosmetics/CosmeticManager.java` |
| `ApolloModSettingsBridge` | 1 hit - `com/moonsworth/lunar/client/network/apollo/ApolloModSettingsBridge.java`, extends `OptionsImpl` |
| `ModSettingApolloHandler` | 1 hit - `com/moonsworth/lunar/client/network/apollo/ModSettingApolloHandler.java` |

Negative findings: `ModManager` and `KeyBindManager` return 0 hits. `research/lunar-map/modules.md` and `config-options-keybinds.md` name their obfuscated owners (`ymcojylhbgyccw`, `bhpewoijxhvutg.jerkmdnjhrjkte.dsplnkhucshlpu`), which the 2.22.35 transfer did not pair. 505 of the 792 distinct mapped simple names appear in `research/lunar-map` docs.

## 5. Member-name transfer

`%TEMP%\swarm\transfer\member_transfer.py` (scratch) re-parses both sides of every matched pair (12,055: 10,787 identity + 1,268 structural), fingerprints each member by normalized descriptor plus, for methods, the multiset of string literals in its body, and transfers only fingerprints that are unique on both sides.

| Metric | Value |
|---|---:|
| Class pairs scanned | 12,055 |
| Classes that gained member rows | 271 |
| Fields transferred | **49** |
| Methods transferred | **263** |
| Member rows total | 312 |
| Field fingerprints non-unique on both sides | 5,265 |
| Method fingerprints non-unique on both sides | 18,099 |

Artifacts: `members-v2.tsrg` (class + member rows) and `members-v2.json` (every row with obf/named owner, descriptor and the two member names).

Spot checks (5 of 312):

| Kind | Row |
|---|---|
| field | `ChatCommandAliases` - `nlsjhkzigxdwde` -> `JsonConfigurable`; the named file imports `com.moonsworth.lunar.client.config.option.JsonConfigurable` and an inner class implements it |
| field | `SkyblockGemstoneProfit` - `gicvkbpdmuwwmv` -> `HudComponentSettings` |
| field | `WeatherChanger` - `zjwodbnplscerm` -> `OptionEnumValue`; the named file's enum implements `OptionEnumValue` |
| method | `SkyblockSpiderDenRainHud` - `niusvqnynfzrkl(#)#` -> constructor `SkyblockSpiderDenRainHud`; the named file declares `public SkyblockSpiderDenRainHud(wornklrrxfmabw var1)` |
| method | `SkyblockFishingBaitHud` - `wpeesaahsqcyym(#)#` -> constructor `SkyblockFishingBaitHud` |

Applying the member rows on top of the class map (`combined-v2.tsrg`, 806 class lines + 312 member rows) rewrote 33,854 identifiers versus 31,431 without members (**+2,423**) with 0 ambiguous members and 0 collisions.

## 6. Limitations

- Member transfer covers only 312 rows. Most members are overloads or share descriptors with siblings; requiring a fingerprint unique on both sides throws away the majority (5,265 field and 18,099 method fingerprints were non-unique on both sides).
- Constructors dominate the method rows. Ordinary methods with identical descriptors and no distinguishing string constant cannot be paired this way.
- Source-level parsing: member types come from Vineflower text, not bytecode descriptors. Generic erasure and varargs are handled, but annotations and multi-line declarations are approximated.
- The `.kin` is the only input the tool's native writer targets; members travel as TSRG. Through that text round-trip one of 806 class entries (`.../ambxgbwmktoiiy/ihprdlpxbuanbj` -> `SettingsScreen`) had its class declaration renamed but its file not moved (1,414 path renames vs 1,415 with the `.kin`). Inner-class nesting is flattened in TSRG, which is the likely cause; the `.kin` path stays canonical.
- `srcmap` renames a member name only when every mapping row for it agrees; member rows from one class can be dropped by a disagreement in another, which is why the +2,423 is lower than 312 rows times their occurrence counts.
- Names are 2.22.35 Reversal names applied to a 2.23.41 corpus: correct where classes are stable, stale where the build moved a class between releases.
