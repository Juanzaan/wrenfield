# Lunar corpus map - modules

Area: the module framework of Lunar Client 2.23.41 (module base, registry, lifecycle,
options, HUD elements, categories, persistence) plus every class that extends the
module base. One new file only; nothing else in the repo was touched.

## How the classes were found

Sources: `%TEMP%\lunar-re` (extracted `lunar.jar` class files), `%TEMP%\lunar-full-src`
(decompiled tree, 6,239 of the ~19.5k class files), `%TEMP%\swarm\web\Lunar-Client-Reversal`
(readable 2.22.35 tree) and dossiers 21, 57, 61, 81.

1. **Anchors from the dossiers.** Doc 21 already names the 2.22.35 core
   (`rryjgwqvmdohei` = module base, `wlqmpowqqreyyo` = module contract,
   `fffhzjqphggrtu` = HUD element base, `pvwphlfjzuztll` = anchor enum, option
   package `muykmylajrcgzz`, ...). The 2.23.41 jar keeps the same names for the core ones
   checked, verified with `javap`.
2. **Superclass walk.** `rg "extends rryjgwqvmdohei"` over the decompiled tree, then a
   constant-pool grep (`szqtukmelnhzeu/rryjgwqvmdohei`) over every class file: 471
   classes reference the base, 456 declare it as their direct superclass. Multi-level
   children were folded in.
3. **Id extraction.** For each module class, `javap -c` on `getId()` reads the literal
   the method returns (`return "FPS"` in bytecode is `ldc // String FPS; areturn`).
   441 of the 456 subclasses yield a literal id; 429 are well-formed ids and 425 are
   unique (REWIND_HANDLERS appears 5x); 15 have no literal id (abstract bases or
   computed ids).
4. **Reversal join.** Module ids are upper-case in 2.23.41 and in the 176-module Reversal
   catalogue, so the join is exact string equality: 156 classes join, covering 152 of
   176 named Reversal modules.
5. **Framework matching.** Each candidate class was classified from its `javap` header
   (superclass, interfaces, field and method descriptors) and its constant pool
   (surviving literals such as `mods.json`, `panelIndex`, `AbstractFeature#loadFromFile
   failed`, `ModManager#updateContext failed`, `FeatureDetails cannot be built directly`,
   `You are only allowed to set modules once!`, `Dynamic Listener`). A Reversal name is
   only claimed when the structure and the surviving strings agree.

**Decompiled count: 0 new.** Classes present in the existing decompiled tree were read
there; the rest were classified from `javap` headers and constant pools. No vineflower
run was needed.

Limits: the decompiled tree is partial, so the module count is a floor taken from class
files; 15 module subclasses have no literal id (abstract bases / computed ids); 14 Reversal
modules have no 2.23.41 id twin (renamed or removed); role guesses for classes with no
Reversal twin are tagged INFERRED.

## 1. Module framework core (`szqtukmelnhzeu`)

