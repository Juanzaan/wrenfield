# config-options-keybinds

Area cartography for Lunar Client 2.23.41 (`%TEMP%\lunar-re`, 19,465 class files, fully
decompiled into `%TEMP%\lunar-full-src`, 6,239 Java sources), cross-referenced against the
readable 2.22.35 Reversal tree (`%TEMP%\swarm\web\Lunar-Client-Reversal`).

## How these were found

- **String-constant needles** in the decompiled corpus: `settings`, `keybind`/`KeyBind`,
  `options`, `profile(s)`, `config`, `.json`, `persistent.json`, `clashesWith`, `CTRL + `,
  `mod:`, `coreVersion`, `migrator-hash`, plus enum ids (`ADVANCED`, `forceOn`, `general-52x52`).
- **Known names from the Reversal dossiers**: `AbstractOption`, `AbstractValueOption`,
  `AbstractKeybindOption`, `SimpleKeybindOption`, `ModifierKeybindOption`, `KeyCombo`,
  `OptionTraits`, `OptionFactory`, `SettingsNode`/`SettingsParent`/`SettingsSection`,
  `ProfileData`, `OptionTreePruner`, `JsonPersistable`.
- **Superclass/interface chains** (headers read first, constant pools second): every class
  under `client.muykmylajrcgzz` that derives from `gsyqlcjuwlsfny` is an option; every class
  that derives from `cvxzwmhgrlnypq` is a keybind option; every `wgzlycmwstkmau` is an option
  widget; every `ykxxfxsdrevkdq` is a config listener.
- **Call graphs**: `rghasejmfutemn` -> `dsplnkhucshlpu.updateUniqueKeyBindStates`; the
  profile manager -> `dsplnkhucshlpu.deferKeyBindUpdates`; migrators -> `pzwhqspcvurwop`.

No new decompilation was needed: the full corpus was already decompiled, so this pass only
read sources. One class referenced everywhere but absent from the extracted tree is noted as
a negative finding: `com.moonsworth.lunar.dqzijtbjmcqnnv.sjijmguhcnryvq.qpfgpgrqdtskzu`
(the `KeyCode` enum, values `KEY_NONE`, `KEY_LSHIFT`, `KEY_LCONTROL`, `KEY_LMENU`, ...) -
it is imported by the keybind options but has no `.java`/`.class` in the corpus; it most
likely lives in the `bridge` module of the jar. Confidence tags: `[LOCAL]` = read directly
from the artifact (string constant, exact field/ctor signature); `[INFERRED]` = derived from
the superclass chain or package context.

The dossiers named in the brief (`research/07/69/87`) are not present in this checkout, so no
dossier input was used; everything below is from the local corpus and the Reversal tree.

Package clusters that make up the area:

| obf package | meaning | class count |
|---|---|---|
| `client.muykmylajrcgzz` (+ subpackages) | option model, builders, settings tree, traits, number rules | 106 |
| `client.bhpewoijxhvutg` (keybind/widget part) | keybind manager, option widgets, keybind widgets, keybind screens | 228 (whole root; see rows) |
| `client.kflpdlsnedgziu` | profile manager, settings JSON codec, profile import | 26 |
| `client.lqsdfpiyuvohnv` | config-file framework (listeners, values, providers) | 46 |
| `client.ruwjotouvkybqe` | config migration registry + 48 module migrators | 73 |

## Option model - `com.moonsworth.lunar.client.muykmylajrcgzz`

Matches the Reversal `com.moonsworth.lunar.client.config.option` package.

| obf class | role | evidence | Reversal match | confidence |
|---|---|---|---|---|
| `muykmylajrcgzz.gsyqlcjuwlsfny` | AbstractOption (root of every option) | abstract, generic `<T>`, implements `gzexorphvgcbmi<T>`; literals `saving`, `Option Save`; base of all option types | AbstractOption | [LOCAL] high |
| `muykmylajrcgzz.gzexorphvgcbmi` | Option interface (root contract) | interface extends `nlsjhkzigxdwde, sumuegengdknbr, Cloneable, nebqwvucdvxyqq, acicqrptkgfhhc`; literal `Option#onUpdate failed` | ClientOption / option contract | [INFERRED] medium |
| `muykmylajrcgzz.lntuesvegpadjf` | AbstractValueOption (holds value/default/codec) | abstract extends `AbstractOption<T>`; parent of `cvxzwmhgrlnypq` | AbstractValueOption | [LOCAL] high |
| `muykmylajrcgzz.cvxzwmhgrlnypq` | AbstractKeybindOption | abstract extends `AbstractValueOption<T>`, implements `effhmjhagounra<T>`; literals `clashesWith`, `source`, `_->this`; parent of both keybind options | AbstractKeybindOption | [LOCAL] high |
| `muykmylajrcgzz.rghasejmfutemn` | ModifierKeybindOption (key + modifiers) | extends `AbstractKeybindOption<fajrokncsieayj>`; `static Set<rghasejmfutemn>`; ctor `(String, Codec, T, bool, bool, bool)` - identical to Reversal ModifierKeybindOption; literals `CTRL + `, `ALT + `, `SHIFT + `; calls `updateUniqueKeyBindStates(this)` | ModifierKeybindOption | [LOCAL] high |
| `muykmylajrcgzz.wdsjuweixzradp` | SimpleKeybindOption (single KeyCode) | extends `AbstractKeybindOption<qpfgpgrqdtskzu>`; literal `Lunar Client` (the default keybind category in Reversal SimpleKeybindOption) | SimpleKeybindOption | [LOCAL] high |
| `muykmylajrcgzz.fajrokncsieayj` | KeyCombo value type (alt/shift/ctrl + key) | fields/strings `alt`, `shift`, `control`; codec field; used as `ModifierKeybindOption` value | KeyCombo | [LOCAL] high |
| `muykmylajrcgzz.acjtghpbeqrpuh` | AbstractBooleanOption | abstract extends `AbstractOption<Boolean>` | AbstractBooleanOption | [LOCAL] high |
| `muykmylajrcgzz.aynbpxlwfnocym` | AbstractByteOption | abstract extends `AbstractOption<Byte>` | AbstractByteOption | [LOCAL] high |
| `muykmylajrcgzz.bjahlgovwtlugm` | AbstractLongOption | abstract extends `AbstractOption<Long>` | AbstractLongOption | [LOCAL] high |
| `muykmylajrcgzz.mxtdclzqegfzwg` | AbstractFloatOption | abstract extends `AbstractOption<Float>` | AbstractFloatOption | [LOCAL] high |
| `muykmylajrcgzz.xdozniwontvxxw` | AbstractDoubleOption | abstract extends `AbstractOption<Double>` | AbstractDoubleOption | [LOCAL] high |
| `muykmylajrcgzz.oviozamaoiqyio` | AbstractShortOption | abstract extends `AbstractOption<Short>` | AbstractShortOption | [LOCAL] high |
| `muykmylajrcgzz.fttmpkfbhqeuyr` | AbstractIntegerOption | abstract extends `AbstractOption<Integer>` | AbstractIntegerOption | [LOCAL] high |
| `muykmylajrcgzz.jpzzxdiuvnslhv` | Generic value option | extends `AbstractValueOption<T>`; literals `name`, `description`, `choices` | value-option family (DropdownOption) | [INFERRED] medium |
| `muykmylajrcgzz.xhplxvmxynmqhn` | Generic choice option | extends `AbstractValueOption<T>`; literals `choices`, `_->this` | DynamicDropdownOption | [INFERRED] medium |
| `muykmylajrcgzz.zfbtsccfreahhv` | AutoTextHotkeyOption | string option, implements `bostlwerjvdxis`; literal `autoHotkey` | AutoTextHotkeyOption | [LOCAL] high |
| `muykmylajrcgzz.cxjsbftrypfunq` | SoundOption | string option; literals `none`, `file:`, `custom:` (sound sources) | SoundOption | [LOCAL] high |
| `muykmylajrcgzz.ranlfwcvghxttd` | Multi-select option (Set<String>) | extends `AbstractValueOption<Set<String>>`; literal `_->this` | MultiSelectOption | [INFERRED] medium |
| `muykmylajrcgzz.qintxgtpbzfawc` | ItemSelectOption | extends `ranlfwcvghxttd`; literals `potion`, `minecraft:water`, `minecraft:potion` | ItemSelectOption | [LOCAL] high |
| `muykmylajrcgzz.qzlqkorkftnjav` | SetOption (Set<V>) | extends `AbstractValueOption<Set<V>>`; literal `Value must be set!` | SetOption | [INFERRED] medium |
| `muykmylajrcgzz.yqmkoozvtkiovi` | MapOption (Map<K,V>) | extends `AbstractValueOption<Map<K,V>>`; same `Value must be set!` guard | MapOption | [INFERRED] medium |
| `muykmylajrcgzz.yfatypbqllqzre` | MultiNumberOption (List<Number>) | extends `AbstractValueOption<List<T>>`, `T extends Number & Comparable`; literals `%.2f`, `names`, `integer` | MultiNumberOption | [LOCAL] high |
| `muykmylajrcgzz.berwvweoizffyj` | ListOption | extends `AbstractValueOption<List<T>>`; literal `ModifiableListOption#add failed` | ListOption | [LOCAL] high |
| `muykmylajrcgzz.mptyhmccliabmt` | EnumOption | `<T extends Enum<T> & zjwodbnplscerm>`; literals `value`, `hideRecommended`, `choices` | EnumOption | [LOCAL] high |
| `muykmylajrcgzz.plidiellqmgeic` | TriStateOption (concrete enum option) | extends `mptyhmccliabmt<ikmnijgdwotoca>`; literals `value`, `choices` | TriStateOption | [INFERRED] medium |
| `muykmylajrcgzz.hkajgsnmrxghae` | String dropdown option | string option; literals `value`, `name`, `choices` | NamedDropdownOption | [INFERRED] medium |
| `muykmylajrcgzz.lnmkfvnctptioq` | Label/text option | string option; literals `.labels`, `->this` | LabelOption | [INFERRED] medium |
| `muykmylajrcgzz.rkhwupwpylwpdw` | Button-row option | string option; literal `.buttons` | ButtonOption | [INFERRED] medium |
| `muykmylajrcgzz.thjyejlokuuhmu` | TextOption | string option implements `wtfcqomvgtalgw`; builder `yngmeqycydmhwu` | TextOption | [INFERRED] medium |
| `muykmylajrcgzz.bliqayoonqoiaz` | FloatOption | extends `AbstractFloatOption`; literal from `String.format` | FloatOption | [LOCAL] high |
| `muykmylajrcgzz.fxmynhruaolgtw` | BooleanOption | extends `AbstractBooleanOption` | BooleanOption | [LOCAL] high |
| `muykmylajrcgzz.xbypqowvbvnpmq` | Boolean option variant | extends `AbstractBooleanOption`; builder `nkiiccgzsrowky` | DefaultedBooleanOption | [INFERRED] medium |
| `muykmylajrcgzz.nigltqpjheslmr` | ByteOption | extends `AbstractByteOption` | ByteOption | [LOCAL] high |
| `muykmylajrcgzz.vyfeimubnwnlxv` | ShortOption | extends `AbstractShortOption` | ShortOption | [LOCAL] high |
| `muykmylajrcgzz.pmrvhbgmjjkerz` | DoubleOption | extends `AbstractDoubleOption`; literal from `String.format` | DoubleOption | [LOCAL] high |
| `muykmylajrcgzz.wufoihhfnbgyvf` | IntegerOption | extends `AbstractIntegerOption` | IntegerOption | [LOCAL] high |
| `muykmylajrcgzz.tywapacxvzklnav` | Chroma/color integer option | extends `wufoihhfnbgyvf`; literal `chroma` | ColorOption (int-backed) | [LOCAL] medium |
| `muykmylajrcgzz.ouypewgvqmqxoi` | LongOption | extends `AbstractLongOption` | LongOption | [LOCAL] high |
| `muykmylajrcgzz.effhmjhagounra` | Option-value holder interface | `extends gzexorphvgcbmi<T>, bostlwerjvdxis` | option contract companion | [INFERRED] low |
| `muykmylajrcgzz.bostlwerjvdxis` | Option marker interface | empty interface implemented by keybind/text options | marker (Keybindable?) | [INFERRED] low |
| `muykmylajrcgzz.zjwodbnplscerm` | OptionEnumValue | interface implemented by option enums; literals `settings`, `name`, `description` | OptionEnumValue | [LOCAL] high |
| `muykmylajrcgzz.dgajjwmsppzeka` | AdvancedOptionFlag | enum values `ADVANCED`, `DUPLICATE_KEY` | AdvancedOptionFlag | [LOCAL] high |
| `muykmylajrcgzz.gtdvhbkvwhuvpu` | OptionCategory | enum, literals `general`, `general-52x52`, `performance` (icon ids) | OptionCategory | [INFERRED] medium |
| `muykmylajrcgzz.gfpdbkoyqoabkd` | Option group/category enum | constants `GENERAL, PERFORMANCE, CONTROLS, FEATURE, REWIND` | OptionGroup (category side) | [INFERRED] low |
| `muykmylajrcgzz.ikmnijgdwotoca` | TriState | enum ids `false`, `default`, `true` (implements `zjwodbnplscerm`) | TriState | [LOCAL] high |
| `muykmylajrcgzz.kwlbixhlwyxrvx` | OverrideTriState | enum ids `disabled`, `forceOn`, `forceOff` | OverrideTriState | [LOCAL] high |
| `muykmylajrcgzz.qvtcgaqnqmlldz.pgpbjpscknnthw` | SettingsPage enum | constants/ids `generalOptions`, `colorOptions`, `settings` | SettingsPage | [LOCAL] medium |

## Option builders and settings tree - `muykmylajrcgzz.ehoobxafxuyduw`, `.emvevqbbdjxfxr`

| obf class | role | evidence | Reversal match | confidence |
|---|---|---|---|---|
| `ehoobxafxuyduw.hzitqutuaithdv` | AbstractOptionBuilder | abstract `<B extends ..., O extends Option<T>, T>` implements `yczowkfdmbvtvz<O,T>` | AbstractOptionBuilder | [LOCAL] high |
| `ehoobxafxuyduw.xmulbanaapedhv` | OptionBuilderBase | abstract extends `hzitqutuaithdv` | OptionBuilderBase | [INFERRED] medium |
| `ehoobxafxuyduw.yczowkfdmbvtvz` | OptionBuilder interface | interface `<O extends Option<T>, T>`; lambdas `_->this`, `_,_->this` | OptionBuilder | [INFERRED] medium |
| `ehoobxafxuyduw.mywuberhdtbkdm` | OptionConfigException | extends `RuntimeException`; message separator ` - ` | OptionConfigException | [LOCAL] medium |
| `ehoobxafxuyduw.npfuyynwzcpduw.djuhxwlpiqhymx` | BooleanOptionBuilder | abstract `<B, O extends Option<Boolean>>` extends `AbstractOptionBuilder` | BooleanOptionBuilder | [LOCAL] high |
| `ehoobxafxuyduw.npfuyynwzcpduw.elqoidxhneesqu` | ShortOptionBuilder | builds `Option<Short>`; literal `Min cannot be more than Max!` | ShortOptionBuilder | [LOCAL] high |
| `ehoobxafxuyduw.npfuyynwzcpduw.jeanxuivaqpltz` | IntegerOptionBuilder | builds `Option<Integer>`; same min/max guard | IntegerOptionBuilder | [LOCAL] high |
| `ehoobxafxuyduw.npfuyynwzcpduw.jrvrvjvbficpzq` | ByteOptionBuilder | builds `Option<Byte>`; same min/max guard | ByteOptionBuilder | [LOCAL] high |
| `ehoobxafxuyduw.npfuyynwzcpduw.mjmaavojublqeh` | LongOptionBuilder | builds `Option<Long>`; same min/max guard | LongOptionBuilder | [LOCAL] high |
| `ehoobxafxuyduw.npfuyynwzcpduw.smmdntbtdbcodv` | CharacterOptionBuilder | builds `Option<Character>` | CharacterOptionBuilder | [LOCAL] high |
| `ehoobxafxuyduw.npfuyynwzcpduw.wjodbdkzhfkmhb` | DoubleOptionBuilder | builds `Option<Double>`; same min/max guard | DoubleOptionBuilder | [LOCAL] high |
| `ehoobxafxuyduw.npfuyynwzcpduw.xtkvrkxtmxtxzw` | FloatOptionBuilder | builds `Option<Float>`; same min/max guard | FloatOptionBuilder | [LOCAL] high |
| `emvevqbbdjxfxr.uczitbxybbdvxw.adzlcsffwqzvib` | OptionBaker (generic settings baker) | generic `<Setting extends rflgftecykwsyo<Setting>, Parent extends lnenjfxankmmeh<...>>`; literals `Category icons must be of type 'solid'`, `dynamicCategory` | OptionBaker | [LOCAL] medium |
| `emvevqbbdjxfxr.uczitbxybbdvxw.jmmpzniulkuvcy` | OptionBaker (settings pages) | extends abstract baker, implements `tgqyskfxikxghm<wjnvzszpjhgdlg>` | OptionBaker | [INFERRED] medium |
| `emvevqbbdjxfxr.uczitbxybbdvxw.zjevyckdhimray` | OptionBaker (general options) | sibling of `jmmpzniulkuvcy` | OptionBaker | [INFERRED] medium |
| `emvevqbbdjxfxr.uczitbxybbdvxw.lnenjfxankmmeh` | OptionBakerFactory | generic `<Setting, Parent>`; holds settings node; `titoyebrvrlthj` inner type | OptionBakerFactory | [INFERRED] medium |
| `emvevqbbdjxfxr.uczitbxybbdvxw.pzyeskthrhdtik` | OptionBakerProvider | interface `<Setting, Parent>` | OptionBakerProvider | [INFERRED] medium |
| `emvevqbbdjxfxr.uczitbxybbdvxw.qzgxhopwbknuco` | Options registry/composite | interface; literal `generalOptions` | OptionRegistrant / provider | [LOCAL] medium |
| `emvevqbbdjxfxr.nbofhllkewtrlb.rflgftecykwsyo` | SettingsNode (root interface) | interface `<Self>`; literal `_ -> this` | SettingsNode | [INFERRED] medium |
| `emvevqbbdjxfxr.nbofhllkewtrlb.icgvovnlcwbtdm` | SettingsParent | interface `<Self>` extends `rflgftecykwsyo` | SettingsParent | [INFERRED] medium |
| `emvevqbbdjxfxr.nbofhllkewtrlb.htojdhwuidotuj` | ModSettings | implements `icgvovnlcwbtdm<htojdhwuidotuj>`; literals `mod:`, `requireVersions(int...)`, `ignoreVersions(int...)` | ModSettings | [LOCAL] medium |
| `emvevqbbdjxfxr.rhzkkgrhmoqano.bfsnnsganutuve` | OptionHierarchyNode (tree element) | generic interface `<ON>`; same generic shape as Reversal OptionHierarchyNode | OptionHierarchyNode | [INFERRED] medium |
| `emvevqbbdjxfxr.rhzkkgrhmoqano.dkkhgehailrmve` | SettingsParent (children container) | implements `bfsnnsganutuve<Child>` | SettingsParent | [INFERRED] medium |
| `emvevqbbdjxfxr.rhzkkgrhmoqano.ehexntvngydzbm` | SettingsSection | implements `bfsnnsganutuve<ehexntvngydzbm>`; literal ` - ` | SettingsSection | [INFERRED] medium |
| `emvevqbbdjxfxr.fctklmtxmkpch.wjnvzszpjhgdlg` | OptionTreeMapper | extends abstract tree mapper over `dkkhgehailrmve<Option<?>>` | OptionTreeMapper | [LOCAL] high |
| `emvevqbbdjxfxr.fctklmtxmkpch.horlsaosfnzxoe` | OptionTreeMapper interface | interface `<IN extends bfsnnsganutuve<IN>, OUT extends bfsnnsganutuve<?>, Child>` - identical generic shape to Reversal OptionTreeMapper | OptionTreeMapper | [LOCAL] high |
| `emvevqbbdjxfxr.fctklmtxmkpch.dpmaelccodbxuf` | AbstractTreeMapper | abstract implements `horlsaosfnzxoe` | Abstract tree mapper | [INFERRED] medium |
| `emvevqbbdjxfxr.fctklmtxmkpch.idekflklqqcwfd` | OptionTreePruner | extends `wjnvzszpjhgdlg`; literal `Found option with hierarchy deeper than 30 for id: ` | OptionTreePruner | [LOCAL] high |
| `emvevqbbdjxfxr.fctklmtxmkpch.tgqyskfxikxghm` | SettingsTreeBuilder contract | generic `<B extends horlsaosfnzxoe>` | SettingsTreeBuilder | [INFERRED] medium |
| `emvevqbbdjxfxr.dbbwkvcuhzvwem` | JsonPersistable marker | interface with no members in header | JsonPersistable | [INFERRED] low |