| obf class | role | evidence | Reversal match | confidence |
|---|---|---|---|---|
| `rryjgwqvmdohei` | module base | abstract; implements `wlqmpowqqreyyo` + event owner + json config; fields `enabled`, options, child cache; literals `mods/<id>.json`, `icons/features/<a>-<b>.png`, `Loaded File: [%s]`, `AbstractFeature#loadFromFile failed`; `load`, `djjzrttvgwvcss`, `updateEnabled`, `biyhegalkxkgxk` | `AbstractFeature` | LOCAL |
| `wlqmpowqqreyyo` | module contract | interface; `getId`, `isEnabled`, `updateEnabled`, `attach`, `detach`, `getChildren`; extends the json + trait + settings interfaces | `Framework7Extension` | LOCAL |
| `idxrkmcjacbvqj` | feature lifecycle + event dispatcher | implements `iqhqbbhellicit`/`fbnjfuvqcvozev`; `attach`/`detach`/`handle`/`nkfxahdhmiupgy`; literals `enabled`, `disabled`, `[ServerIntegration]`; command dispatch | `FeatureLifecycleManager` | LOCAL |
| `rigkhzgayypqgv` | child feature registry | implements `JsonConfigurable` + registry `<module>`; load/save, `priority`, attach/detach, config migration (`hemirtpjontkti`) | `FeatureChildren` | LOCAL |
| `vcpaphjctnfutn` | trait registry constants (global `Framework`) | 21 static `TraitType` fields: HUD registry `lkslfrrzcsmmci`, children `rkbyfcrbylobpv`, enabled `liacxikqtzqtvh`; trait name literals children/enabled/index/panel/page/events/details/options/display | `Framework` | LOCAL |
| `kdwscsvtdwvidp` | enabled-state interface | `isEnabled`/`setEnabled`; nested trait key `nomimcaliubnao` | `ModEnabledState` | LOCAL |
| `dpfuzdeitxkret` | unlockable enabled state | implements `ModEnabledState` + `JsonConfigurable`; literal `unlock`; delegates to a wrapped state | `UnlockableFeature` | LOCAL |
| `zxjzfqlurwveoo` | persisted enabled option | extends `tebjfldhbecizk`; literal `enabled`; `update`, `load`, `djjzrttvgwvcss`, `priority` | `EnabledOption` | INFERRED |
| `tebjfldhbecizk` | mutable enabled state | `isEnabled`/`setEnabled`/`reset`/`update` | `ModEnabledState` impl | INFERRED |
| `gmmmkjvowutaeb` | enabled-state variant | implements `ModEnabledState`; nested state enum | `ModEnabledState` impl | INFERRED |
| `qhkafmgvsuvddg` | fixed enabled state | implements `ModEnabledState`; literals `empty`, `isValue` | `ModEnabledState` impl | INFERRED |
| `yjqwljqczuyphb` | feature load-state enum | constants `CONSTRUCTOR`, `INITIALIZED`, `COMPLETE`; trait `qnjzswpukjocyu` is `Framework.field8` load_state | `FrameworkType` | LOCAL |
| `yjyxzioyjhaefa` | feature details | `languagePath`, categories, aliases; `getName`/`getDescription`; `toString` = `FeatureDetails(languagePath=..., categories=..., aliases=..., originalAuthors=..., isVanilla=..., allowsKeybind=..., listed=...)` | `FeatureDetails` | LOCAL |
| `xjrlamgvdxjjag` | dynamic feature details | extends `yjyxzioyjhaefa`; overrides name/description with suppliers | `DynamicFeatureDetails` | LOCAL |
| `yjyxzioyjhaefa$wghyemzgiixttf` | feature-details builder contract | builder interface | `FeatureDetails.Builder` | LOCAL |
| `yjyxzioyjhaefa$aoksjtfxvhabgm` | feature-details builder impl | literal `FeatureDetails cannot be built directly, use build(Feature)!` | `FeatureDetails.Builder` impl | LOCAL |
| `ksgosktpkefgzu` | mod category | implements the translatable interface; literals `categories`, `server`, `mechanic`, `none`; `getLanguagePath` | `ModCategory` | LOCAL |
| `tnzduybazfuqkl` | feature toggle keybind | literals `toggle`, `toggleKeybindName`, `modToggleEnabled`, `modToggleDisabled`, `clashesListToReadable` | `FeatureToggleKeybind` | LOCAL |
| `ymcojylhbgyccw` | mod manager | `Iterable<module>`; literals `ModManager#updateContext failed for <id>`, `mods.json`, `staff_mods.json`; `setEnabled`, `init`, lookup by id | `ModsSettings` (ModManager) | LOCAL |
| `dbnrbvextshfgj` | mods.json IO helper | `mods.json` in constant pool, same persistence package | `ModsSettings` | INFERRED |
| `crpfbfrubuiwoh` | mod search index | two string lists; `khynwwslwrnsnk(module)`; `toLowerCase`/`startsWith` | `FeatureIndex` | LOCAL |
| `irzdhgishlfjks` | dependent enable condition | factories `(feature, predicate)` / negated; drives `updateEnabled`; literal `COMPLETE` | `DynamicCondition` | INFERRED |
| `mnecqvfdkgbhky` | dependent enable condition (mutable) | ctor `(feature, predicate)`; `agvrqsszbpkmyy(boolean)` | `ModCondition` | INFERRED |
| `lujtiudfpigflf` | enabled predicate | single `isEnabled()` method | `EnabledCondition` | INFERRED |
| `xkmnnyvdvwrhmi` | mod support data/builder | literals `You are only allowed to set modules once!`, `setFlipped`; nested Data types | `ModSupport` | LOCAL |
| `ukefiuieogsqmh` | dynamic listener debug mod | extends module base; literals `Dynamic Listener`, `enabledColor`, `disabledColor` | `DynamiclistenerDebugMod` | LOCAL |
| `fxusgpcgbaixqy` | HUD position data | `x`, `y`, `panelIndex`; loads/saves `panelIndex` only when non-zero | `HudElementPosition` | INFERRED |
| `tzskkmbmoccpcm` | keybind JSON config | loads/saves a `keybinds` object | `KeybindSettings` | INFERRED |
| `dkglwlxbrjglnf` | per-mod metadata | `seen`, `lastModified`, `favorite`, `font` suppliers | `ModMetadata` | INFERRED |
| `pvuffyrkqffubb` | HUD data interface | implemented by `fxusgpcgbaixqy` | `HudElementData` | INFERRED |
| `puvcbrhkvfoofp` | trait descriptor family | extends `qzdzeaizbrcmwo<builder>`; ~13 enum-like implementors | unresolved | LOW |

## 2. Option system (`muykmylajrcgzz`)

Option types are named from their generic base in the `javap` header and cross-checked
against the `OptionFactory` methods that return them (`kipwevwasurnyo`).

| obf class | role | evidence | Reversal match | confidence |
|---|---|---|---|---|
| `gzexorphvgcbmi` | client option contract | interface; extends `JsonConfigurable`, trait host/mutator, cloneable, `yczowkfdmbvtvz<option,T>` | `ClientOption` | LOCAL |
| `gsyqlcjuwlsfny` | abstract option base | implements the option contract + translatable + json | `AbstractOption` | LOCAL |
| `acjtghpbeqrpuh` | abstract boolean option | extends option base typed `Boolean` | `AbstractBooleanOption` | LOCAL |
| `xbypqowvbvnpmq` | toggle option | extends boolean option base; factory `dsjlagujppzzwv` | `ToggleOption` | LOCAL |
| `mxtdclzqegfzwg` | abstract float option | extends option base typed `Float` | `AbstractFloatOption` | LOCAL |
| `bliqayoonqoiaz` | float option | extends float base; factory `lzxdyrcyiepvqb` | `FloatOption` | LOCAL |
| `xdozniwontvxxw` | abstract double option | extends option base typed `Double` | `AbstractDoubleOption` | LOCAL |
| `pmrvhbgmjjkerz` | double option | extends double base; factory `fgksbokshwfjpk` | `DoubleOption` | LOCAL |
| `fttmpkfbhqeuyr` | abstract integer option | extends option base typed `Integer` | `AbstractIntegerOption` | LOCAL |
| `wufoihhfnbgyvf` | integer option | extends integer base; factory `zuuujeimgxypgs` | `IntegerOption` | LOCAL |
| `bjahlgovwtlugm` | abstract long option | extends option base typed `Long` | `AbstractLongOption` | LOCAL |
| `ouypewgvqmqxoi` | long option | extends long base; factory `ozzexdiuylttpa` | `LongOption` | LOCAL |
| `aynbpxlwfnocym` | abstract byte option | extends option base typed `Byte` | `AbstractByteOption` | LOCAL |
| `nigltqpjheslmr` | byte option | extends byte base; factory `ctbfccmzzqomgr` | `ByteOption` | LOCAL |
| `oviozamaoiqyio` | abstract short option | extends option base typed `Short` | `AbstractShortOption` | LOCAL |
| `vyfeimubnwnlxv` | short option | extends short base; factory `cuvnodhzpnvqrc` | `ShortOption` | LOCAL |
| `mptyhmccliabmt` | enum option | generic `<T extends Enum<T> & zjwodbnplscerm>`; factories `hqsbgouzcowalf` / `wkelbfqedvptfg` | `EnumOption` | LOCAL |
| `plidiellqmgeic` | tri-state option | extends enum option over `ikmnijgdwotoca` (FALSE/DEFAULT/TRUE) | `TriStateOption` | LOCAL |
| `cvxzwmhgrlnypq` | abstract keybind option | extends value option, implements `effhmjhagounra` | `AbstractKeybindOption` | LOCAL |
| `rghasejmfutemn` | simple keybind option | extends keybind base over `fajrokncsieayj`; factory `rayqfkjsqwteem` | `SimpleKeybindOption` | LOCAL |
| `wdsjuweixzradp` | modifier keybind option | extends keybind base over Minecraft `KeyBinding`; factory `opvjeoyqrhfqnm` | `ModifierKeybindOption` | LOCAL |
| `fajrokncsieayj` | key combo value | key + ctrl/shift/alt flags | `KeyCombo` | LOCAL |
| `tywpacxvzklnav` | colour option | extends integer option; implements colour interfaces; factory `tfsrkncwbcwefm` | `ColorOption` | LOCAL |
| `ranlfwcvghxttd` | multi-select option | extends value option typed `Set<String>`; factory `grdzmryiucwhwj` | `MultiSelectOption` | LOCAL |
| `qintxgtpbzfawc` | item-select option | extends multi-select; factory `ghidofsbpszqvt` | `ItemSelectOption` | LOCAL |
| `berwvweoizffyj` | list option | extends value option typed `List<T>`; factories `kfxafawmqxctgw`..`ngosikglcpzrlc` | `ListOption` | LOCAL |
| `qzlqkorkftnjav` | set option | extends value option typed `Set<V>`; factory `nlezrlmisxogri` | `SetOption` | LOCAL |
| `yqmkoozvtkiovi` | map option | extends value option typed `Map<K,V>`; factory `hzkmgepaavbdnb` | `MapOption` | LOCAL |
| `yfatypbqllqzre` | multi-number option | extends value option typed `List<T extends Number>`; factories `xjvgekkqbmpvve`..`voztzecmwhgbcm` | `MultiNumberOption` | LOCAL |
| `xhplxvmxynmqhn` | text option | generic `T` value option; factory `pnsubfslcljigc` | `TextOption` | INFERRED |
| `kipwevwasurnyo` | option factory | static builders for every option type above | `OptionFactory` | LOCAL |
| `nlsjhkzigxdwde` | json configurable contract | `load` / `djjzrttvgwvcss` | `JsonConfigurable` | INFERRED |
| `zjwodbnplscerm` | enum-value contract | enum id interface used by enum options | `OptionEnumValue` | LOCAL |