## Option data, traits and number rules - `muykmylajrcgzz.sbhndbamtnwekk`

| obf class | role | evidence | Reversal match | confidence |
|---|---|---|---|---|
| `sbhndbamtnwekk.afkqirozcmtwzg` | OptionDataProvider | interface; literal `Option has no linked feature` | OptionDataProvider | [LOCAL] high |
| `sbhndbamtnwekk.aqvjaiazfecomp` | OptionFeatureLink | implements `afkqirozcmtwzg`; literal `feature is marked non-null but is null` | OptionFeatureLink | [LOCAL] high |
| `sbhndbamtnwekk.gooqiacbyqpsrm` | Option data snapshot | implements `Cloneable, ruqozytktnspky, otqoevakugofzj`; literals `value`, `default`, `isDefault` | OptionData / OptionSnapshot | [LOCAL] medium |
| `sbhndbamtnwekk.gxfqjskmbscjze` | OptionChildren | holds `List<Option<?>>`; methods `add/remove`, `getChildren`; returns trait `tdparxqcjgbkoi.qbrnuyxyzpzkoc` | OptionChildren | [LOCAL] high |
| `sbhndbamtnwekk.qdmrzhbpczcnvg` | OptionUpdateListeners | generic interface `<T>` | OptionUpdateListeners | [INFERRED] medium |
| `sbhndbamtnwekk.qndettmqccxsxu` | OptionIcon | literal `Option icons must be of type 'stroke'` | OptionDisplay / icon | [LOCAL] high |
| `sbhndbamtnwekk.tdparxqcjgbkoi` | OptionTraits (trait-key registry) | static trait keys `updates`, `display`, `badges`, `children`, `intercept`, `number_rules`, `feature_link`, `feature_id`, `lang_id`, `data_provider`, `component`, `debug_object`, `hide_from_api`, `is_global` | OptionTraits | [LOCAL] high |
| `sbhndbamtnwekk.jdozqqddginivx.bixavecpcnddyn` | AbstractNumberRule | abstract `<T extends Number & Comparable<T>>` implements `fpwtnjkadpyxdc<T>` | AbstractNumberRule | [LOCAL] high |
| `sbhndbamtnwekk.jdozqqddginivx.fpwtnjkadpyxdc` | NumberRule interface | interface `<T extends Number & Comparable<T>>`; literals `min`, `max` | NumberRule | [LOCAL] high |
| `sbhndbamtnwekk.jdozqqddginivx.ioqexcyibbamrx` | DoubleNumberRange | extends abstract rule, literal `Double` | DoubleNumberRange | [LOCAL] high |
| `sbhndbamtnwekk.jdozqqddginivx.lcmllphzgxuvgu` | FloatNumberRange | literal `Float` | FloatNumberRange | [LOCAL] high |
| `sbhndbamtnwekk.jdozqqddginivx.lcovwwhwfiryxz` | IntegerNumberRange | literal `Integer` | IntegerNumberRange | [LOCAL] high |
| `sbhndbamtnwekk.jdozqqddginivx.sutwzfqasigbot` | ByteNumberRange | literal `Byte` | ByteNumberRange | [LOCAL] high |
| `sbhndbamtnwekk.jdozqqddginivx.vgmyewdukxzwcb` | ShortNumberRange | literal `Short` | ShortNumberRange | [LOCAL] high |
| `sbhndbamtnwekk.jdozqqddginivx.vhzapnruimuxts` | LongNumberRange | literal `Long` | LongNumberRange | [LOCAL] high |
| `zohdbjtbcikjid.pvlyhqshjddkoa` | CrosshairDrawOption | extends `acjtghpbeqrpuh` (boolean option); literal `crosshairDraw` | CrosshairDrawOption | [LOCAL] high |

## Keybind manager, option widgets and keybind UI

`dsplnkhucshlpu` is the clash/uniqueness manager; `fptvuzeilaqkvu` is the per-option widget set
(one widget class per option type), and `pltktombssqvfr`/`yinisaxwlseqyh` are keybind screens
and list entries.

| obf class | role | evidence | Reversal match | confidence |
|---|---|---|---|---|
| `bhpewoijxhvutg.jerkmdnjhrjkte.dsplnkhucshlpu` | KeyBindManager (clash detection, deferred updates) | methods `updateUniqueKeyBindStates`, `deferKeyBindUpdates`, `runDeferredKeyBindUpdates`, `clashesListToReadable`; maps key->set of owning options; iterates `bridge$getKeyBindings()` | no class in Reversal; lang keys `toggleKeybindClash`, `clashesWith` corroborate | [LOCAL] high |
| `bhpewoijxhvutg.jerkmdnjhrjkte.jukwqtmphkkkou` | OptionWidget interface | interface extends `sumuegengdknbr`; implemented by `acxpejxooarfcg` | OptionWidget | [INFERRED] medium |
| `bhpewoijxhvutg.jerkmdnjhrjkte.acxpejxooarfcg` | AbstractOptionWidget | abstract implements `jukwqtmphkkkou, vggzhqcnimnagm` | AbstractOptionWidget | [INFERRED] medium |
| `bhpewoijxhvutg.jerkmdnjhrjkte.fptvuzeilaqkvu.wgzlycmwstkmau` | Option widget bound to one option type | abstract `<T extends Option<?>>` extends `acxpejxooarfcg` implements `abdcdgimbzyobz<T>` | generic option widget | [INFERRED] medium |
| `bhpewoijxhvutg.jerkmdnjhrjkte.fptvuzeilaqkvu.bmnkzpvoehoikh` | AbstractKeybindWidget | abstract `<T extends Option<?>>` extends `wgzlycmwstkmau<T>` | AbstractKeybindWidget | [INFERRED] medium |
| `bhpewoijxhvutg.jerkmdnjhrjkte.fptvuzeilaqkvu.mlhrzoylcrlewc` | ModifierKeybindWidget | extends `bmnkzpvoehoikh<rghasejmfutemn>`; handles `KEY_LSHIFT`, `KEY_LCONTROL`, `KEY_LMENU`, `KEY_NONE` | ModifierKeybindWidget | [LOCAL] high |
| `bhpewoijxhvutg.jerkmdnjhrjkte.fptvuzeilaqkvu.mdeqcdkcmgtqip` | SimpleKeybindWidget | extends `bmnkzpvoehoikh<wdsjuweixzradp>` | SimpleKeybindWidget | [LOCAL] high |
| `bhpewoijxhvutg.jerkmdnjhrjkte.zgwgfzqpddrsea` | Abstract GUI widget (UI base) | abstract extends `guqxwzteavxnzn`, implements `viyeftxhtqjajc, iqhqbbhellicit, vggzhqcnimnagm, ttgjmmsngprdpi, amzijsbwxtattv` | AbstractGuiWidget | [INFERRED] medium |
| `szqtukmelnhzeu.nfqkzzifmvsonp.hqqfknkxowrwov.fzbqwgcpozyzvv.wvzaeypvoprlhq.jjuraehblaylxp` | Keybind toggle widget | extends GUI widget; literal `keyBindHint` | KeybindToggleWidget | [LOCAL] medium |
| `szqtukmelnhzeu.nfqkzzifmvsonp.hqqfknkxowrwov.fzbqwgcpozyzvv.wvzaeypvoprlhq.opxhtvxyborapm` | Keybind option widget | extends GUI widget; literal `" KeyBind"` appended to option name | KeybindOptionWidget | [LOCAL] medium |
| `szqtukmelnhzeu.nfqkzzifmvsonp.hqqfknkxowrwov.fzbqwgcpozyzvv.wvzaeypvoprlhq.ztjrzbcxylumln` | Keybind reset widget | extends GUI widget; literal `keyBindHint` | KeybindResetWidget | [LOCAL] medium |