## 3. HUD element system (`bxnpicdzzudabz`)

| obf class | role | evidence | Reversal match | confidence |
|---|---|---|---|---|
| `qmxysybkamgmac` | movable HUD element contract | `getX/Y/Width/Height`, scale, anchor get/set, properties json, render, recompute from mouse rect | `MovableHudElement` | LOCAL |
| `fffhzjqphggrtu` | HUD element base | abstract; implements the contract; fields x/y/width/height, anchor current/default, scale + position options; anchor origin/pivot maths | `HudElementBase` | LOCAL |
| `pvwphlfjzuztll` | HUD anchor enum | 10 constants TOP_LEFT..BOTTOM_RIGHT; `PAD`, `BOTTOM_CENTER_REACH`; origin/pivot helpers | `HudAnchor` | LOCAL |
| `qcrqzatktkaicr` | HUD module contract | extends module contract; `wrsxkgbiqrrgwi()` returns a HUD element; `unlock()`; three default hook methods | HUD feature interface (exact name unresolved) | INFERRED |
| `zrdnggrxntpeoa` | HUD element factory | called from the PLAYTIME constructor with x/y/anchor/size/renderer | `HudElementFactory` | INFERRED |
| `pzcrjembbczauf` | HUD element default sizes | `ldyzgoplpoaqcn(10, 18, 22, 60, 80, 120)` | `HudElementSize` | INFERRED |
| `yuukmisiqcsgmu` | HUD element builder | `kuclqcstuizvpd().eoqfmqczrtbemy(false).jpcfwuoywrduhe()` | `HudElementBuilder` | INFERRED |

## 4. Module subclasses (456 classes)

Every class whose superclass chain reaches `rryjgwqvmdohei`, grouped by jar package
family. Full per-class rows live in the id join; examples show `ID=class`.

| family (package under `...szqtukmelnhzeu.nfqkzzifmvsonp`) | count | examples |
|---|---:|---|
| `hqqfknkxowrwov` (core mod collection; 220 under `ivmkrtebtmitip`) | 245 | mostly internal child mods, few ids in the Reversal catalogue |
| `vjmlmvvwvmyuts` | 25 | TURBO_RENDERING_DEBUG_MOD=TurboRenderingDebugMod, COSMETIC_DEBUG_MOD=CosmeticDebugMod, SETTINGS_OVERRIDE_DEBUG=SettingsOverrideDebug |
| `dpluyuehzoaanj` | 11 | INVENTORY_MOD=InventoryMods, INVENTORY_HUD=InventoryHud, SLOT_BINDING=SlotBinding |
| `criahtmvtyfpbk` | 8 | REWIND_HANDLERS=RewindRenderQueue (5x), REWIND_RECORDING_INDICATOR_CHILD=RewindRecordingIndicator |
| `iuribgnvrjlohh` | 6 | CHAT=Chat, CHAT_COMMAND_ALIASES_CHILD=ChatCommandAliases |
| `uaebbnzervpafu` | 5 | HYPIXEL_BEDWARS=HypixelBedwars, HYPIXEL_BEDWARS_TEAM_DISPLAY_CHILD=HypixelBedwarsTeamDisplay |
| `pcbqcabpmiaudm` | 5 | ONE_SEVEN_ITEMS_LEGACY=OneSevenItemsLegacy, ONE_SEVEN_ANIMATIONS_LEGACY=OneSevenAnimationsLegacy |
| `ekrywjljthmaqc` | 4 | KNOCKBACK_JUMP_TIMING=KnockbackJumpTiming, KNOCKBACK_STATS=KnockbackStats, KNOCKBACK_GROUND_GRAPH=KnockbackGroundGraph |
| `zfbgvnqqbdowwi` | 4 | HELD_ITEM_ANIMATIONS=HeldItemAnimations, CUSTOM_DROPPED_ITEMS=CustomDroppedItems |
| `ogfqushcdmvqdh` | 3 | ARMORSTATUS=Armorstatus, ARMORSTATUS_BARS_CHILD, ARMORSTATUS_PROTECTION_CHILD |
| `phthzboijltadx` | 3 | PING=Ping, PING_NAMETAG=PingNametag, PING_HUD=PingHud |
| `bjxfceymkxzugs` / `gcowwmhbccusmj` / `kcafpybarszhjn` / `ddcuddjayxtpib` / other small families | 2 each | STAFF_XRAY=StaffXray, PACK_DISPLAY=PackDisplay, TOGGLE_SNEAK=ToggleSneak, SATURATION=Saturation |
| named samples across families | | FPS=hadjrtjisvdgqk, CPS=wjmcbencrjuuwo, CLOCK=deipurofucbldj, MEMORY=mgrcfmypzbujdx, SCOREBOARD=gtsytwlbifmrwl, POTION_EFFECTS=nxxqogfaoiumpj, KEYSTROKES=qbktdjeawytlvh, HITBOX=vdwgtswtmzzenu, ZOOM=wuiytmnjhcvdxn, COMBO=taikdofidwjfgo, CROSSHAIR=qrzpyzyoqsnkez |

Join results by Reversal category: render 50, misc 50, hud 26, combat 18,
movement 6, player 6. 14 Reversal modules have no id twin in 2.23.41
(KILLSOUNDENTRY, COORDINATESHUDENTRY, F3DISPLAYMODULE, ITEMCOUNTERELEMENT,
STOPWATCHCOUNTER, STOPWATCHTIMER, COMPANION_DEBUG, GECKOLIB_DEBUG_MOD,
HYPIXEL_BEDWARS_STATS_CHILD, TURBO_GROUP_REBUILDS_CHILD_HUD_MOD, CROSSHAIRSTYLE,
HEIGHTLIMITPROFILE, PARTICLESTYLE, SHULKER_PREVIEW).

## Counts

- Classes mapped: **71** framework/option/HUD classes in the tables above, plus **456**
  module subclasses (441 with a literal id, 429 well-formed ids, 425 unique, 156 joined
  to 152 named Reversal modules).
- Confidence: **high (LOCAL) 52**, **medium (INFERRED) 18**, **low 1** for the framework
  tables; module subclasses are LOCAL for class and id, INFERRED for any role beyond the
  id.
- Decompiled: **0** new classes (used the existing decompiled tree; `javap` headers and
  constant pools for all others).

## JSON index