## Profiles and persistence

| obf class | role | evidence | Reversal match | confidence |
|---|---|---|---|---|
| `kflpdlsnedgziu.wqplyigusdcloy` | ProfileManager | implements `iqhqbbhellicit, vcgpckbrrqrisb`; writes `"profiles"` JSON array; default profile names `Arena PvP`, `Hypixel Skyblock`, `UHC`; calls `dsplnkhucshlpu.deferKeyBindUpdates()` on switch; `tarlorrxqmglui.mzwmagbwhuqkgv(eqmtygwjnmswyu.class).forEach(save/load)` | ProfileManager | [LOCAL] high |
| `kflpdlsnedgziu.vcgpckbrrqrisb` | ProfileManager interface | interface extends `nkduuhipfowbcr, ruqozytktnspky` | ProfileManager contract | [INFERRED] medium |
| `kflpdlsnedgziu.hzoyifykprgyhh` | Profile path resolver | literals `feather/configuration/profiles`, `profiles`; `aafgazwzxvppck()` existence check | profile storage helper | [LOCAL] high |
| `kflpdlsnedgziu.vgtmeapnznebcn` | Profile interface | interface implemented by `wfogtbicsdcfjj` | Profile | [INFERRED] medium |
| `kflpdlsnedgziu.wfogtbicsdcfjj` | Profile implementation | implements `vgtmeapnznebcn` | Profile impl | [INFERRED] medium |
| `kflpdlsnedgziu.yazaoageohjkry` | ProfileData (save/load) | final implements `eqmtygwjnmswyu` | ProfileData | [INFERRED] medium |
| `kflpdlsnedgziu.eqmtygwjnmswyu` | Saveable/loadable profile contract | interface with `save`/`load` (invoked by ProfileManager) | JsonPersistable | [INFERRED] medium |
| `kflpdlsnedgziu.xwwnkvlikgyops.wlyizrobmjjeup` | Settings JSON codec (HUD/mod settings read/write) | 1,000+ line codec; default-size maps keyed `fps`, `cps`, `coordinates`, `boss bar`, `pack display`, `minimap`, ...; reads `toggleKeybind`, `keybindSprint`, `keybindSneak`; anchors `TOP/BOTTOM/RIGHT/LEFT` | settings serialiser (OptionJsonProvider family) | [LOCAL] high |
| `kflpdlsnedgziu.dbgurzbmlgaosz.ewxgirdasoenfa` | Feather profile importer | literals `profile.json`, `profile` | profile importer | [LOCAL] high |
| `lqsdfpiyuvohnv.jszceyrhtfascq.tgasdbxbqbmyml` | Persistent config store | returns `config/lunar/persistent.json` under the MC data dir | config file (persistent) | [LOCAL] high |
| `lqsdfpiyuvohnv.ykxxfxsdrevkdq` | Abstract config listener | abstract implements `gijaayjimwuxru`; holds enabled flag, children `Set<gijaayjimwuxru>`, init/onEnable/onDisable | config module base | [LOCAL] high |
| `lqsdfpiyuvohnv.gijaayjimwuxru` | Config listener interface | interface `hikvqqfjgfckjr()` (init), `nsjyiktfbxfiho()` (unload) | config lifecycle | [LOCAL] high |
| `lqsdfpiyuvohnv.pmnpigdxsdfhmc.dgfdfxldoewezk` | ConfigValue<T> interface | generic interface extends `hvgvovbfoybalk`; static `pbeigvkjgvxckf(listener, default)` | config value provider | [LOCAL] medium |
| `lqsdfpiyuvohnv.pmnpigdxsdfhmc.qchrtgdixrpqzr` | ConfigValue<T> implementation | implements `dgfdfxldoewezk<T>` | config value impl | [LOCAL] medium |
| `lqsdfpiyuvohnv.qzfimvkjznhefl.hbiageiolnnceg` | Config listener marker | interface implemented by config listener classes | listener contract | [INFERRED] low |

## Config migration - `com.moonsworth.lunar.client.ruwjotouvkybqe.xbfzsefmomgacn`

The migration framework rewrites legacy mod/HUD JSON into the current option tree. Root classes
are the framework, `dlwbwfliduawss` holds 48 per-module migrators.

| obf class | role | evidence | Reversal match | confidence |
|---|---|---|---|---|
| `ruwjotouvkybqe.xbfzsefmomgacn.pzwhqspcvurwop` | ConfigMigratorRegistry / migration driver | imports all 48 migrators; fields `mqxpjmefbmtaur`, `skgajftisvflbh` (current/target version); `hemirtpjontkti(Object, JsonObject)` | migration registry | [LOCAL] high |
| `ruwjotouvkybqe.xbfzsefmomgacn.pkiaprbawnelle` | ConfigMigrator interface | `zdxcqykbenwpen()` from-version, `lvvhascopezozx()` to-version, `hemirtpjontkti(target, JsonObject)`, `ngzcbwdkogiwfo()` | migrator contract | [LOCAL] high |
| `ruwjotouvkybqe.xbfzsefmomgacn.slibzgqdetljpd` | Migration version constants | literal `coreVersion`; service-loaded version providers | migration versions | [LOCAL] high |
| `ruwjotouvkybqe.xbfzsefmomgacn.ggfrviygnqknnl` | Migration state record | literals `version`, `migrator-hash`, `hash`, `unverified` | migration state | [LOCAL] high |
| `ruwjotouvkybqe.xbfzsefmomgacn.ukyzpocpavlswi` | Config backup/atomic-write manager | literals `.incomplete-`, `.replaced-`, `.legacy-adopted`; version fields 2 and 4 | config file manager | [LOCAL] high |
| `ruwjotouvkybqe.xbfzsefmomgacn.ejmkagkegyugwm` | ConfigMigrator service impl | `@AutoService(pkiaprbawnelle)`, delegates to `pzwhqspcvurwop` | migrator service | [LOCAL] high |
| `ruwjotouvkybqe.xbfzsefmomgacn.znljeicushkggi` | Migration bootstrap service | `@AutoService(ekiqxbyrbiftqh)`, `section() = MAIN_MENU`, `priority() = Integer.MIN_VALUE`, `bootstrap()`; uses file locks and `Files` | config bootstrap | [LOCAL] high |
| `ruwjotouvkybqe.xbfzsefmomgacn.aijrjwtockyrrr` | Setting key provider | maps `Option<?>`/element -> JSON key (`oqpmoxjmyalsbs`, `orhtplwhxaxxjd`) | option key resolver | [LOCAL] high |
| `ruwjotouvkybqe.xbfzsefmomgacn.vbqwnlerhkjtcz` | Legacy settings importer | literals `x`, `y`, `position`; copies `enabled`, `options` into new JSON shape | legacy importer | [LOCAL] high |
| `ruwjotouvkybqe.xbfzsefmomgacn.dlwbwfliduawss.zwvffqsnsbkhlg` | QuickPlay migrator | literals `QUICKPLAY`, `qpKeyBinds`, `options` | per-module migrator | [LOCAL] high |
| `ruwjotouvkybqe.xbfzsefmomgacn.dlwbwfliduawss.lkrwbzzwjguvok` | SkyBlock migrator | literals `SKYBLOCK`, `sbCommandKeyBinds`, `options` | per-module migrator | [LOCAL] high |

Remaining `dlwbwfliduawss` classes (46 not listed individually) follow the same shape:
each handles one mod/HUD section of the legacy JSON (`options` child object in, `options`
child object out) and is registered by `pzwhqspcvurwop`. They are all `[INFERRED] medium` by
the identical import/call pattern.

## Counts

- Classes mapped: **131** (one row each; the package-cluster table at the top is not counted).
- Confidence: **high 77**, **medium 49**, **low 5**.
  - high = `[LOCAL]` evidence with an exact structural or string match.
  - medium = `[INFERRED]` from the superclass chain / generic signature.
  - low = package context or a single weak marker only.
- Decompiled in this pass: **0** (the full corpus was already decompiled; only headers,
  constant pools and selected method bodies were read from `%TEMP%\lunar-full-src`).
- Sources read from the corpus: `muykmylajrcgzz` (106 classes), the keybind/widget subtree,
  `kflpdlsnedgziu` (26), `lqsdfpiyuvohnv` (46), `ruwjotouvkybqe.xbfzsefmomgacn` and the
  Reversal `config/option` reference package.
- Negative finding: `dqzijtbjmcqnnv.sjijmguhcnryvq.qpfgpgrqdtskzu` (KeyCode) is imported but
  has no source or class file in the extracted corpus.

## JSON index

```json
[
  {"obf":"muykmylajrcgzz.gsyqlcjuwlsfny","role":"AbstractOption","evidence":"abstract generic <T>, implements gzexorphvgcbmi<T>; literals saving, Option Save; base of all option types","reversal":"AbstractOption","confidence":"[LOCAL] high"},
  {"obf":"muykmylajrcgzz.gzexorphvgcbmi","role":"Option interface","evidence":"interface extends nlsjhkzigxdwde, sumuegengdknbr, Cloneable, nebqwvucdvxyqq, acicqrptkgfhhc; literal Option#onUpdate failed","reversal":"ClientOption","confidence":"[INFERRED] medium"},
  {"obf":"muykmylajrcgzz.lntuesvegpadjf","role":"AbstractValueOption","evidence":"abstract extends gsyqlcjuwlsfny<T>; parent of cvxzwmhgrlnypq; holds value/default/codec","reversal":"AbstractValueOption","confidence":"[LOCAL] high"},
  {"obf":"muykmylajrcgzz.cvxzwmhgrlnypq","role":"AbstractKeybindOption","evidence":"abstract extends lntuesvegpadjf<T>, implements effhmjhagounra<T>; literals clashesWith, source; parent of rghasejmfutemn and wdsjuweixzradp","reversal":"AbstractKeybindOption","confidence":"[LOCAL] high"},
  {"obf":"muykmylajrcgzz.rghasejmfutemn","role":"ModifierKeybindOption","evidence":"extends AbstractKeybindOption<fajrokncsieayj>; static Set field; ctor (String,Codec,T,bool,bool,bool) matches Reversal exactly; literals CTRL + , ALT + , SHIFT + ; calls KeyBindManager.updateUniqueKeyBindStates","reversal":"ModifierKeybindOption","confidence":"[LOCAL] high"},
  {"obf":"muykmylajrcgzz.wdsjuweixzradp","role":"SimpleKeybindOption","evidence":"extends AbstractKeybindOption<qpfgpgrqdtskzu(KeyCode)>; literal Lunar Client (default category)","reversal":"SimpleKeybindOption","confidence":"[LOCAL] high"},
  {"obf":"muykmylajrcgzz.fajrokncsieayj","role":"KeyCombo","evidence":"alt/shift/control fields; literals alt, shift, control; codec field; value type of ModifierKeybindOption","reversal":"KeyCombo","confidence":"[LOCAL] high"},
  {"obf":"muykmylajrcgzz.acjtghpbeqrpuh","role":"AbstractBooleanOption","evidence":"abstract extends gsyqlcjuwlsfny<Boolean>","reversal":"AbstractBooleanOption","confidence":"[LOCAL] high"},
  {"obf":"muykmylajrcgzz.aynbpxlwfnocym","role":"AbstractByteOption","evidence":"abstract extends gsyqlcjuwlsfny<Byte>","reversal":"AbstractByteOption","confidence":"[LOCAL] high"},
  {"obf":"muykmylajrcgzz.bjahlgovwtlugm","role":"AbstractLongOption","evidence":"abstract extends gsyqlcjuwlsfny<Long>","reversal":"AbstractLongOption","confidence":"[LOCAL] high"},
  {"obf":"muykmylajrcgzz.mxtdclzqegfzwg","role":"AbstractFloatOption","evidence":"abstract extends gsyqlcjuwlsfny<Float>","reversal":"AbstractFloatOption","confidence":"[LOCAL] high"},
  {"obf":"muykmylajrcgzz.xdozniwontvxxw","role":"AbstractDoubleOption","evidence":"abstract extends gsyqlcjuwlsfny<Double>","reversal":"AbstractDoubleOption","confidence":"[LOCAL] high"},
  {"obf":"muykmylajrcgzz.oviozamaoiqyio","role":"AbstractShortOption","evidence":"abstract extends gsyqlcjuwlsfny<Short>","reversal":"AbstractShortOption","confidence":"[LOCAL] high"},
  {"obf":"muykmylajrcgzz.fttmpkfbhqeuyr","role":"AbstractIntegerOption","evidence":"abstract extends gsyqlcjuwlsfny<Integer>","reversal":"AbstractIntegerOption","confidence":"[LOCAL] high"},
  {"obf":"muykmylajrcgzz.jpzzxdiuvnslhv","role":"Generic value option","evidence":"extends lntuesvegpadjf<T>; literals name, description, choices","reversal":"DropdownOption family","confidence":"[INFERRED] medium"},
  {"obf":"muykmylajrcgzz.xhplxvmxynmqhn","role":"Generic choice option","evidence":"extends lntuesvegpadjf<T>; literals choices, _->this","reversal":"DynamicDropdownOption","confidence":"[INFERRED] medium"},
  {"obf":"muykmylajrcgzz.zfbtsccfreahhv","role":"AutoTextHotkeyOption","evidence":"string option implements bostlwerjvdxis; literal autoHotkey","reversal":"AutoTextHotkeyOption","confidence":"[LOCAL] high"},
  {"obf":"muykmylajrcgzz.cxjsbftrypfunq","role":"SoundOption","evidence":"string option; literals none, file:, custom:","reversal":"SoundOption","confidence":"[LOCAL] high"},
  {"obf":"muykmylajrcgzz.ranlfwcvghxttd","role":"Multi-select option","evidence":"extends lntuesvegpadjf<Set<String>>; literal _->this","reversal":"MultiSelectOption","confidence":"[INFERRED] medium"},
  {"obf":"muykmylajrcgzz.qintxgtpbzfawc","role":"ItemSelectOption","evidence":"extends ranlfwcvghxttd; literals potion, minecraft:water, minecraft:potion","reversal":"ItemSelectOption","confidence":"[LOCAL] high"},
  {"obf":"muykmylajrcgzz.qzlqkorkftnjav","role":"SetOption","evidence":"extends lntuesvegpadjf<Set<V>>; literal Value must be set!","reversal":"SetOption","confidence":"[INFERRED] medium"},
  {"obf":"muykmylajrcgzz.yqmkoozvtkiovi","role":"MapOption","evidence":"extends lntuesvegpadjf<Map<K,V>>; literal Value must be set!","reversal":"MapOption","confidence":"[INFERRED] medium"},
  {"obf":"muykmylajrcgzz.yfatypbqllqzre","role":"MultiNumberOption","evidence":"extends lntuesvegpadjf<List<T>>, T extends Number & Comparable; literals %.2f, names, integer","reversal":"MultiNumberOption","confidence":"[LOCAL] high"},
  {"obf":"muykmylajrcgzz.berwvweoizffyj","role":"ListOption","evidence":"extends lntuesvegpadjf<List<T>>; literal ModifiableListOption#add failed","reversal":"ListOption","confidence":"[LOCAL] high"},
  {"obf":"muykmylajrcgzz.mptyhmccliabmt","role":"EnumOption","evidence":"<T extends Enum<T> & zjwodbnplscerm>; literals value, hideRecommended, choices","reversal":"EnumOption","confidence":"[LOCAL] high"},
  {"obf":"muykmylajrcgzz.plidiellqmgeic","role":"TriStateOption","evidence":"extends mptyhmccliabmt<ikmnijgdwotoca>; literals value, choices","reversal":"TriStateOption","confidence":"[INFERRED] medium"},
  {"obf":"muykmylajrcgzz.hkajgsnmrxghae","role":"String dropdown option","evidence":"string option; literals value, name, choices","reversal":"NamedDropdownOption","confidence":"[INFERRED] medium"},
  {"obf":"muykmylajrcgzz.lnmkfvnctptioq","role":"Label option","evidence":"string option; literals .labels, ->this","reversal":"LabelOption","confidence":"[INFERRED] medium"},
  {"obf":"muykmylajrcgzz.rkhwupwpylwpdw","role":"Button-row option","evidence":"string option; literal .buttons","reversal":"ButtonOption","confidence":"[INFERRED] medium"},
  {"obf":"muykmylajrcgzz.thjyejlokuuhmu","role":"TextOption","evidence":"string option implements wtfcqomvgtalgw; builder yngmeqycydmhwu","reversal":"TextOption","confidence":"[INFERRED] medium"},
  {"obf":"muykmylajrcgzz.bliqayoonqoiaz","role":"FloatOption","evidence":"extends mxtdclzqegfzwg (AbstractFloatOption)","reversal":"FloatOption","confidence":"[LOCAL] high"},
  {"obf":"muykmylajrcgzz.fxmynhruaolgtw","role":"BooleanOption","evidence":"extends acjtghpbeqrpuh (AbstractBooleanOption)","reversal":"BooleanOption","confidence":"[LOCAL] high"},
  {"obf":"muykmylajrcgzz.xbypqowvbvnpmq","role":"Boolean option variant","evidence":"extends acjtghpbeqrpuh; builder nkiiccgzsrowky","reversal":"DefaultedBooleanOption","confidence":"[INFERRED] medium"},
  {"obf":"muykmylajrcgzz.nigltqpjheslmr","role":"ByteOption","evidence":"extends aynbpxlwfnocym (AbstractByteOption)","reversal":"ByteOption","confidence":"[LOCAL] high"},
  {"obf":"muykmylajrcgzz.vyfeimubnwnlxv","role":"ShortOption","evidence":"extends oviozamaoiqyio (AbstractShortOption)","reversal":"ShortOption","confidence":"[LOCAL] high"},
  {"obf":"muykmylajrcgzz.pmrvhbgmjjkerz","role":"DoubleOption","evidence":"extends xdozniwontvxxw (AbstractDoubleOption)","reversal":"DoubleOption","confidence":"[LOCAL] high"},
  {"obf":"muykmylajrcgzz.wufoihhfnbgyvf","role":"IntegerOption","evidence":"extends fttmpkfbhqeuyr (AbstractIntegerOption)","reversal":"IntegerOption","confidence":"[LOCAL] high"},
  {"obf":"muykmylajrcgzz.tywapacxvzklnav","role":"Chroma/color integer option","evidence":"extends wufoihhfnbgyvf; literal chroma","reversal":"ColorOption (int-backed)","confidence":"[LOCAL] medium"},
  {"obf":"muykmylajrcgzz.ouypewgvqmqxoi","role":"LongOption","evidence":"extends bjahlgovwtlugm (AbstractLongOption)","reversal":"LongOption","confidence":"[LOCAL] high"},
  {"obf":"muykmylajrcgzz.effhmjhagounra","role":"Option value-holder interface","evidence":"extends gzexorphvgcbmi<T>, bostlwerjvdxis","reversal":"option contract companion","confidence":"[INFERRED] low"},
  {"obf":"muykmylajrcgzz.bostlwerjvdxis","role":"Option marker interface","evidence":"empty interface implemented by keybind/text options","reversal":"marker","confidence":"[INFERRED] low"},
  {"obf":"muykmylajrcgzz.zjwodbnplscerm","role":"OptionEnumValue","evidence":"interface implemented by option enums; literals settings, name, description","reversal":"OptionEnumValue","confidence":"[LOCAL] high"},
  {"obf":"muykmylajrcgzz.dgajjwmsppzeka","role":"AdvancedOptionFlag","evidence":"enum values ADVANCED, DUPLICATE_KEY","reversal":"AdvancedOptionFlag","confidence":"[LOCAL] high"},
  {"obf":"muykmylajrcgzz.gtdvhbkvwhuvpu","role":"OptionCategory","evidence":"enum; literals general, general-52x52, performance","reversal":"OptionCategory","confidence":"[INFERRED] medium"},
  {"obf":"muykmylajrcgzz.gfpdbkoyqoabkd","role":"Option group enum","evidence":"constants GENERAL, PERFORMANCE, CONTROLS, FEATURE, REWIND","reversal":"OptionGroup","confidence":"[INFERRED] low"},
  {"obf":"muykmylajrcgzz.ikmnijgdwotoca","role":"TriState","evidence":"enum ids false, default, true; implements zjwodbnplscerm","reversal":"TriState","confidence":"[LOCAL] high"},
  {"obf":"muykmylajrcgzz.kwlbixhlwyxrvx","role":"OverrideTriState","evidence":"enum ids disabled, forceOn, forceOff","reversal":"OverrideTriState","confidence":"[LOCAL] high"},
  {"obf":"muykmylajrcgzz.qvtcgaqnqmlldz.pgpbjpscknnthw","role":"SettingsPage enum","evidence":"ids generalOptions, colorOptions, settings","reversal":"SettingsPage","confidence":"[LOCAL] medium"},
  {"obf":"ehoobxafxuyduw.hzitqutuaithdv","role":"AbstractOptionBuilder","evidence":"abstract <B extends ..., O extends Option<T>, T> implements yczowkfdmbvtvz<O,T>","reversal":"AbstractOptionBuilder","confidence":"[LOCAL] high"},
  {"obf":"ehoobxafxuyduw.xmulbanaapedhv","role":"OptionBuilderBase","evidence":"abstract extends hzitqutuaithdv","reversal":"OptionBuilderBase","confidence":"[INFERRED] medium"},
  {"obf":"ehoobxafxuyduw.yczowkfdmbvtvz","role":"OptionBuilder interface","evidence":"interface <O extends Option<T>, T>; lambdas _->this, _,_->this","reversal":"OptionBuilder","confidence":"[INFERRED] medium"},
  {"obf":"ehoobxafxuyduw.mywuberhdtbkdm","role":"OptionConfigException","evidence":"extends RuntimeException; message separator ' - '","reversal":"OptionConfigException","confidence":"[LOCAL] medium"},
  {"obf":"ehoobxafxuyduw.npfuyynwzcpduw.djuhxwlpiqhymx","role":"BooleanOptionBuilder","evidence":"abstract <B, O extends Option<Boolean>> extends AbstractOptionBuilder","reversal":"BooleanOptionBuilder","confidence":"[LOCAL] high"},
  {"obf":"ehoobxafxuyduw.npfuyynwzcpduw.elqoidxhneesqu","role":"ShortOptionBuilder","evidence":"builds Option<Short>; literal Min cannot be more than Max!","reversal":"ShortOptionBuilder","confidence":"[LOCAL] high"},
  {"obf":"ehoobxafxuyduw.npfuyynwzcpduw.jeanxuivaqpltz","role":"IntegerOptionBuilder","evidence":"builds Option<Integer>; same min/max guard","reversal":"IntegerOptionBuilder","confidence":"[LOCAL] high"},
  {"obf":"ehoobxafxuyduw.npfuyynwzcpduw.jrvrvjvbficpzq","role":"ByteOptionBuilder","evidence":"builds Option<Byte>; same min/max guard","reversal":"ByteOptionBuilder","confidence":"[LOCAL] high"},
  {"obf":"ehoobxafxuyduw.npfuyynwzcpduw.mjmaavojublqeh","role":"LongOptionBuilder","evidence":"builds Option<Long>; same min/max guard","reversal":"LongOptionBuilder","confidence":"[LOCAL] high"},
  {"obf":"ehoobxafxuyduw.npfuyynwzcpduw.smmdntbtdbcodv","role":"CharacterOptionBuilder","evidence":"builds Option<Character>","reversal":"CharacterOptionBuilder","confidence":"[LOCAL] high"},
  {"obf":"ehoobxafxuyduw.npfuyynwzcpduw.wjodbdkzhfkmhb","role":"DoubleOptionBuilder","evidence":"builds Option<Double>; same min/max guard","reversal":"DoubleOptionBuilder","confidence":"[LOCAL] high"},
  {"obf":"ehoobxafxuyduw.npfuyynwzcpduw.xtkvrkxtmxtxzw","role":"FloatOptionBuilder","evidence":"builds Option<Float>; same min/max guard","reversal":"FloatOptionBuilder","confidence":"[LOCAL] high"},
  {"obf":"emvevqbbdjxfxr.uczitbxybbdvxw.adzlcsffwqzvib","role":"OptionBaker (generic settings baker)","evidence":"generic <Setting extends rflgftecykwsyo<Setting>, Parent extends lnenjfxankmmeh<...>>; literals Category icons must be of type 'solid', dynamicCategory","reversal":"OptionBaker","confidence":"[LOCAL] medium"},
  {"obf":"emvevqbbdjxfxr.uczitbxybbdvxw.jmmpzniulkuvcy","role":"OptionBaker (settings pages)","evidence":"extends abstract baker, implements tgqyskfxikxghm<wjnvzszpjhgdlg>","reversal":"OptionBaker","confidence":"[INFERRED] medium"},
  {"obf":"emvevqbbdjxfxr.uczitbxybbdvxw.zjevyckdhimray","role":"OptionBaker (general options)","evidence":"sibling of jmmpzniulkuvcy","reversal":"OptionBaker","confidence":"[INFERRED] medium"},
  {"obf":"emvevqbbdjxfxr.uczitbxybbdvxw.lnenjfxankmmeh","role":"OptionBakerFactory","evidence":"generic <Setting, Parent>; holds settings node; inner type titoyebrvrlthj","reversal":"OptionBakerFactory","confidence":"[INFERRED] medium"},
  {"obf":"emvevqbbdjxfxr.uczitbxybbdvxw.pzyeskthrhdtik","role":"OptionBakerProvider","evidence":"interface <Setting, Parent>","reversal":"OptionBakerProvider","confidence":"[INFERRED] medium"},
  {"obf":"emvevqbbdjxfxr.uczitbxybbdvxw.qzgxhopwbknuco","role":"Options registry/composite","evidence":"interface; literal generalOptions","reversal":"OptionRegistrant","confidence":"[LOCAL] medium"},
  {"obf":"emvevqbbdjxfxr.nbofhllkewtrlb.rflgftecykwsyo","role":"SettingsNode root interface","evidence":"interface <Self>; literal _ -> this","reversal":"SettingsNode","confidence":"[INFERRED] medium"},
  {"obf":"emvevqbbdjxfxr.nbofhllkewtrlb.icgvovnlcwbtdm","role":"SettingsParent","evidence":"interface <Self> extends rflgftecykwsyo","reversal":"SettingsParent","confidence":"[INFERRED] medium"},
  {"obf":"emvevqbbdjxfxr.nbofhllkewtrlb.htojdhwuidotuj","role":"ModSettings","evidence":"implements icgvovnlcwbtdm<htojdhwuidotuj>; literals mod:, requireVersions(int...), ignoreVersions(int...)","reversal":"ModSettings","confidence":"[LOCAL] medium"},
  {"obf":"emvevqbbdjxfxr.rhzkkgrhmoqano.bfsnnsganutuve","role":"OptionHierarchyNode (tree element)","evidence":"generic interface <ON>; same generic shape as Reversal OptionHierarchyNode","reversal":"OptionHierarchyNode","confidence":"[INFERRED] medium"},
  {"obf":"emvevqbbdjxfxr.rhzkkgrhmoqano.dkkhgehailrmve","role":"SettingsParent node","evidence":"implements bfsnnsganutuve<Child>","reversal":"SettingsParent","confidence":"[INFERRED] medium"},
  {"obf":"emvevqbbdjxfxr.rhzkkgrhmoqano.ehexntvngydzbm","role":"SettingsSection","evidence":"implements bfsnnsganutuve<ehexntvngydzbm>; literal ' - '","reversal":"SettingsSection","confidence":"[INFERRED] medium"},
  {"obf":"emvevqbbdjxfxr.fctklmtxmkpch.wjnvzszpjhgdlg","role":"OptionTreeMapper","evidence":"extends abstract tree mapper over dkkhgehailrmve<Option<?>>","reversal":"OptionTreeMapper","confidence":"[LOCAL] high"},
  {"obf":"emvevqbbdjxfxr.fctklmtxmkpch.horlsaosfnzxoe","role":"OptionTreeMapper interface","evidence":"interface <IN extends bfsnnsganutuve<IN>, OUT extends bfsnnsganutuve<?>, Child> - identical generic shape to Reversal OptionTreeMapper","reversal":"OptionTreeMapper","confidence":"[LOCAL] high"},
  {"obf":"emvevqbbdjxfxr.fctklmtxmkpch.dpmaelccodbxuf","role":"AbstractTreeMapper","evidence":"abstract implements horlsaosfnzxoe","reversal":"Abstract tree mapper","confidence":"[INFERRED] medium"},
  {"obf":"emvevqbbdjxfxr.fctklmtxmkpch.idekflklqqcwfd","role":"OptionTreePruner","evidence":"extends wjnvzszpjhgdlg; literal Found option with hierarchy deeper than 30 for id: ","reversal":"OptionTreePruner","confidence":"[LOCAL] high"},
  {"obf":"emvevqbbdjxfxr.fctklmtxmkpch.tgqyskfxikxghm","role":"SettingsTreeBuilder contract","evidence":"generic <B extends horlsaosfnzxoe>","reversal":"SettingsTreeBuilder","confidence":"[INFERRED] medium"},
  {"obf":"emvevqbbdjxfxr.dbbwkvcuhzvwem","role":"JsonPersistable marker","evidence":"interface with no members in header","reversal":"JsonPersistable","confidence":"[INFERRED] low"},
  {"obf":"sbhndbamtnwekk.afkqirozcmtwzg","role":"OptionDataProvider","evidence":"interface; literal Option has no linked feature","reversal":"OptionDataProvider","confidence":"[LOCAL] high"},
  {"obf":"sbhndbamtnwekk.aqvjaiazfecomp","role":"OptionFeatureLink","evidence":"implements afkqirozcmtwzg; literal feature is marked non-null but is null","reversal":"OptionFeatureLink","confidence":"[LOCAL] high"},
  {"obf":"sbhndbamtnwekk.gooqiacbyqpsrm","role":"Option data snapshot","evidence":"implements Cloneable, ruqozytktnspky, otqoevakugofzj; literals value, default, isDefault","reversal":"OptionData","confidence":"[LOCAL] medium"},
  {"obf":"sbhndbamtnwekk.gxfqjskmbscjze","role":"OptionChildren","evidence":"holds List<Option<?>>; add/remove/getChildren; returns trait tdparxqcjgbkoi.qbrnuyxyzpzkoc","reversal":"OptionChildren","confidence":"[LOCAL] high"},
  {"obf":"sbhndbamtnwekk.qdmrzhbpczcnvg","role":"OptionUpdateListeners","evidence":"generic interface <T>","reversal":"OptionUpdateListeners","confidence":"[INFERRED] medium"},
  {"obf":"sbhndbamtnwekk.qndettmqccxsxu","role":"OptionIcon/display","evidence":"literal Option icons must be of type 'stroke'","reversal":"OptionDisplay","confidence":"[LOCAL] high"},
  {"obf":"sbhndbamtnwekk.tdparxqcjgbkoi","role":"OptionTraits","evidence":"static trait keys updates, display, badges, children, intercept, number_rules, feature_link, feature_id, lang_id, data_provider, component, debug_object, hide_from_api, is_global","reversal":"OptionTraits","confidence":"[LOCAL] high"},
  {"obf":"sbhndbamtnwekk.jdozqqddginivx.bixavecpcnddyn","role":"AbstractNumberRule","evidence":"abstract <T extends Number & Comparable<T>> implements fpwtnjkadpyxdc<T>","reversal":"AbstractNumberRule","confidence":"[LOCAL] high"},
  {"obf":"sbhndbamtnwekk.jdozqqddginivx.fpwtnjkadpyxdc","role":"NumberRule interface","evidence":"interface <T extends Number & Comparable<T>>; literals min, max","reversal":"NumberRule","confidence":"[LOCAL] high"},
  {"obf":"sbhndbamtnwekk.jdozqqddginivx.ioqexcyibbamrx","role":"DoubleNumberRange","evidence":"extends abstract rule; literal Double","reversal":"DoubleNumberRange","confidence":"[LOCAL] high"},
  {"obf":"sbhndbamtnwekk.jdozqqddginivx.lcmllphzgxuvgu","role":"FloatNumberRange","evidence":"literal Float","reversal":"FloatNumberRange","confidence":"[LOCAL] high"},
  {"obf":"sbhndbamtnwekk.jdozqqddginivx.lcovwwhwfiryxz","role":"IntegerNumberRange","evidence":"literal Integer","reversal":"IntegerNumberRange","confidence":"[LOCAL] high"},
  {"obf":"sbhndbamtnwekk.jdozqqddginivx.sutwzfqasigbot","role":"ByteNumberRange","evidence":"literal Byte","reversal":"ByteNumberRange","confidence":"[LOCAL] high"},
  {"obf":"sbhndbamtnwekk.jdozqqddginivx.vgmyewdukxzwcb","role":"ShortNumberRange","evidence":"literal Short","reversal":"ShortNumberRange","confidence":"[LOCAL] high"},
  {"obf":"sbhndbamtnwekk.jdozqqddginivx.vhzapnruimuxts","role":"LongNumberRange","evidence":"literal Long","reversal":"LongNumberRange","confidence":"[LOCAL] high"},
  {"obf":"zohdbjtbcikjid.pvlyhqshjddkoa","role":"CrosshairDrawOption","evidence":"extends acjtghpbeqrpuh (boolean option); literal crosshairDraw","reversal":"CrosshairDrawOption","confidence":"[LOCAL] high"},
  {"obf":"bhpewoijxhvutg.jerkmdnjhrjkte.dsplnkhucshlpu","role":"KeyBindManager","evidence":"updateUniqueKeyBindStates, deferKeyBindUpdates, runDeferredKeyBindUpdates, clashesListToReadable; maps key to owning options; iterates bridge$getKeyBindings()","reversal":"none (lang keys toggleKeybindClash, clashesWith corroborate)","confidence":"[LOCAL] high"},
  {"obf":"bhpewoijxhvutg.jerkmdnjhrjkte.jukwqtmphkkkou","role":"OptionWidget interface","evidence":"interface extends sumuegengdknbr; implemented by acxpejxooarfcg","reversal":"OptionWidget","confidence":"[INFERRED] medium"},
  {"obf":"bhpewoijxhvutg.jerkmdnjhrjkte.acxpejxooarfcg","role":"AbstractOptionWidget","evidence":"abstract implements jukwqtmphkkkou, vggzhqcnimnagm","reversal":"AbstractOptionWidget","confidence":"[INFERRED] medium"},
  {"obf":"bhpewoijxhvutg.jerkmdnjhrjkte.fptvuzeilaqkvu.wgzlycmwstkmau","role":"Generic option widget","evidence":"abstract <T extends Option<?>> extends acxpejxooarfcg implements abdcdgimbzyobz<T>","reversal":"generic option widget","confidence":"[INFERRED] medium"},
  {"obf":"bhpewoijxhvutg.jerkmdnjhrjkte.fptvuzeilaqkvu.bmnkzpvoehoikh","role":"AbstractKeybindWidget","evidence":"abstract <T extends Option<?>> extends wgzlycmwstkmau<T>","reversal":"AbstractKeybindWidget","confidence":"[INFERRED] medium"},
  {"obf":"bhpewoijxhvutg.jerkmdnjhrjkte.fptvuzeilaqkvu.mlhrzoylcrlewc","role":"ModifierKeybindWidget","evidence":"extends bmnkzpvoehoikh<rghasejmfutemn>; handles KEY_LSHIFT, KEY_LCONTROL, KEY_LMENU, KEY_NONE","reversal":"ModifierKeybindWidget","confidence":"[LOCAL] high"},
  {"obf":"bhpewoijxhvutg.jerkmdnjhrjkte.fptvuzeilaqkvu.mdeqcdkcmgtqip","role":"SimpleKeybindWidget","evidence":"extends bmnkzpvoehoikh<wdsjuweixzradp>","reversal":"SimpleKeybindWidget","confidence":"[LOCAL] high"},
  {"obf":"bhpewoijxhvutg.jerkmdnjhrjkte.zgwgfzqpddrsea","role":"Abstract GUI widget (UI base)","evidence":"abstract extends guqxwzteavxnzn, implements viyeftxhtqjajc, iqhqbbhellicit, vggzhqcnimnagm, ttgjmmsngprdpi, amzijsbwxtattv","reversal":"AbstractGuiWidget","confidence":"[INFERRED] medium"},
  {"obf":"szqtukmelnhzeu.nfqkzzifmvsonp.hqqfknkxowrwov.fzbqwgcpozyzvv.wvzaeypvoprlhq.jjuraehblaylxp","role":"Keybind toggle widget","evidence":"extends GUI widget; literal keyBindHint","reversal":"KeybindToggleWidget","confidence":"[LOCAL] medium"},
  {"obf":"szqtukmelnhzeu.nfqkzzifmvsonp.hqqfknkxowrwov.fzbqwgcpozyzvv.wvzaeypvoprlhq.opxhtvxyborapm","role":"Keybind option widget","evidence":"extends GUI widget; appends ' KeyBind' to option name","reversal":"KeybindOptionWidget","confidence":"[LOCAL] medium"},
  {"obf":"szqtukmelnhzeu.nfqkzzifmvsonp.hqqfknkxowrwov.fzbqwgcpozyzvv.wvzaeypvoprlhq.ztjrzbcxylumln","role":"Keybind reset widget","evidence":"extends GUI widget; literal keyBindHint","reversal":"KeybindResetWidget","confidence":"[LOCAL] medium"},
  {"obf":"kflpdlsnedgziu.wqplyigusdcloy","role":"ProfileManager","evidence":"implements iqhqbbhellicit, vcgpckbrrqrisb; writes profiles JSON; defaults Arena PvP, Hypixel Skyblock, UHC; defers keybind updates on switch; saves/loads eqmtygwjnmswyu services","reversal":"ProfileManager","confidence":"[LOCAL] high"},
  {"obf":"kflpdlsnedgziu.vcgpckbrrqrisb","role":"ProfileManager interface","evidence":"interface extends nkduuhipfowbcr, ruqozytktnspky","reversal":"ProfileManager contract","confidence":"[INFERRED] medium"},
  {"obf":"kflpdlsnedgziu.hzoyifykprgyhh","role":"Profile path resolver","evidence":"literals feather/configuration/profiles, profiles; existence check aafgazwzxvppck()","reversal":"profile storage helper","confidence":"[LOCAL] high"},
  {"obf":"kflpdlsnedgziu.vgtmeapnznebcn","role":"Profile interface","evidence":"interface implemented by wfogtbicsdcfjj","reversal":"Profile","confidence":"[INFERRED] medium"},
  {"obf":"kflpdlsnedgziu.wfogtbicsdcfjj","role":"Profile implementation","evidence":"implements vgtmeapnznebcn","reversal":"Profile impl","confidence":"[INFERRED] medium"},
  {"obf":"kflpdlsnedgziu.yazaoageohjkry","role":"ProfileData save/load","evidence":"final implements eqmtygwjnmswyu","reversal":"ProfileData","confidence":"[INFERRED] medium"},
  {"obf":"kflpdlsnedgziu.eqmtygwjnmswyu","role":"Saveable profile contract","evidence":"interface with save/load invoked by ProfileManager","reversal":"JsonPersistable","confidence":"[INFERRED] medium"},
  {"obf":"kflpdlsnedgziu.xwwnkvlikgyops.wlyizrobmjjeup","role":"Settings JSON codec","evidence":"1000+ line codec; default size maps keyed fps, cps, coordinates, boss bar, pack display, minimap; reads toggleKeybind, keybindSprint, keybindSneak; anchors TOP/BOTTOM/RIGHT/LEFT","reversal":"settings serialiser (OptionJsonProvider family)","confidence":"[LOCAL] high"},
  {"obf":"kflpdlsnedgziu.dbgurzbmlgaosz.ewxgirdasoenfa","role":"Feather profile importer","evidence":"literals profile.json, profile","reversal":"profile importer","confidence":"[LOCAL] high"},
  {"obf":"lqsdfpiyuvohnv.jszceyrhtfascq.tgasdbxbqbmyml","role":"Persistent config store","evidence":"returns config/lunar/persistent.json under the MC data dir","reversal":"config file (persistent)","confidence":"[LOCAL] high"},
  {"obf":"lqsdfpiyuvohnv.ykxxfxsdrevkdq","role":"Abstract config listener","evidence":"abstract implements gijaayjimwuxru; enabled flag, child listeners, init/onEnable/onDisable","reversal":"config module base","confidence":"[LOCAL] high"},
  {"obf":"lqsdfpiyuvohnv.gijaayjimwuxru","role":"Config listener interface","evidence":"interface hikvqqfjgfckjr() init, nsjyiktfbxfiho() unload","reversal":"config lifecycle","confidence":"[LOCAL] high"},
  {"obf":"lqsdfpiyuvohnv.pmnpigdxsdfhmc.dgfdfxldoewezk","role":"ConfigValue<T> interface","evidence":"generic interface extends hvgvovbfoybalk; static pbeigvkjgvxckf(listener, default)","reversal":"config value provider","confidence":"[LOCAL] medium"},
  {"obf":"lqsdfpiyuvohnv.pmnpigdxsdfhmc.qchrtgdixrpqzr","role":"ConfigValue<T> implementation","evidence":"implements dgfdfxldoewezk<T>","reversal":"config value impl","confidence":"[LOCAL] medium"},
  {"obf":"lqsdfpiyuvohnv.qzfimvkjznhefl.hbiageiolnnceg","role":"Config listener marker","evidence":"interface implemented by config listener classes","reversal":"listener contract","confidence":"[INFERRED] low"},
  {"obf":"ruwjotouvkybqe.xbfzsefmomgacn.pzwhqspcvurwop","role":"ConfigMigratorRegistry / migration driver","evidence":"imports all 48 migrators; fields mqxpjmefbmtaur, skgajftisvflbh; hemirtpjontkti(Object, JsonObject)","reversal":"migration registry","confidence":"[LOCAL] high"},
  {"obf":"ruwjotouvkybqe.xbfzsefmomgacn.pkiaprbawnelle","role":"ConfigMigrator interface","evidence":"zdxcqykbenwpen() from, lvvhascopezozx() to, hemirtpjontkti(target, JsonObject), ngzcbwdkogiwfo()","reversal":"migrator contract","confidence":"[LOCAL] high"},
  {"obf":"ruwjotouvkybqe.xbfzsefmomgacn.slibzgqdetljpd","role":"Migration version constants","evidence":"literal coreVersion; service-loaded version providers","reversal":"migration versions","confidence":"[LOCAL] high"},
  {"obf":"ruwjotouvkybqe.xbfzsefmomgacn.ggfrviygnqknnl","role":"Migration state record","evidence":"literals version, migrator-hash, hash, unverified","reversal":"migration state","confidence":"[LOCAL] high"},
  {"obf":"ruwjotouvkybqe.xbfzsefmomgacn.ukyzpocpavlswi","role":"Config backup / atomic-write manager","evidence":"literals .incomplete-, .replaced-, .legacy-adopted; version fields 2 and 4","reversal":"config file manager","confidence":"[LOCAL] high"},
  {"obf":"ruwjotouvkybqe.xbfzsefmomgacn.ejmkagkegyugwm","role":"ConfigMigrator service impl","evidence":"@AutoService(pkiaprbawnelle); delegates to pzwhqspcvurwop","reversal":"migrator service","confidence":"[LOCAL] high"},
  {"obf":"ruwjotouvkybqe.xbfzsefmomgacn.znljeicushkggi","role":"Migration bootstrap service","evidence":"@AutoService(ekiqxbyrbiftqh); section MAIN_MENU; priority Integer.MIN_VALUE; bootstrap(); file locks and Files","reversal":"config bootstrap","confidence":"[LOCAL] high"},
  {"obf":"ruwjotouvkybqe.xbfzsefmomgacn.aijrjwtockyrrr","role":"Setting key provider","evidence":"maps Option<?> or element to JSON key (oqpmoxjmyalsbs, orhtplwhxaxxjd)","reversal":"option key resolver","confidence":"[LOCAL] high"},
  {"obf":"ruwjotouvkybqe.xbfzsefmomgacn.vbqwnlerhkjtcz","role":"Legacy settings importer","evidence":"literals x, y, position; copies enabled and options into the new JSON shape","reversal":"legacy importer","confidence":"[LOCAL] high"},
  {"obf":"ruwjotouvkybqe.xbfzsefmomgacn.dlwbwfliduawss.zwvffqsnsbkhlg","role":"QuickPlay migrator","evidence":"literals QUICKPLAY, qpKeyBinds, options","reversal":"per-module migrator","confidence":"[LOCAL] high"},
  {"obf":"ruwjotouvkybqe.xbfzsefmomgacn.dlwbwfliduawss.lkrwbzzwjguvok","role":"SkyBlock migrator","evidence":"literals SKYBLOCK, sbCommandKeyBinds, options","reversal":"per-module migrator","confidence":"[LOCAL] high"}
]
```