```json
[
  {"obf":"rryjgwqvmdohei","role":"module base","evidence":"abstract; implements module contract; enabled/options/children; mods/<id>.json; AbstractFeature#loadFromFile failed","reversal":"AbstractFeature","confidence":"LOCAL"},
  {"obf":"wlqmpowqqreyyo","role":"module contract","evidence":"interface; getId/isEnabled/updateEnabled/attach/detach/getChildren","reversal":"Framework7Extension","confidence":"LOCAL"},
  {"obf":"idxrkmcjacbvqj","role":"feature lifecycle and event dispatcher","evidence":"attach/detach/handle; enabled/disabled/[ServerIntegration]; command dispatch","reversal":"FeatureLifecycleManager","confidence":"LOCAL"},
  {"obf":"rigkhzgayypqgv","role":"child feature registry","evidence":"JsonConfigurable + registry<module>; load/save; priority; version migration","reversal":"FeatureChildren","confidence":"LOCAL"},
  {"obf":"vcpaphjctnfutn","role":"trait registry constants (Framework)","evidence":"21 static TraitType fields; hud registry lkslfrrzcsmmci; children rkbyfcrbylobpv; enabled liacxikqtzqtvh","reversal":"Framework","confidence":"LOCAL"},
  {"obf":"kdwscsvtdwvidp","role":"enabled-state interface","evidence":"isEnabled/setEnabled; nested trait key nomimcaliubnao","reversal":"ModEnabledState","confidence":"LOCAL"},
  {"obf":"dpfuzdeitxkret","role":"unlockable enabled state","evidence":"implements ModEnabledState+JsonConfigurable; unlock; delegates","reversal":"UnlockableFeature","confidence":"LOCAL"},
  {"obf":"zxjzfqlurwveoo","role":"persisted enabled option","evidence":"extends tebjfldhbecizk; enabled; update/load/save/priority","reversal":"EnabledOption","confidence":"INFERRED"},
  {"obf":"tebjfldhbecizk","role":"mutable enabled state","evidence":"isEnabled/setEnabled/reset/update","reversal":"ModEnabledState impl","confidence":"INFERRED"},
  {"obf":"gmmmkjvowutaeb","role":"enabled-state variant","evidence":"implements ModEnabledState; nested state enum","reversal":"ModEnabledState impl","confidence":"INFERRED"},
  {"obf":"qhkafmgvsuvddg","role":"fixed enabled state","evidence":"implements ModEnabledState; empty/isValue","reversal":"ModEnabledState impl","confidence":"INFERRED"},
  {"obf":"yjqwljqczuyphb","role":"feature load-state enum","evidence":"CONSTRUCTOR, INITIALIZED, COMPLETE; trait qnjzswpukjocyu is Framework.field8 load_state","reversal":"FrameworkType","confidence":"LOCAL"},
  {"obf":"yjyxzioyjhaefa","role":"feature details","evidence":"languagePath/categories/aliases; getName/getDescription; FeatureDetails(languagePath=...)","reversal":"FeatureDetails","confidence":"LOCAL"},
  {"obf":"xjrlamgvdxjjag","role":"dynamic feature details","evidence":"extends FeatureDetails; supplier-backed name/description","reversal":"DynamicFeatureDetails","confidence":"LOCAL"},
  {"obf":"yjyxzioyjhaefa$wghyemzgiixttf","role":"feature-details builder contract","evidence":"builder interface","reversal":"FeatureDetails.Builder","confidence":"LOCAL"},
  {"obf":"yjyxzioyjhaefa$aoksjtfxvhabgm","role":"feature-details builder impl","evidence":"FeatureDetails cannot be built directly, use build(Feature)!","reversal":"FeatureDetails.Builder impl","confidence":"LOCAL"},
  {"obf":"ksgosktpkefgzu","role":"mod category","evidence":"translatable; categories/server/mechanic/none; getLanguagePath","reversal":"ModCategory","confidence":"LOCAL"},
  {"obf":"tnzduybazfuqkl","role":"feature toggle keybind","evidence":"toggle; toggleKeybindName; modToggleEnabled/Disabled; clashesListToReadable","reversal":"FeatureToggleKeybind","confidence":"LOCAL"},
  {"obf":"ymcojylhbgyccw","role":"mod manager","evidence":"Iterable<module>; ModManager#updateContext failed for <id>; mods.json; staff_mods.json; setEnabled/init","reversal":"ModsSettings (ModManager)","confidence":"LOCAL"},
  {"obf":"dbnrbvextshfgj","role":"mods.json IO helper","evidence":"mods.json constant; same persistence package","reversal":"ModsSettings","confidence":"INFERRED"},
  {"obf":"crpfbfrubuiwoh","role":"mod search index","evidence":"two string lists; khynwwslwrnsnk(module); toLowerCase/startsWith","reversal":"FeatureIndex","confidence":"LOCAL"},
  {"obf":"irzdhgishlfjks","role":"dependent enable condition","evidence":"factories (feature,predicate)/negated; drives updateEnabled; COMPLETE","reversal":"DynamicCondition","confidence":"INFERRED"},
  {"obf":"mnecqvfdkgbhky","role":"dependent enable condition (mutable)","evidence":"ctor(feature,predicate); agvrqsszbpkmyy(boolean)","reversal":"ModCondition","confidence":"INFERRED"},
  {"obf":"lujtiudfpigflf","role":"enabled predicate","evidence":"single isEnabled() method","reversal":"EnabledCondition","confidence":"INFERRED"},
  {"obf":"xkmnnyvdvwrhmi","role":"mod support data/builder","evidence":"You are only allowed to set modules once!; setFlipped; nested Data types","reversal":"ModSupport","confidence":"LOCAL"},
  {"obf":"ukefiuieogsqmh","role":"dynamic listener debug mod","evidence":"extends module base; Dynamic Listener; enabledColor/disabledColor","reversal":"DynamiclistenerDebugMod","confidence":"LOCAL"},
  {"obf":"fxusgpcgbaixqy","role":"HUD position data","evidence":"x/y/panelIndex fields; saves panelIndex only when non-zero","reversal":"HudElementPosition","confidence":"INFERRED"},
  {"obf":"tzskkmbmoccpcm","role":"keybind JSON config","evidence":"keybinds object load/save","reversal":"KeybindSettings","confidence":"INFERRED"},
  {"obf":"dkglwlxbrjglnf","role":"per-mod metadata","evidence":"seen/lastModified/favorite/font suppliers","reversal":"ModMetadata","confidence":"INFERRED"},
  {"obf":"pvuffyrkqffubb","role":"HUD data interface","evidence":"implemented by fxusgpcgbaixqy","reversal":"HudElementData","confidence":"INFERRED"},
  {"obf":"puvcbrhkvfoofp","role":"trait descriptor family","evidence":"extends qzdzeaizbrcmwo<builder>; ~13 enum-like implementors","reversal":"unresolved","confidence":"LOW"},
  {"obf":"gzexorphvgcbmi","role":"client option contract","evidence":"interface; JsonConfigurable; trait host/mutator; yczowkfdmbvtvz<option,T>","reversal":"ClientOption","confidence":"LOCAL"},
  {"obf":"gsyqlcjuwlsfny","role":"abstract option base","evidence":"implements option contract + translatable + json","reversal":"AbstractOption","confidence":"LOCAL"},
  {"obf":"acjtghpbeqrpuh","role":"abstract boolean option","evidence":"extends option base typed Boolean","reversal":"AbstractBooleanOption","confidence":"LOCAL"},
  {"obf":"xbypqowvbvnpmq","role":"toggle option","evidence":"extends boolean base; factory dsjlagujppzzwv","reversal":"ToggleOption","confidence":"LOCAL"},
  {"obf":"mxtdclzqegfzwg","role":"abstract float option","evidence":"extends option base typed Float","reversal":"AbstractFloatOption","confidence":"LOCAL"},
  {"obf":"bliqayoonqoiaz","role":"float option","evidence":"extends float base; factory lzxdyrcyiepvqb","reversal":"FloatOption","confidence":"LOCAL"},
  {"obf":"xdozniwontvxxw","role":"abstract double option","evidence":"extends option base typed Double","reversal":"AbstractDoubleOption","confidence":"LOCAL"},
  {"obf":"pmrvhbgmjjkerz","role":"double option","evidence":"extends double base; factory fgksbokshwfjpk","reversal":"DoubleOption","confidence":"LOCAL"},
  {"obf":"fttmpkfbhqeuyr","role":"abstract integer option","evidence":"extends option base typed Integer","reversal":"AbstractIntegerOption","confidence":"LOCAL"},
  {"obf":"wufoihhfnbgyvf","role":"integer option","evidence":"extends integer base; factory zuuujeimgxypgs","reversal":"IntegerOption","confidence":"LOCAL"},
  {"obf":"bjahlgovwtlugm","role":"abstract long option","evidence":"extends option base typed Long","reversal":"AbstractLongOption","confidence":"LOCAL"},
  {"obf":"ouypewgvqmqxoi","role":"long option","evidence":"extends long base; factory ozzexdiuylttpa","reversal":"LongOption","confidence":"LOCAL"},
  {"obf":"aynbpxlwfnocym","role":"abstract byte option","evidence":"extends option base typed Byte","reversal":"AbstractByteOption","confidence":"LOCAL"},
  {"obf":"nigltqpjheslmr","role":"byte option","evidence":"extends byte base; factory ctbfccmzzqomgr","reversal":"ByteOption","confidence":"LOCAL"},
  {"obf":"oviozamaoiqyio","role":"abstract short option","evidence":"extends option base typed Short","reversal":"AbstractShortOption","confidence":"LOCAL"},
  {"obf":"vyfeimubnwnlxv","role":"short option","evidence":"extends short base; factory cuvnodhzpnvqrc","reversal":"ShortOption","confidence":"LOCAL"},
  {"obf":"mptyhmccliabmt","role":"enum option","evidence":"generic <T extends Enum<T> & zjwodbnplscerm>; factories hqsbgouzcowalf/wkelbfqedvptfg","reversal":"EnumOption","confidence":"LOCAL"},
  {"obf":"plidiellqmgeic","role":"tri-state option","evidence":"extends enum option over ikmnijgdwotoca (FALSE/DEFAULT/TRUE)","reversal":"TriStateOption","confidence":"LOCAL"},
  {"obf":"cvxzwmhgrlnypq","role":"abstract keybind option","evidence":"extends value option; implements effhmjhagounra","reversal":"AbstractKeybindOption","confidence":"LOCAL"},
  {"obf":"rghasejmfutemn","role":"simple keybind option","evidence":"extends keybind base over fajrokncsieayj; factory rayqfkjsqwteem","reversal":"SimpleKeybindOption","confidence":"LOCAL"},
  {"obf":"wdsjuweixzradp","role":"modifier keybind option","evidence":"extends keybind base over Minecraft KeyBinding; factory opvjeoyqrhfqnm","reversal":"ModifierKeybindOption","confidence":"LOCAL"},
  {"obf":"fajrokncsieayj","role":"key combo value","evidence":"key + ctrl/shift/alt flags","reversal":"KeyCombo","confidence":"LOCAL"},
  {"obf":"tywpacxvzklnav","role":"colour option","evidence":"extends integer option; colour interfaces; factory tfsrkncwbcwefm","reversal":"ColorOption","confidence":"LOCAL"},
  {"obf":"ranlfwcvghxttd","role":"multi-select option","evidence":"value option typed Set<String>; factory grdzmryiucwhwj","reversal":"MultiSelectOption","confidence":"LOCAL"},
  {"obf":"qintxgtpbzfawc","role":"item-select option","evidence":"extends multi-select; factory ghidofsbpszqvt","reversal":"ItemSelectOption","confidence":"LOCAL"},
  {"obf":"berwvweoizffyj","role":"list option","evidence":"value option typed List<T>; factories kfxafawmqxctgw..ngosikglcpzrlc","reversal":"ListOption","confidence":"LOCAL"},
  {"obf":"qzlqkorkftnjav","role":"set option","evidence":"value option typed Set<V>; factory nlezrlmisxogri","reversal":"SetOption","confidence":"LOCAL"},
  {"obf":"yqmkoozvtkiovi","role":"map option","evidence":"value option typed Map<K,V>; factory hzkmgepaavbdnb","reversal":"MapOption","confidence":"LOCAL"},
  {"obf":"yfatypbqllqzre","role":"multi-number option","evidence":"value option typed List<T extends Number>; factories xjvgekkqbmpvve..voztzecmwhgbcm","reversal":"MultiNumberOption","confidence":"LOCAL"},
  {"obf":"xhplxvmxynmqhn","role":"text option","evidence":"generic value option; factory pnsubfslcljigc","reversal":"TextOption","confidence":"INFERRED"},
  {"obf":"kipwevwasurnyo","role":"option factory","evidence":"static builders for every option type","reversal":"OptionFactory","confidence":"LOCAL"},
  {"obf":"nlsjhkzigxdwde","role":"json configurable contract","evidence":"load/djjzrttvgwvcss","reversal":"JsonConfigurable","confidence":"INFERRED"},
  {"obf":"zjwodbnplscerm","role":"enum-value contract","evidence":"enum id interface used by enum options","reversal":"OptionEnumValue","confidence":"LOCAL"},
  {"obf":"qmxysybkamgmac","role":"movable HUD element contract","evidence":"getX/Y/Width/Height; scale; anchor get/set; properties json; render","reversal":"MovableHudElement","confidence":"LOCAL"},
  {"obf":"fffhzjqphggrtu","role":"HUD element base","evidence":"abstract; implements contract; x/y/width/height; anchor current/default; scale/position options","reversal":"HudElementBase","confidence":"LOCAL"},
  {"obf":"pvwphlfjzuztll","role":"HUD anchor enum","evidence":"10 constants; PAD; BOTTOM_CENTER_REACH; origin/pivot helpers","reversal":"HudAnchor","confidence":"LOCAL"},
  {"obf":"qcrqzatktkaicr","role":"HUD module contract","evidence":"extends module contract; wrsxkgbiqrrgwi() returns HUD element; unlock(); three default hook methods","reversal":"HUD feature interface (exact name unresolved)","confidence":"INFERRED"},
  {"obf":"zrdnggrxntpeoa","role":"HUD element factory","evidence":"called from PLAYTIME ctor with x/y/anchor/size/renderer","reversal":"HudElementFactory","confidence":"INFERRED"},
  {"obf":"pzcrjembbczauf","role":"HUD element default sizes","evidence":"ldyzgoplpoaqcn(10,18,22,60,80,120)","reversal":"HudElementSize","confidence":"INFERRED"},
  {"obf":"yuukmisiqcsgmu","role":"HUD element builder","evidence":"kuclqcstuizvpd().eoqfmqczrtbemy(false).jpcfwuoywrduhe()","reversal":"HudElementBuilder","confidence":"INFERRED"}
]
```
