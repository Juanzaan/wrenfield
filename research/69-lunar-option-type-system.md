# 69 - Lunar option type system

Read-only research. Sources: the readable Lunar Reversal tree
`%TEMP%\swarm\web\Lunar-Client-Reversal` (Lunar 2.22.35-2637), the installed jar class tree
`%TEMP%\lunar-re` (Lunar 2.23.41), `research/data/lunar-reversal-modules.json`,
`research/data/lunar-modules-options.json`, and this repo's option consumers
(`crates/ojbs-core/src/modules.rs`, `crates/ojbs-core/src/mods_spec.rs`,
`java/ojbs-helper/src/OjbsScreen.java`, `java/ojbs-helper/src/OjbsHelper.java`).
No repo code was modified; this is the one new file.

Tags: **[LOCAL]** read from the artifact or data in this session; **[INFERRED]** deduced from
bytecode shape, call sites or stock config files, not observed running.

Version caveat: the `OptionFactory` source and every option class quoted below are from the
2.22.35 Reversal tree. The installed 2.23.41 jar keeps the same option classes under
obfuscated package names, so method-for-method drift between the two versions is
**[INFERRED]** none but not proven. The installed catalog still reports 1,553 options
(998 Boolean, 289 Color, 176 Float, 85 Integer, 4 Double, 1 Long) and 266 numeric options,
all with min and max (`research/57-lunar-module-catalog-diff.md`).

---

## 0. Summary

- `OptionFactory` has **42 static factory methods**, `method1` through `method42` **[LOCAL]**
  (`src/reference/java/com/moonsworth/lunar/client/config/option/OptionFactory.java:14-244`).
  They collapse to **28 distinct runtime kinds**: 6 numeric primitives plus 22 other
  kinds; the rest are convenience overloads (default-value and codec variants).
- Every factory returns a **builder/Data object**, never an option. The terminal build is
  `method31()` on most classes (per-class names vary in the remap: `IntegerOption.Data`
  uses `method11()`, `ListOption.Data` uses `method12()`), and the result implements
  `ClientOption<T>`.
- `ClientOption<T>` extends `OptionFactory`, so every built option can call the factory
  statics too (`ClientOption.java:27-34`).
- Values are persisted as **`mods.json`**: a root object keyed by module id, each module
  carrying an `options` object keyed by option id. Defaults are omitted. A colour with a
  non-default chroma child becomes a flat object, not a number.
- Only **six JSON shapes** cover all 42 methods: null, boolean, number, string, array,
  object. Everything else is a schema on top of those.
- Colour is an **ARGB `int`** (`0xAARRGGBB`) with three child options: chroma toggle,
  chroma speed (1-100, default 40) and chroma type (`wave`/`shift`). It is not HSB on disk;
  HSB exists only in the picker/animation.
- The current helper bridge cannot carry colour: `OjbsHelper.sanitizeOptionSpec` still
  whitelists only `boolean|int|float|enum` and rewrites anything else to `boolean`
  (`java/ojbs-helper/src/OjbsHelper.java`, current lines ~713-726). `OjbsScreen` already has
  a `TYPE_COLOR` row and HSV picker (~2840, ~1335-1620), so the value is dropped one layer
  earlier than the screen. This is the live half of G-03 **[LOCAL]**.
- The catalog harvests record the *factory method* but not the call-site codec, enum
  constants, colour capability flags or keybind flags; §6 lists exactly what is missing.

---

## 1. OptionFactory: the 42 methods

### 1.1 Two builder generations

The Reversal tree carries two parallel builder bases with identical shape:

| Generation | Base | Terminal | Field-type enum |
|---|---|---|---|
| new | `OptionBuilderBase<B, O, T>` implements `OptionSupplier<O, T>` | `method1()` final, calls `method29()` then `method30(method31())` | `DriverFieldTypeLegacy` |
| legacy | `AbstractOptionBuilder<B, O, T>` implements `OptionProvider<O, T>` | `method1()` final, same pipeline | `DriverFieldType` |

Both `DriverFieldTypeLegacy` and `DriverFieldType` are 23-constant enums with the same
names and string ids (`button`, `range`, `slider`, `checkbox`, `toggle`, `date`, `password`,
`radio`, `text`, `textarea`, `players`, `color_picker`, `dropdown`, `keybind`,
`multi_number`, `modifiable_list`, `packs`, `inventory_slots`, `category`,
`crosshair_preview`, `crosshair_preset_list`, `crosshair_draw`, `unknown`) **[LOCAL]**
(`main/java/.../driver/core/DriverFieldTypeLegacy.java`, `.../driver/DriverFieldType.java`).
The enum is metadata written into the menu JSON as `type`, not the widget selector.

Builder methods are named per class in the remap, so the same logical call can be
`method4(...)` in one class and `method2(...)` in another. Read the call site, not the name.
The common ones:

- `method2(T)` - set default value (`DefaultValueBuilder`)
- `method4(T)` - set default value (numeric and boolean builders)
- `method7(min, max)` / `method8(min, max)` - set range
- `method6(int)` - Float/Double rounding-step denominator
- `method20(Codec<T>)` - set codec; `method21()` - clear codec (not persisted)
- `method10(Function)` - menu data provider
- `method16(DriverFieldType)` - override the driver field type
- `method31()` - build (name varies per class)

### 1.2 Methods 1-19: single-value options

`range/step` is what the builder installs into `OptionTraits.field7` (`NumberRule`).
`mods.json` shows the value written by `AbstractOption#method1`; a bare cell means the value
is written directly, `{...}` means the wrapper object used when the option has children.

| # | factory returns | runtime class | driver | default | range / step | widget (`method25`) | `mods.json` |
|---|---|---|---|---|---|---|---|
| 1 | `DoubleOption.Data` | `DoubleOption extends AbstractDoubleOption` | `SLIDER` | `0.0` (`method4`) | `-Double.MAX..Double.MAX`, `method8`; step = `method6(int)` denominator | `NumberOptionWidget` | number |
| 2 | `FloatOption.Data` | `FloatOption extends AbstractFloatOption` | `SLIDER` | `0.0F` | `-Float.MAX..Float.MAX`, `method8`; step denominator | `NumberOptionWidget` | number |
| 3 | `LongOption.Data` | `LongOption extends AbstractLongOption` | `SLIDER` | `0L` | `Long.MIN..Long.MAX`, `method7` | `NumberOptionWidget` | number |
| 4 | `IntegerOption.Data` | `IntegerOption extends AbstractIntegerOption` | `SLIDER` | `0` | `Integer.MIN..Integer.MAX`, `method7` | `NumberOptionWidget` | number |
| 5 | `ShortOption.Data` | `ShortOption extends AbstractShortOption` | `SLIDER` | `0` | `-32768..32767`, `method7` | `NumberOptionWidget` | number |
| 6 | `ByteOption.Data` | `ByteOption extends AbstractByteOption` | `SLIDER` | `0` | `-128..127`, `method7` | `NumberOptionWidget` | number |
| 7 | `ToggleOption.ToggleOptionBuilder` | `ToggleOption extends AbstractBooleanOption` | `CHECKBOX` | `false` (`method4`) | - | `HoverInfoOptionWidget`, or `ExpandableListOptionWidget` when it has children | bool |
| 8 | `ColorOption.Data` | `ColorOption extends IntegerOption` | `COLOR_PICKER` | `0` | int rule `min..max` + force flags; `chromaSpeed` child `1..100` step 1; alpha/chroma flags | `ColorPickerOptionWidget` | int, or `{value:int, chroma?, chromaSpeed?, chromaType?}` |
| 9 | `EnumOption.Data<T>` | `EnumOption<T extends Enum<T> & OptionEnumValue>` | `RADIO` | none - the build throws `Value must be set!` | - | `CyclingEnumOptionWidget` | string id |
| 10 | `EnumOption.Data<T>` (default) | same | `RADIO` | the given constant | - | same | string id |
| 11 | `TriStateOption.Data` | `TriStateOption extends EnumOption<DefaultedBoolean>` | `RADIO` | `DefaultedBoolean.DEFAULT` | choices `false/default/true` | `ToggleGroupWidget` | `"false"`, `"default"` or `"true"` |
| 12 | `TextOption.Data` | `TextOption extends AbstractValueOption<String> implements EditState` | `TEXT` | `""` | `maxLen` `method3(int)`, default 256 | `CommandOptionWidget` | string |
| 13 | `SoundOption.Data` | `SoundOption extends AbstractValueOption<String>` | `DROPDOWN` | `"none"` | child `volume` int `0..100`, default 25 | `SoundListOptionWidget` | string, or `{value:"...", volume:int}` |
| 14 | `ButtonOption.Data` | `ButtonOption extends AbstractValueOption<String>` | `BUTTON` | its own id | button width default 70 | `TextOptionWidget` | never written (codec null) |
| 15 | `LabelOption.Data` | `LabelOption extends AbstractValueOption<String>` | `CATEGORY` | `""` | - | `SpacerWidget`, or `ListOptionRowWidget` with children | never written (codec null) |
| 16 | `AutoTextHotkeyOption.Data` | `AutoTextHotkeyOption extends AbstractValueOption<String>` | `KEYBIND` | unset (`null`) | child `ModifierKeybindOption`, index required | `KeybindCaptureWidget` | string + keybind child |
| 17 | `SimpleKeybindOption.Data` | `SimpleKeybindOption extends AbstractKeybindOption<KeyCode>` | `KEYBIND` | `KEY_NONE` | - | `KeybindResetWidget` | `"KEY_..."` |
| 18 | `ModifierKeybindOption.Data` | `ModifierKeybindOption extends AbstractKeybindOption<KeyCombo>` | `KEYBIND` | `KeyCombo(KEY_NONE)` | - | `KeybindToggleWidget` | `{value:"KEY_...", shift?, control?, alt?}` |
| 19 | `DynamicDropdownOption.Data` | `DynamicDropdownOption extends AbstractValueOption<String>` | `DROPDOWN` | `null` | provider `Callable<List<String>>` required | `SliderOptionWidget` (sic) | string |

Notes on 1-19:

- **Numeric clamp happens on the setter, not on load.** `IntegerOption#method1(Integer)`
  clamps against `NumberRule` before `super.method10`; `FloatOption`/`DoubleOption` also
  round to the step. But `AbstractOption#method10` (used by `load`) stores the raw value.
  So a hand-edited out-of-range `mods.json` value is kept until the UI touches it
  **[LOCAL]**.
- **Step is a denominator.** `FloatOption#method1` does
  `round(value * rule.method3()) / rule.method3()`, so `method6(100)` means 0.01. Integer
  types have no step method. `NumberRule.method6()` means "display as integer"
  (`method3() <= 1`); `FloatNumberRange` overrides it to `step == 1`.
- **Boolean codec is lenient**: `Nameplate.field35 = withAlternative(Codec.BOOL, STRING
  -> Boolean.parseBoolean)`; a JSON `"true"` loads as true.
- **Colour is an integer subclass** with three children; see §3.
- **Enum codec** is `Nameplate.method7(stringResolver(id, ...), ordinalCodec)`; plain JSON
  uses the string `id()`, compressed (NBT) uses ordinal. `EnumOption.Data` also exposes
  `choices` (all constants or the explicit subset) and `hideRecommended`.
- **TriState** is an `EnumOption<DefaultedBoolean>`; `orElse(fallback)` resolves
  `DEFAULT` to the fallback. Its Data also carries `field9` (render flag) and an optional
  lang key.
- **Text** has `maxLen` 256 by default and two consumer lists (commit/cancel) plus a
  sanitiser; it is an `EditState`.
- **Sound** is a string path (`"none"`, `"file:<path>"`, or a sound id) plus a `volume`
  child; `isFile()` keys on the `file:` prefix.
- **Button and Label are display-only**: codec null, so they never appear in `mods.json`;
  they exist to open a submenu or draw a heading.
- **Keybinds** register with the vanilla controls list. `SimpleKeybindOption` is a single
  `KeyCode`; `ModifierKeybindOption` is a `KeyCombo` with shift/control/alt.
- **DynamicDropdown** declares a `DROPDOWN` driver type but builds a `SliderOptionWidget`;
  its real UI is a slider over the provider's list **[LOCAL]**. That is a widget/type
  mismatch worth preserving if parity matters.

### 1.3 Methods 20-42: generic, collection and opaque options

All of these build `AbstractValueOption` subclasses whose element type is erased. The
factory call alone gives no codec; a call site supplies `Codec<T>` with `method20`.

| # | factory returns | runtime class | driver | default | `mods.json` |
|---|---|---|---|---|---|
| 20 | `MultiNumberOption.Data<T extends Number & Comparable<T>>` | `MultiNumberOption<T>` | `MULTI_NUMBER` | none - build throws | array of numbers, only if a codec was set |
| 21 | same, `(id, List<T> default)` | same | `MULTI_NUMBER` | the list | same |
| 22 | same, `(id, T... default)` | same | `MULTI_NUMBER` | the varargs list | same |
| 23 | `DropdownOption.Data<T>` | `DropdownOption<T>` | `DROPDOWN` | `null` | `T`, only if a codec was set |
| 24 | same, `(id, T default)` | same | `DROPDOWN` | the given value | same |
| 25 | `NamedDropdownOption.Data<T>` | `NamedDropdownOption<T>` | `DROPDOWN` | `null` | `T`, codec-dependent |
| 26 | same, `(id, T default)` | same | `DROPDOWN` | the given value | same |
| 27 | `MultiSelectOption.Data<MultiSelectOption,?>` | `MultiSelectOption extends AbstractValueOption<Set<String>>` | `MODIFIABLE_LIST` | empty set | array of strings |
| 28 | `ItemSelectOption.Data` | `ItemSelectOption extends MultiSelectOption` | `MODIFIABLE_LIST` | empty set | array of strings |
| 29 | `ListOption.Data<?, T>` | `ListOption<T>` | `MODIFIABLE_LIST` | empty list | array, codec-dependent |
| 30 | same, `(id, List<T> default)` | same | `MODIFIABLE_LIST` | the list | array |
| 31 | same, `(id, Codec<List<T>>)` | same | `MODIFIABLE_LIST` | the list | array |
| 32 | same, codec + `ScrollListWidget::new` | same | `MODIFIABLE_LIST` | the list | array |
| 33 | `SetOption.Data<V, S extends Set<V>>` | `SetOption<V,S>` | `UNKNOWN` | none - build throws | codec-dependent |
| 34 | same, `(id, S default)` | same | `UNKNOWN` | the set | codec-dependent |
| 35 | same, `(id, Codec<S>)` | same | `UNKNOWN` | the set | codec-dependent |
| 36 | `MapOption.Data<K,V,M extends Map<K,V>>` | `MapOption<K,V,M>` | `UNKNOWN` | none - build throws | codec-dependent |
| 37 | same, `(id, M default)` | same | `UNKNOWN` | the map | codec-dependent |
| 38 | same, `(id, Codec<M>)` | same | `UNKNOWN` | the map | codec-dependent |
| 39 | `OptionFactory.Data` | anonymous `AbstractOption<Void>` | `UNKNOWN` | `null` | never written (no value) |
| 40 | `OptionFactory.SimpleOptionBuilder<T>` | anonymous `AbstractValueOption<T>` | `UNKNOWN` | `null` | codec-dependent |
| 41 | same, `(id, T default)` | same | `UNKNOWN` | the given value | codec-dependent |
| 42 | same, `(id, Codec<T>)` | same | `UNKNOWN` | the given value | codec-dependent |

Consumption notes:

- `MultiNumberOption` keeps a `List<T>` and converts a `List<Double>` from the UI back to
  the element type of `get().get(0)` (Integer rounds, Float casts, Byte/Short/Long round,
  otherwise Double). Optional `names` label each slot.
- `DropdownOption` and `NamedDropdownOption` store `List<T> choices`; the named variant also
  stores `Function<T,String> display`. The JSON provider turns them into
  `choices: ["a", ...]` (dropdown) or `choices: [{id,name,description}, ...]`
  (namedDropdown).
- `MultiSelectOption`/`ItemSelectOption` are a `Set<String>`; `add`/`remove`/`contains`
  mutate through listeners. The codec is `Set<String>` via `Nameplate.method23(Codec.STRING)`
  (`Codec.list(STRING).xmap(HashSet, ArrayList)`), so the saved array order is HashSet
  iteration order, not insertion order. `ItemSelectOption` resolves each id against the
  runtime item registry.
- `ListOption` is an ordered list with `add`/`remove`/`contains`; `reverse` prepends,
  `elementCodec` enables parseUpdate from a single element, and `method32` swaps the
  widget factory to a scroll list.
- `SetOption`/`MapOption` mutate the stored collection in place and re-publish it through
  `method2(collection)`; no widget.
- `OptionFactory.Data` builds a `ClientOption<Void>` whose value is always null and whose
  setter does nothing. It is a spacer/holder.
- `SimpleOptionBuilder` builds a bare `AbstractValueOption<T>` with whatever codec and
  default were given - the only generic escape hatch.

### 1.4 How consumers read each kind

Every option exposes `get()` (public read; may resolve an alert/override) and
`getValue()` (the raw stored value). What a consumer calls on top:

| kind | consumer accessors |
|---|---|
| numeric 1-6 | `get()` boxed `Number`; `getValueAsString()`; setter `method1(T)` clamps to the `NumberRule` and rounds to the step |
| toggle 7 | `get()` `Boolean`; `isValue()` / `setValue(boolean)` on `AbstractBooleanOption`; listeners via `OptionUpdateListeners` |
| colour 8 | `getColor()` / `method13()` = ARGB, `method14(time)` = animated ARGB, `getAlpha()`, `method14()` = chroma on, `method11()` = speed |
| enum 9/10 | `get()` enum constant; its `id()` is the stable string |
| triState 11 | `get()` `DefaultedBoolean`; `orElse(fallback)` resolves `DEFAULT` |
| text 12 | `get()` String; `isEmpty()`; `EditState.isEditing()` |
| sound 13 | `get()` String; `isFile()`, `getFileName()`; volume child `method8()` |
| button 14 | `method7()` Runnable; `getWidth()`, `method8()` |
| label 15 | `getName()` (dynamic supplier or lang text) |
| autoText 16 | `get()` text plus `method7()` `ModifierKeybindOption` |
| keybind 17/18 | `get()` `KeyCode`/`KeyCombo`; `isKeyDown()`, `method7()` modifier-only check; registers in the vanilla controls list |
| dynamicDropdown 19 | `get()` String; choices from `method7().call()` |
| multiNumber 20-22 | `get()` `List<T>`; `method2(index)` formats one slot |
| dropdown 23/24 | `get()` T; choices `method7()` |
| namedDropdown 25/26 | `get()` T; choices `getOptions()`, display `method7()` |
| multiSelect 27/28 | `get()` `Set<String>`; `add`/`remove`/`contains` mutate through listeners |
| list 29-32 | `get()` `List<T>`; `add`/`remove`/`contains`/`method6(T)` toggles |
| set 33-35 | `get()` `S`; `method1(V)` / `method2(V)` mutate then republish |
| map 36-38 | `get()` `M`; `contains`, `method1(K,V)`, `method2(K)` mutate then republish |
| unit 39 | `get()` always `null`; setter is a no-op |
| simple 40-42 | `get()` T via the call-site codec |

### 1.5 Persistence: how `mods.json` is written and read

**[LOCAL]** `JsonPersistable` is the contract: `void load(JsonObject)`,
`void method1(JsonObject)`, `int priority()` (default 1000)
(`main/java/.../config/option/JsonPersistable.java`). `ModsSettings extends
FavoriteColorsConfig<Framework7Extension>` and names the file `mods.json`
(`ModsSettings.method5()`), under the version settings directory.
`JsonConfigurable` is the identical legacy interface.

`AbstractOption#method1(JsonObject)` rules (`AbstractOption.java:197-243`):

1. The key is `field4` = `getId()`, the option id exactly as declared (`backgroundColor`,
   `rightClick`).
2. If a codec exists **and** the value differs from the default, the value is encoded.
3. With no children, the encoded value is written directly under the id; if it is an empty
   object/array or JSON null it is not written at all.
4. With children, a wrapper `JsonObject` is used: the encoded value goes under `"value"`,
   then every child saves itself under its own id into the same wrapper. The wrapper is
   added only if non-empty.
5. If the value equals the default, `"value"` is omitted, but non-default children are
   still written (a colour with default ARGB but chroma on is `{chroma:true}`).
6. `JsonPersistable` traits attached to the option (for example `DefaultedBooleanOption`)
   write their own keys afterwards, ordered by `priority()`.

Whether a childless option takes rule 3 or rule 4 depends on `AbstractOption#method22()`
returning null or an empty collection; the stock profiles show both bare values and
wrapper objects, which implies null-on-empty **[INFERRED]**. Rule 3/4 as written matches
the observed files.

`AbstractOption#load(JsonObject)` mirrors it: missing key -> default; non-object element
-> parse the whole element with the codec; object -> parse `"value"` if present, then each
child loads from the same object by id.

The codec per factory method:

| factory | codec | JSON written |
|---|---|---|
| 1 | `Codec.DOUBLE` | number |
| 2 | `Codec.FLOAT` | number |
| 3 | `Codec.LONG` | number |
| 4 | `Codec.INT` | number |
| 5 | `Codec.SHORT` | number |
| 6 | `Codec.BYTE` | number |
| 7 | `Nameplate.field35 = withAlternative(BOOL, STRING)` | bool (string accepted on load) |
| 8 | `ColorOption.field8 = withAlternative(INT, Nameplate.field22)` | int (hex/decimal string accepted on load) |
| 9/10 | `OptionEnumValue` codec | string `id()` (ordinal only in compressed ops) |
| 11 | same over `DefaultedBoolean` | `"false"` / `"default"` / `"true"` |
| 12 | `Codec.STRING` | string |
| 13 | `Codec.STRING` | string |
| 14/15 | `null` | never |
| 16 | `Codec.STRING` | string |
| 17 | `stringResolver(Enum::name, valueOf(upper))` | `"KEY_..."` |
| 18 | `KeyCombo.field1` (record codec) | `{value, shift?, control?, alt?}` |
| 19 | `Codec.STRING` | string |
| 20-26, 29-38, 40-42 | call-site codec; null by default | codec-defined |
| 27/28 | `Nameplate.method23(Codec.STRING)` | array of strings |
| 39 | `null` | never |

Observed stock profiles (`src/main/resources/assets/profiles/*/mods.json`) **[LOCAL]**:

- toggles are bare booleans: `"rightClick": true`
- colours are flat objects: `"backgroundColor": {"value": 1543767044, "chroma": true}`
- multi-selects are string arrays: `"skyBlockTabWidgetHuds": ["Visitors", "Pests"]`
- keybinds are strings: `"skyBlockOpenCommandsUI": "KEY_Y"`, followed by separate
  `...Shift`, `...Control`, `...Alt` booleans (a composite pattern, not a `KeyCombo` object)
- numeric options are frequently **strings**: `"crosshairSize": "3.0"`,
  `"timeChangerTime": "-6000"`, `"blockOutlineWidth": "1.17"`, `"flyBoostAmount": "8"`

That last point conflicts with the current codecs, which write numbers and whose
`JsonOps.INSTANCE` path does not accept numeric strings (only codecs with a string
alternative do). The stock profiles are therefore either legacy/migrated data or read by a
different lenient path **[INFERRED]**. A faithful Rust model should accept number-or-string
on input for numeric kinds and always write numbers.

`OptionJsonProvider#provide` is a different JSON: the menu/driver model, not `mods.json`.
It emits `id`, `value`, `default`, `isDefault`, optional `description`, `children`,
`name`, `type`, `isHidden`, `icon`, `actionButton`, `badges`, and for numbers `min`, `max`,
`forceMin`, `forceMax`, `value_type`, `roundTo`. Do not use it as the persistence schema.

---

## 2. Class hierarchy

### 2.1 Option interfaces and abstract bases

```
ClientOption<T>  (interface)
  extends OptionFactory, OptionSupplier<ClientOption<T>, T>, JsonPersistable,
          TraitHost, TraitMutator, Calculator2, Cloneable
  ├─ AbstractOption<T>  (implements ClientOption<T>, GuiRewindhandlers2)
  │  ├─ AbstractValueOption<T>
  │  │  ├─ EnumOption<T extends Enum<T> & OptionEnumValue>
  │  │  │  └─ TriStateOption                    (EnumOption<DefaultedBoolean>)
  │  │  ├─ NamedDropdownOption<T>
  │  │  │  └─ CyclingDropdownOption<T>          (abstract)
  │  │  ├─ DropdownOption<T>
  │  │  ├─ MultiNumberOption<T extends Number & Comparable<T>>
  │  │  ├─ MultiSelectOption                   (AbstractValueOption<Set<String>>)
  │  │  │  └─ ItemSelectOption
  │  │  ├─ ListOption<T>
  │  │  ├─ SetOption<V, S extends Set<V>>
  │  │  ├─ MapOption<K, V, M extends Map<K, V>>
  │  │  ├─ TextOption                          (implements EditState)
  │  │  ├─ SoundOption
  │  │  ├─ ButtonOption
  │  │  ├─ LabelOption
  │  │  ├─ AutoTextHotkeyOption
  │  │  ├─ DynamicDropdownOption
  │  │  └─ AbstractKeybindOption<T>
  │  │     ├─ SimpleKeybindOption              (T = KeyCode)
  │  │     └─ ModifierKeybindOption            (T = KeyCombo)
  │  ├─ AbstractBooleanOption                  (AbstractOption<Boolean>)
  │  │  ├─ ToggleOption
  │  │  ├─ CategoryOption
  │  │  └─ CrosshairDrawOption
  │  ├─ AbstractIntegerOption                  (AbstractOption<Integer>)
  │  │  └─ IntegerOption
  │  │     └─ ColorOption
  │  ├─ AbstractFloatOption  └─ FloatOption
  │  ├─ AbstractDoubleOption └─ DoubleOption
  │  ├─ AbstractLongOption   └─ LongOption
  │  ├─ AbstractShortOption  └─ ShortOption
  │  └─ AbstractByteOption   └─ ByteOption
  ├─ ConditionalOption<T>                      (decorator, delegates to one option)
  ├─ GuardedOption<T>                          (decorator, blocks writes while guarded)
  ├─ CompositeOption<T>                        (delegates to ClientOption<T>[])
  └─ OptionCombiner<T>                         (delegates to ClientOption<T>[])
```

Adjacent "enabled state" wrappers are not `ClientOption`s:

```
ModEnabledState
  ├─ EnabledOption
  │  └─ DefaultedBooleanOption              (also implements JsonConfigurable)
  ├─ FixedBooleanOption
  └─ CompoundBooleanOption                  (AND/OR over ClientOption<Boolean>[] via OptionCombiner)
```

### 2.2 Builder hierarchy

```
OptionSupplier<O extends ClientOption<T>, T>
  ├─ OptionBuilderBase<B, O, T>                    (new; DriverFieldTypeLegacy)
  │  ├─ DefaultValueBuilder<B, O, T>               (method2 sets default)
  │  │  ├─ EnumOption.Data
  │  │  ├─ DropdownOption.Data
  │  │  ├─ NamedDropdownOption.Data
  │  │  ├─ MultiSelectOption.Data
  │  │  ├─ MultiNumberOption.Data
  │  │  ├─ ListOption.Data
  │  │  ├─ SetOption.Data
  │  │  ├─ MapOption.Data
  │  │  ├─ TextOption.Data
  │  │  ├─ SoundOption.Data
  │  │  ├─ DynamicDropdownOption.Data
  │  │  ├─ SimpleOptionBuilder
  │  │  └─ AbstractKeybindOption.KeybindOptionBuilder
  │  │     ├─ SimpleKeybindOption.Data
  │  │     └─ ModifierKeybindOption.Data
  │  ├─ BooleanOptionBuilder
  │  │  ├─ ToggleOption.ToggleOptionBuilder
  │  │  └─ CategoryOption.Data
  │  ├─ IntegerRangeOptionBuilder  └─ ColorOption.Data
  │  ├─ FloatSliderOptionBuilder
  │  ├─ DoubleRangeOptionBuilder
  │  ├─ LongSliderOptionBuilder
  │  ├─ ShortSliderOptionBuilder
  │  └─ ByteRangeOptionBuilder
  └─ AbstractOptionBuilder<B, O, T>                (legacy; DriverFieldType)
     └─ same family shape
```

`OptionFactory.Data` and `OptionFactory.SimpleOptionBuilder` are nested in the factory
interface itself.

### 2.3 Supporting interfaces and types

| Type | Role |
|---|---|
| `OptionSupplier<O,T>` / `OptionProvider<O,T>` | builder contract: `getId()`, `O method1()` |
| `OptionDataProvider extends DriverDataProvider, JsonProvider` | menu JSON provider (`provide()`), implemented by `OptionJsonProvider` |
| `OptionJsonProvider` | default provider: `{id,value,default,isDefault,children,name,...}`; subclassed per option type |
| `OptionDisplay` / `DisplaySpec` | name, type, icon, hidden predicate, action button |
| `JsonPersistable` / `JsonConfigurable` | `load`/save/priority |
| `NumberRule<T>` / `AbstractNumberRule<T>` | min, max, forceMin, forceMax, step, value_type, slider-to-value conversion, JSON metadata |
| `IntegerNumberRange`, `FloatNumberRange`, `LongNumberRange`, `ShortNumberRange`, `ByteNumberRange`, `DoubleNumberRule` | concrete number rules |
| `NumberRangeConfigurator`, `SteppedNumberRangeConfigurator`, `ConfigRangeBuilder` | fluent range helpers |
| `OptionEnumValue` | enum contract: `id()`, optional icon/description; provides the enum codec |
| `TriState`, `DefaultedBoolean`, `BooleanOption`, `NamedColorOption`, `OverrideTriState` | enum values used by options |
| `OptionFlag` / `AdvancedOptionFlag` | badges (`ADVANCED`, `DUPLICATE_KEY`) |
| `OptionCategory` | `GENERAL`, `PERFORMANCE`, `CONTROLS`, `FEATURE`, `REWIND` |
| `OptionTraits` | trait keys: `updates`, `display`, `badges`, `children`, `intercept`, `is_global`, `number_rules`, `feature_link`, `feature_id`, `lang_id`, `data_provider`, `custom_component`, `debug_object`, `hide_from_api` |
| `KeyBind` / `KeyCombo` | key + alt/shift/control; `KeyCombo.field1` and `KeyBind.field1` are record codecs |
| `TriState` vs `DefaultedBoolean` vs `BooleanOption` | three near-identical tri-values: `disabled/forceOn/forceOff`, `false/default/true`, `false/default/true` |

### 2.4 Widgets, by option class

| Option | Widget |
|---|---|
| all numeric options | `NumberOptionWidget` |
| `ToggleOption` | `HoverInfoOptionWidget`, or `ExpandableListOptionWidget` with children |
| `ColorOption` | `ColorPickerOptionWidget` |
| `EnumOption` | `CyclingEnumOptionWidget` |
| `TriStateOption` | `ToggleGroupWidget` |
| `TextOption` | `CommandOptionWidget` |
| `SoundOption` | `SoundListOptionWidget` |
| `ButtonOption` | `TextOptionWidget` |
| `LabelOption` | `SpacerWidget` / `ListOptionRowWidget` |
| `AutoTextHotkeyOption` | `KeybindCaptureWidget` |
| `SimpleKeybindOption` | `KeybindResetWidget` |
| `ModifierKeybindOption` | `KeybindToggleWidget` |
| `DynamicDropdownOption` | `SliderOptionWidget` |
| `MultiNumberOption` | `MultiNumberOptionWidget` |
| `DropdownOption` | `DeviceSelectOptionWidget` |
| `NamedDropdownOption` | `NavigationButtonWidget` |
| `MultiSelectOption` / `ItemSelectOption` | `CrosshairEditorWidget` |
| `ListOption` | `MultiSelectWidget` |
| `SetOption`, `MapOption`, `OptionFactory.Data`, `SimpleOptionBuilder` | none (`AbstractOption.method25` returns null) |
| `CategoryOption` | `CollapsibleListOptionWidget` |
| `CrosshairDrawOption` | `CrosshairPreviewWidget` |

Interaction is owned by the widget: `ColorPickerOptionWidget` expands on click and runs
the SV/hue/alpha/hex/swatch flow in §3.3; the number slider drags with Shift precision and
draws notches (`research/52` §3.9); keybind widgets capture a key and clear on Esc or
left-click (`research/52` §3.10). Click-to-flip for toggles, cycle for enum chips, open-list
for dropdowns, add/remove rows for multi-select and list widgets, and edit/commit for text
fields are **[INFERRED]** from the widget class names - no menu session was run in this
pass.

---

## 3. Colour options

### 3.1 Value model

`ColorOption extends IntegerOption`, so its value is a signed Java `int` holding
**ARGB**, `0xAARRGGBB` **[LOCAL]** (`ColorOption.java`, `ThreadModuleDump23.method10` builds
`(alpha << 24) | (red << 16) | (green << 8) | blue`).

Constructor state (`ColorOption`):

| field | meaning | default |
|---|---|---|
| inherited value/default | ARGB int | 0 |
| `field9` `ToggleOption` id `chroma` | animated colour on/off | false unless `Data.method14()` |
| `field10` `IntegerOption` id `chromaSpeed` | animation speed | 40, range 1-100 step 1 |
| `field11` `EnumOption<Gui2Extension>` id `chromaType` | `wave` or `shift` | `WAVE` |
| `field12` | capability flag returned by `method9()`; `Data.method15()` clears it | true |
| `field13` | **alpha support** returned by `method10()`; when false every setter forces alpha `0xFF` | true |

`Data.method16()`/`method18(false)` clears alpha support; `Data.method15()`/`method17(false)`
clears `field12` (interpreted here as chroma capability **[INFERRED]** from the picker's
use of `method9()` around the chroma controls).

Accessors: `method13()` = ARGB with alpha forced, `getColor()` = `method13()`,
`method14(float time)` = animated ARGB, `getAlpha()` = alpha byte,
`method11()` = chroma speed, `method14()` = chroma toggle, `method10()` = alpha support,
`method9()` = the other capability flag.

### 3.2 Persistence

Codec: `Codec.withAlternative(Codec.INT, Nameplate.field22)`.

`Nameplate.field22` accepts a string starting `#` as hex (`Long.parseLong(rest, 16)`), else
`Integer.decode` (`"0x..."`, `"#..."`, decimal). A 6-digit `#RRGGBB` therefore yields alpha
0; the setter only forces `FF` when the option has no alpha support. It always writes a
decimal string (`var0 + ""`), but the primary `Codec.INT` wins on write, so **current saves
write a JSON number**.

On disk, with children:

```json
{
  "backgroundColor": { "value": 1543767044, "chroma": true },
  "borderColor": { "value": -1627389952 },
  "menuColor": { "chromaSpeed": 60 }
}
```

- `value` is omitted when the ARGB equals the default.
- `chroma`, `chromaSpeed`, `chromaType` are separate child options written only when they
  differ from their defaults. They are flat siblings of `value`, not nested under it.
- The loader also accepts a legacy object form via `ColorOption.method10(String)`:
  `chroma` as a **nested object** `{chroma, chromaSpeed, chromaType}`, plus `hex`, `hue`,
  `saturation`, `brightness` and `opacity` (opacity only when alpha is supported).
- `ColorOption.method1(Integer)` forces the alpha byte to `0xFF` (RGB kept) when alpha is
  unsupported.

### 3.3 Picker and animation math

Picker geometry (`ColorPickerOptionWidget`, documented in `research/52-lunar-menu-ui-loader-re.md`
§3.8) **[LOCAL]**:

- SV square 114 x (h-20): `u = (mouseX - svX) / (114 + offset - 2)`,
  `v = 1 - (mouseY - svY) / (h - 20 - 2)`, both clamped; sets saturation = u,
  brightness = v.
- Hue column 9 px: `v = (mouseY - (y + 15)) / (h - 22)`, clamped; `setHue(v)`.
- Alpha column 9 px: marker at `1 - alpha/255`; drag computes
  `a = 1 - (mouseY - (y + 15)) / (h - 22)` and sets alpha.
- Hex field: 8 chars max, strips `[^0-9A-F]`, upper-cases, zero-pads, forces `FF` alpha
  when unsupported.
- Collapsed row: swatch 10x10, `#AARRGGBB` text, favourite and reset buttons.

Conversions (`ThreadModuleDump23`):

- `method38(h, s, b)` = HSB to ARGB (Java `HSBtoRGB` algorithm), always alpha `0xFF`.
- `method39(argb)` = ARGB to `[h, s, b]` floats.
- `method8(argb)` = alpha as 0..1; `method26(argb, a)` = replace alpha.
- `method50(h, s, b, a)` = `java.awt.Color.getHSBColor` then set the alpha byte;
  `method49(h, s, b)` is the same with alpha 0.

Chroma animation (`ColorOption.method14(time)` + `Gui2Extension`):

```
t = scaledWidth + scaledHeight - time          // time from the caller
WAVE:  d = (100.1 - speed) / 100
       h = ((nowMillis + t * 2.0e7 * d) / (1.0e10 * d)) % 1
SHIFT: d = (100.1 - speed) / 100
       h = (nowMillis / (1.0e10 * d)) % 1
result = alpha << 24 | Color.HSBtoRGB(h, saturation, brightness) & 0xFFFFFF
```

`nowMillis` is `ThreadModuleDump63.method15()` **[INFERRED]** current time in millis.
Alpha and the base S/B come from the stored colour; only hue is animated.

### 3.4 Mapping 289 colour options into our registry

Current state: `OptionKind::Color` already exists in `crates/ojbs-core/src/mods_spec.rs`, and
`OjbsScreen` has a `TYPE_COLOR` row and HSV picker. The break is
`OjbsHelper.sanitizeOptionSpec`, which rewrites any type outside
`boolean|int|float|enum` to `boolean`, so a colour spec never reaches the screen
**[LOCAL]** (current lines ~713-726; the earlier `research/49` line reference has moved).

Recommended representation, one entry per colour option:

| field | value |
|---|---|
| `key` | Lunar option id, verbatim camelCase (`backgroundColor`) |
| `kind` | `Color { supports_alpha, chroma_capable, min, max, force_min, force_max }` |
| `default` | `ColorValue { argb, chroma: false, speed: 40, type: Wave }` |
| override | `ColorValue` |

- **Default ARGB** comes from `lunar-modules-options.json`, where colour defaults are
  `{r,g,b,a}` objects: `argb = a<<24 | r<<16 | g<<8 | b`. (The Reversal catalog's colour
  defaults are truncated strings such as `"1862270976)"`; use the installed catalog.)
- **289** colour entries exist in `lunar-modules-options.json`. A recount groups them under
  **52** module ids (doc 57 says 60 - the option count is exact, the module count differs
  by counting method). Largest: `hitbox` 40, `tier-tagger` 15, `ping` 11,
  `overlay-mod` 10, `tab` 10, `armorstatus` 9, `skyblock` 9.
- Store the full `ColorValue` in config but serialize with defaults omitted, so our
  `mods.json` is byte-compatible with Lunar's flat object.
- UI: map `OptionKind::Color` to `TYPE_COLOR`, extend `sanitizeOptionSpec` to pass
  `color`, and keep the current `#AARRGGBB` hex convention (matches Lunar's display,
  though Lunar's loader also accepts 6-digit `#RRGGBB`).
- Chroma controls are per-option children; a first pass can ship ARGB only and keep
  chroma/speed/type in the value struct so no data is lost on round-trip.

---

## 4. Proposed Rust data model

Design rules:

1. `FactoryMethod` names all 42 entry points; `OptionType` is the semantic kind the
   factory produces; `OptionValue` is the exact JSON shape `mods.json` carries.
2. `OptionValue` is JSON-shaped, not Java-shaped: it keeps number width (`serde_json::Number`),
   string, bool, array and ordered object. Typed accessors (`ColorValue`, `KeyCombo`) sit on
   top.
3. Objects are `Vec<(String, OptionValue)>` so Lunar's key order survives a round-trip.
4. Defaults are omitted on write, matching `AbstractOption#method1`.
5. Spec (static, in the registry) and value (dynamic, in config) are separate types.

The following block compiles as a `serde`/`serde_json` crate and was checked with
`cargo test` (three round-trip tests: factory numbering, JSON shape, colour/keybind
default omission):

```rust
//! Typed model of Lunar's option surface.
//!
//! One [`FactoryMethod`] per `OptionFactory.methodN`, one [`OptionType`] per
//! semantic kind, and one [`OptionValue`] that is shape-for-shape the JSON
//! written into `mods.json`.

use std::fmt;

use serde::de::{self, Deserializer, MapAccess, SeqAccess, Visitor};
use serde::ser::{SerializeMap, SerializeSeq, Serializer};
use serde::{Deserialize, Serialize};
use serde_json::{Number, Value};

/// The 42 `OptionFactory.methodN` entry points.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum FactoryMethod {
    Method1, Method2, Method3, Method4, Method5, Method6, Method7,
    Method8, Method9, Method10, Method11, Method12, Method13, Method14,
    Method15, Method16, Method17, Method18, Method19, Method20, Method21,
    Method22, Method23, Method24, Method25, Method26, Method27, Method28,
    Method29, Method30, Method31, Method32, Method33, Method34, Method35,
    Method36, Method37, Method38, Method39, Method40, Method41, Method42,
}

impl FactoryMethod {
    /// 1-based number as used in the source (`OptionFactory.method7` -> 7).
    pub const fn number(self) -> u8 {
        self as u8 + 1
    }
}

/// Primitive payload of a numeric option.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum NumberKind { Byte, Short, Int, Long, Float, Double }

/// JSON payload shape a generic option's codec produces. `Unknown` is the
/// honest answer when only the factory method is known: `T` is erased and the
/// codec is supplied by the call site.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ValueShape { Unknown, Bool, Number(NumberKind), Text, Enum, Keybind, Json }

/// Animated colour mode, mirroring `Gui2Extension` (`wave`, `shift`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ChromaType { #[default] Wave, Shift }

/// Semantic kind of one option. Ranges, choices and flags live here, not in
/// the value, because they are fixed by the call site when the option is built.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum OptionType {
    /// method1..method6: one variant per primitive, range always present.
    Number {
        number: NumberKind,
        min: Number,
        max: Number,
        /// Float/Double only: denominator of the rounding step (0 = none).
        step: u32,
        force_min: bool,
        force_max: bool,
    },
    /// method7
    Toggle,
    /// method8: an ARGB integer with an integer range rule and three children.
    Color {
        supports_alpha: bool,
        chroma_capable: bool,
        min: Number,
        max: Number,
        force_min: bool,
        force_max: bool,
    },
    /// method9/method10
    Enum { choices: Vec<String> },
    /// method11
    TriState,
    /// method12
    Text { max_len: usize },
    /// method13
    Sound,
    /// method14
    Button,
    /// method15
    Label,
    /// method16
    AutoTextHotkey { index: i32, keybind: Box<OptionType> },
    /// method17
    Keybind {
        disabled_in_gui: bool,
        ignore_recent_key_press: bool,
        show_in_controls: bool,
        ignore_clashing: bool,
    },
    /// method18
    ModifierKeybind {
        disabled_in_gui: bool,
        ignore_recent_key_press: bool,
        show_in_singleplayer: bool,
    },
    /// method19
    DynamicDropdown,
    /// method20..method22
    MultiNumber { names: Vec<String>, element: ValueShape },
    /// method23/method24
    Dropdown { element: ValueShape },
    /// method25/method26
    NamedDropdown { element: ValueShape },
    /// method27
    MultiSelect { choices: Vec<String> },
    /// method28
    ItemSelect,
    /// method29..method32
    List { scroll: bool, reverse: bool, element: ValueShape },
    /// method33..method35
    Set { element: ValueShape },
    /// method36..method38
    Map { key: ValueShape, value: ValueShape },
    /// method39: a `ClientOption<Void>` with no value and no widget.
    Unit,
    /// method40..method42: a codec-supplied `T`.
    Simple { value: ValueShape },
}

impl OptionType {
    /// The semantic kind a bare factory call produces, before call-site
    /// configuration (codecs, choices, range overrides) is applied.
    pub fn from_factory(method: FactoryMethod) -> Self {
        let number = |number: NumberKind, min: Number, max: Number, step: u32| OptionType::Number {
            number, min, max, step, force_min: true, force_max: true,
        };
        match method {
            FactoryMethod::Method1 => number(NumberKind::Double, finite(-f64::MAX), finite(f64::MAX), 0),
            FactoryMethod::Method2 => number(
                NumberKind::Float,
                finite(-f64::from(f32::MAX)),
                finite(f64::from(f32::MAX)),
                0,
            ),
            FactoryMethod::Method3 => number(NumberKind::Long, Number::from(i64::MIN), Number::from(i64::MAX), 0),
            FactoryMethod::Method4 => number(NumberKind::Int, Number::from(i32::MIN), Number::from(i32::MAX), 0),
            FactoryMethod::Method5 => number(NumberKind::Short, Number::from(i16::MIN), Number::from(i16::MAX), 0),
            FactoryMethod::Method6 => number(NumberKind::Byte, Number::from(i8::MIN), Number::from(i8::MAX), 0),
            FactoryMethod::Method7 => OptionType::Toggle,
            FactoryMethod::Method8 => OptionType::Color {
                supports_alpha: true,
                chroma_capable: true,
                min: Number::from(i32::MIN),
                max: Number::from(i32::MAX),
                force_min: true,
                force_max: true,
            },
            FactoryMethod::Method9 | FactoryMethod::Method10 => OptionType::Enum { choices: Vec::new() },
            FactoryMethod::Method11 => OptionType::TriState,
            FactoryMethod::Method12 => OptionType::Text { max_len: 256 },
            FactoryMethod::Method13 => OptionType::Sound,
            FactoryMethod::Method14 => OptionType::Button,
            FactoryMethod::Method15 => OptionType::Label,
            FactoryMethod::Method16 => OptionType::AutoTextHotkey {
                index: 0,
                keybind: Box::new(OptionType::ModifierKeybind {
                    disabled_in_gui: false,
                    ignore_recent_key_press: false,
                    show_in_singleplayer: true,
                }),
            },
            FactoryMethod::Method17 => OptionType::Keybind {
                disabled_in_gui: false,
                ignore_recent_key_press: false,
                show_in_controls: false,
                ignore_clashing: false,
            },
            FactoryMethod::Method18 => OptionType::ModifierKeybind {
                disabled_in_gui: false,
                ignore_recent_key_press: false,
                show_in_singleplayer: true,
            },
            FactoryMethod::Method19 => OptionType::DynamicDropdown,
            FactoryMethod::Method20 | FactoryMethod::Method21 | FactoryMethod::Method22 => OptionType::MultiNumber {
                names: Vec::new(),
                element: ValueShape::Unknown,
            },
            FactoryMethod::Method23 | FactoryMethod::Method24 => OptionType::Dropdown { element: ValueShape::Unknown },
            FactoryMethod::Method25 | FactoryMethod::Method26 => OptionType::NamedDropdown { element: ValueShape::Unknown },
            FactoryMethod::Method27 => OptionType::MultiSelect { choices: Vec::new() },
            FactoryMethod::Method28 => OptionType::ItemSelect,
            FactoryMethod::Method29 | FactoryMethod::Method30 | FactoryMethod::Method31 => OptionType::List {
                scroll: false,
                reverse: false,
                element: ValueShape::Unknown,
            },
            FactoryMethod::Method32 => OptionType::List {
                scroll: true,
                reverse: false,
                element: ValueShape::Unknown,
            },
            FactoryMethod::Method33 | FactoryMethod::Method34 | FactoryMethod::Method35 => OptionType::Set {
                element: ValueShape::Unknown,
            },
            FactoryMethod::Method36 | FactoryMethod::Method37 | FactoryMethod::Method38 => OptionType::Map {
                key: ValueShape::Unknown,
                value: ValueShape::Unknown,
            },
            FactoryMethod::Method39 => OptionType::Unit,
            FactoryMethod::Method40 | FactoryMethod::Method41 | FactoryMethod::Method42 => OptionType::Simple {
                value: ValueShape::Unknown,
            },
        }
    }
}

fn finite(value: f64) -> Number {
    Number::from_f64(value).expect("constant bounds are finite")
}

/// One JSON value exactly as `mods.json` carries it.
///
/// Objects keep insertion order so a save reproduces Lunar's key order
/// (`value`, then `chroma`, `chromaSpeed`, `chromaType`). The serde impls are
/// hand-written because `serde`'s derive would tag the variants, and because
/// `Vec<(String, OptionValue)>` is not a map to the default serializer.
#[derive(Debug, Clone, PartialEq)]
pub enum OptionValue {
    Null,
    Bool(bool),
    Number(Number),
    Text(String),
    Array(Vec<OptionValue>),
    Object(Vec<(String, OptionValue)>),
}

impl OptionValue {
    pub fn get(&self, key: &str) -> Option<&OptionValue> {
        match self {
            OptionValue::Object(entries) => entries
                .iter()
                .find(|(entry_key, _)| entry_key == key)
                .map(|(_, value)| value),
            _ => None,
        }
    }

    pub fn as_bool(&self) -> Option<bool> {
        match self {
            OptionValue::Bool(value) => Some(*value),
            _ => None,
        }
    }

    pub fn as_number(&self) -> Option<&Number> {
        match self {
            OptionValue::Number(value) => Some(value),
            _ => None,
        }
    }

    pub fn as_text(&self) -> Option<&str> {
        match self {
            OptionValue::Text(value) => Some(value),
            _ => None,
        }
    }
}

impl Serialize for OptionValue {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        match self {
            OptionValue::Null => serializer.serialize_none(),
            OptionValue::Bool(flag) => serializer.serialize_bool(*flag),
            OptionValue::Number(number) => number.serialize(serializer),
            OptionValue::Text(text) => serializer.serialize_str(text),
            OptionValue::Array(items) => {
                let mut seq = serializer.serialize_seq(Some(items.len()))?;
                for item in items {
                    seq.serialize_element(item)?;
                }
                seq.end()
            }
            OptionValue::Object(entries) => {
                let mut map = serializer.serialize_map(Some(entries.len()))?;
                for (key, value) in entries {
                    map.serialize_entry(key, value)?;
                }
                map.end()
            }
        }
    }
}

impl<'de> Deserialize<'de> for OptionValue {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct ValueVisitor;

        impl<'de> Visitor<'de> for ValueVisitor {
            type Value = OptionValue;

            fn expecting(&self, formatter: &mut fmt::Formatter) -> fmt::Result {
                formatter.write_str("any JSON value")
            }

            fn visit_bool<E>(self, value: bool) -> Result<Self::Value, E> {
                Ok(OptionValue::Bool(value))
            }

            fn visit_i64<E>(self, value: i64) -> Result<Self::Value, E> {
                Ok(OptionValue::Number(Number::from(value)))
            }

            fn visit_u64<E>(self, value: u64) -> Result<Self::Value, E> {
                Ok(OptionValue::Number(Number::from(value)))
            }

            fn visit_f64<E: de::Error>(self, value: f64) -> Result<Self::Value, E> {
                Number::from_f64(value)
                    .map(OptionValue::Number)
                    .ok_or_else(|| E::custom("non-finite number"))
            }

            fn visit_str<E>(self, value: &str) -> Result<Self::Value, E> {
                Ok(OptionValue::Text(value.to_owned()))
            }

            fn visit_string<E>(self, value: String) -> Result<Self::Value, E> {
                Ok(OptionValue::Text(value))
            }

            fn visit_none<E>(self) -> Result<Self::Value, E> {
                Ok(OptionValue::Null)
            }

            fn visit_unit<E>(self) -> Result<Self::Value, E> {
                Ok(OptionValue::Null)
            }

            fn visit_seq<A: SeqAccess<'de>>(self, mut seq: A) -> Result<Self::Value, A::Error> {
                let mut items = Vec::new();
                while let Some(item) = seq.next_element()? {
                    items.push(item);
                }
                Ok(OptionValue::Array(items))
            }

            fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Self::Value, A::Error> {
                let mut entries = Vec::new();
                while let Some((key, value)) = map.next_entry::<String, OptionValue>()? {
                    entries.push((key, value));
                }
                Ok(OptionValue::Object(entries))
            }
        }

        deserializer.deserialize_any(ValueVisitor)
    }
}

impl From<Value> for OptionValue {
    fn from(value: Value) -> Self {
        match value {
            Value::Null => OptionValue::Null,
            Value::Bool(flag) => OptionValue::Bool(flag),
            Value::Number(number) => OptionValue::Number(number),
            Value::String(text) => OptionValue::Text(text),
            Value::Array(items) => OptionValue::Array(items.into_iter().map(OptionValue::from).collect()),
            Value::Object(entries) => {
                OptionValue::Object(entries.into_iter().map(|(key, value)| (key, OptionValue::from(value))).collect())
            }
        }
    }
}

impl From<OptionValue> for Value {
    fn from(value: OptionValue) -> Self {
        match value {
            OptionValue::Null => Value::Null,
            OptionValue::Bool(flag) => Value::Bool(flag),
            OptionValue::Number(number) => Value::Number(number),
            OptionValue::Text(text) => Value::String(text),
            OptionValue::Array(items) => Value::Array(items.into_iter().map(Value::from).collect()),
            OptionValue::Object(entries) => Value::Object(
                entries.into_iter().map(|(key, value)| (key, Value::from(value))).collect(),
            ),
        }
    }
}

/// ARGB colour plus its three chroma children.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ColorValue {
    /// `0xAARRGGBB`; alpha is forced to `0xFF` when the option lacks alpha support.
    pub argb: u32,
    pub chroma: bool,
    pub chroma_speed: u8,
    pub chroma_type: ChromaType,
}

impl Default for ColorValue {
    fn default() -> Self {
        ColorValue { argb: 0xFF00_0000, chroma: false, chroma_speed: 40, chroma_type: ChromaType::Wave }
    }
}

impl ColorValue {
    /// Reads Lunar's flat object form, or a bare ARGB number, filling any
    /// omitted child from `defaults` (omitted means "equal to default").
    pub fn from_option(value: &OptionValue, defaults: ColorValue) -> Option<Self> {
        match value {
            OptionValue::Number(number) => Some(ColorValue { argb: number.as_u64()? as u32, ..defaults }),
            OptionValue::Object(_) => {
                let argb = value
                    .get("value")
                    .and_then(OptionValue::as_number)
                    .and_then(Number::as_u64)
                    .map(|number| number as u32)
                    .unwrap_or(defaults.argb);
                let chroma = value.get("chroma").and_then(OptionValue::as_bool).unwrap_or(defaults.chroma);
                let chroma_speed = value
                    .get("chromaSpeed")
                    .and_then(OptionValue::as_number)
                    .and_then(Number::as_u64)
                    .unwrap_or(u64::from(defaults.chroma_speed)) as u8;
                let chroma_type = match value.get("chromaType").and_then(OptionValue::as_text) {
                    Some("shift") => ChromaType::Shift,
                    Some("wave") => ChromaType::Wave,
                    _ => defaults.chroma_type,
                };
                Some(ColorValue { argb, chroma, chroma_speed, chroma_type })
            }
            _ => None,
        }
    }

    /// Writes only what differs from `defaults`, matching
    /// `AbstractOption#method1`: `None` when the whole option is default,
    /// otherwise an object holding the value and any changed children.
    pub fn to_option(self, defaults: ColorValue) -> Option<OptionValue> {
        let mut entries = Vec::new();
        if self.argb != defaults.argb {
            entries.push(("value".to_owned(), OptionValue::Number(Number::from(self.argb))));
        }
        if self.chroma != defaults.chroma {
            entries.push(("chroma".to_owned(), OptionValue::Bool(self.chroma)));
        }
        if self.chroma_speed != defaults.chroma_speed {
            entries.push(("chromaSpeed".to_owned(), OptionValue::Number(Number::from(self.chroma_speed))));
        }
        if self.chroma_type != defaults.chroma_type {
            let id = match self.chroma_type { ChromaType::Wave => "wave", ChromaType::Shift => "shift" };
            entries.push(("chromaType".to_owned(), OptionValue::Text(id.to_owned())));
        }
        if entries.is_empty() { None } else { Some(OptionValue::Object(entries)) }
    }
}

/// Key plus modifiers, mirroring `KeyCombo` / `KeyBind`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct KeyCombo {
    /// `KeyCode` enum name, e.g. `KEY_NONE`, `KEY_Y`.
    pub value: String,
    #[serde(default, skip_serializing_if = "is_false")]
    pub shift: bool,
    #[serde(default, skip_serializing_if = "is_false")]
    pub control: bool,
    #[serde(default, skip_serializing_if = "is_false")]
    pub alt: bool,
}

fn is_false(flag: &bool) -> bool { !*flag }

impl KeyCombo {
    pub fn none() -> Self {
        KeyCombo { value: "KEY_NONE".to_owned(), shift: false, control: false, alt: false }
    }

    pub fn from_option(value: &OptionValue) -> Option<Self> {
        match value {
            OptionValue::Text(key) => Some(KeyCombo { value: key.clone(), ..KeyCombo::none() }),
            OptionValue::Object(_) => Some(KeyCombo {
                value: value.get("value")?.as_text()?.to_owned(),
                shift: value.get("shift").and_then(OptionValue::as_bool).unwrap_or(false),
                control: value.get("control").and_then(OptionValue::as_bool).unwrap_or(false),
                alt: value.get("alt").and_then(OptionValue::as_bool).unwrap_or(false),
            }),
            _ => None,
        }
    }

    /// `None` when the combo equals `defaults`; otherwise the object form with
    /// false modifiers omitted, as `RecordCodecBuilder.optionalFieldOf` does.
    pub fn to_option(&self, defaults: &KeyCombo) -> Option<OptionValue> {
        if self == defaults {
            return None;
        }
        let mut entries = vec![("value".to_owned(), OptionValue::Text(self.value.clone()))];
        for (key, flag) in [("shift", self.shift), ("control", self.control), ("alt", self.alt)] {
            if flag {
                entries.push((key.to_owned(), OptionValue::Bool(flag)));
            }
        }
        Some(OptionValue::Object(entries))
    }
}

/// A declared option: identity, kind and default. The registry owns these.
#[derive(Debug, Clone, PartialEq)]
pub struct OptionSpec {
    pub method: FactoryMethod,
    pub id: &'static str,
    pub ty: OptionType,
    pub default: OptionValue,
}

/// A live value read from `mods.json`; only non-default options are present.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct OptionEntry {
    pub id: String,
    pub value: OptionValue,
}
```

### 4.1 Migration note for `ModSpec.default_options`

Today `ModuleDef.default_options` is `&'static [(&'static str, &'static str)]`
(`crates/ojbs-core/src/modules.rs:50`) and the Java helper consumes
`key|type|value|default|min|max|label` rows (`OjbsHelper.sanitizeOptionSpec`). That format
cannot carry colour chroma, keybind modifiers, enum choices or collection element types.

Recommended two-layer migration:

1. **Const registry layer.** Add an `OptionSpec` slice to `ModuleDef` (or replace
   `default_options` with it). `OptionType`/`OptionValue` as written above own `Vec` and
   `serde_json::Number`, so they are not const-constructible in a `static`. Keep the
   registry const-friendly with borrowed data:

   ```rust
   /// The extended `OptionKind` from `mods_spec.rs`: existing names kept,
   /// the missing factory families added, `Unknown` still the fallback.
   pub enum OptionKind {
       Boolean, Integer, Float, String, Enum, Color, Keybind, List,
       Text, Sound, Button, Label, Dropdown, NamedDropdown, MultiSelect,
       ItemSelect, MultiNumber, Set, Map, Unit, Simple, Unknown,
   }

   pub struct ConstOptionSpec {
       pub key: &'static str,
       pub kind: OptionKind,
       pub default_json: &'static str, // JSON text, parsed once at startup
       pub min: Option<f64>,
       pub max: Option<f64>,
       pub step: Option<f64>,
       pub choices: &'static [&'static str],
       pub flags: u16, // color alpha/chroma, keybind flags, range flags
   }
   ```

   `OptionKind` in `mods_spec.rs` already exists; extend it with the missing names
   (`Keybind`, `Text`, `Sound`, `Button`, `Label`, `Dropdown`, `MultiSelect`, `ItemSelect`,
   `MultiNumber`, `Set`, `Map`, `Unit`, `Simple`) rather than adding a second kind enum.

2. **Runtime layer.** Convert `ConstOptionSpec` into the owned `OptionSpec`/`OptionType`
   (above) when the registry is loaded, and keep `OptionValue` as the config value type.
   `ModSpec` (the Apollo catalog model) can then reuse `OptionType` instead of its current
   `OptionKind + default: Option<Value> + values + min + max` tuple, or keep the tuple and
   convert at the boundary.

3. **Bridge compatibility.** Keep a `legacy_spec_rows()` adapter that renders
   `key|type|value|default|min|max|label` from the typed spec until `OjbsHelper` accepts a
   richer row. Extend `OjbsScreen`'s `TYPE_*` set from 5 (boolean/int/float/enum/color) to
   the widget kinds in §5, and fix `sanitizeOptionSpec` to pass `color` through.

4. **Value storage.** `default_options` string pairs in existing rows can be migrated
   mechanically: parse each pair as JSON where possible (`true`, `1.5`, `"text"`), else
   keep the string. `lunar-modules-options.json` supplies typed defaults for the 1,553
   installed options; `lunar-reversal-modules.json` supplies factory kinds.

---

## 5. Factory method -> Rust variant -> OjbsScreen widget -> persistence

`OjbsScreen` today has exactly five row types: `TYPE_BOOLEAN` (toggle pill),
`TYPE_INT` (slider with unit notches), `TYPE_FLOAT` (slider), `TYPE_ENUM` (cycling chip),
`TYPE_COLOR` (swatch + hex, expands the HSV picker) **[LOCAL]**
(`OjbsScreen.java:254-258`). Any spec type outside that set is parsed as `TYPE_BOOLEAN`
at `syncOptions` (~2833-2846).

| # | Rust `OptionType` variant | OjbsScreen widget | `mods.json` persistence |
|---|---|---|---|
| 1 | `Number { number: Double, .. }` | `TYPE_FLOAT` slider | number |
| 2 | `Number { number: Float, .. }` | `TYPE_FLOAT` slider | number |
| 3 | `Number { number: Long, .. }` | `TYPE_INT` slider | number |
| 4 | `Number { number: Int, .. }` | `TYPE_INT` slider | number |
| 5 | `Number { number: Short, .. }` | `TYPE_INT` slider | number |
| 6 | `Number { number: Byte, .. }` | `TYPE_INT` slider | number |
| 7 | `Toggle` | `TYPE_BOOLEAN` toggle | bool (string accepted) |
| 8 | `Color { .. }` | `TYPE_COLOR` swatch + picker (code exists; the helper drops `color` today) | int, or `{value, chroma?, chromaSpeed?, chromaType?}` |
| 9 | `Enum { choices }` | `TYPE_ENUM` chip | string `id()` |
| 10 | `Enum { choices }` | `TYPE_ENUM` chip | string `id()` |
| 11 | `TriState` | `TYPE_ENUM` chip (3 values, if emitted as `enum`) | `"false"`, `"default"`, `"true"` |
| 12 | `Text { max_len }` | `TYPE_BOOLEAN` today; needs a text field | string |
| 13 | `Sound` | `TYPE_BOOLEAN` today; needs a dropdown | string, `{value, volume}` with child |
| 14 | `Button` | `TYPE_BOOLEAN` today; needs a button row | never written |
| 15 | `Label` | `TYPE_BOOLEAN` today; needs a label row | never written |
| 16 | `AutoTextHotkey { .. }` | `TYPE_BOOLEAN` today; needs keybind capture | string + keybind child |
| 17 | `Keybind { .. }` | `TYPE_BOOLEAN` today; needs keybind capture | `"KEY_..."` |
| 18 | `ModifierKeybind { .. }` | `TYPE_BOOLEAN` today; needs keybind capture | `{value, shift?, control?, alt?}` |
| 19 | `DynamicDropdown` | `TYPE_BOOLEAN` today (no dropdown token); real Lunar widget is a slider | string |
| 20 | `MultiNumber { .. }` | `TYPE_BOOLEAN` today; needs multi-slider | array, codec-dependent |
| 21 | `MultiNumber { .. }` | same | array |
| 22 | `MultiNumber { .. }` | same | array |
| 23 | `Dropdown { element }` | `TYPE_BOOLEAN` today (no dropdown token); needs a dropdown | codec-dependent |
| 24 | `Dropdown { element }` | same | codec-dependent |
| 25 | `NamedDropdown { element }` | same | codec-dependent |
| 26 | `NamedDropdown { element }` | same | codec-dependent |
| 27 | `MultiSelect { choices }` | `TYPE_BOOLEAN` today; needs multi-select | array of strings |
| 28 | `ItemSelect` | `TYPE_BOOLEAN` today; needs item multi-select | array of strings |
| 29 | `List { .. }` | `TYPE_BOOLEAN` today; needs list editor | array, codec-dependent |
| 30 | `List { .. }` | same | array |
| 31 | `List { .. }` | same | array |
| 32 | `List { scroll: true, .. }` | same | array |
| 33 | `Set { element }` | `TYPE_BOOLEAN` today; no Lunar widget either | codec-dependent |
| 34 | `Set { element }` | same | codec-dependent |
| 35 | `Set { element }` | same | codec-dependent |
| 36 | `Map { .. }` | `TYPE_BOOLEAN` today; no Lunar widget either | codec-dependent |
| 37 | `Map { .. }` | same | codec-dependent |
| 38 | `Map { .. }` | same | codec-dependent |
| 39 | `Unit` | `TYPE_BOOLEAN` today; should render nothing | never written |
| 40 | `Simple { value }` | `TYPE_BOOLEAN` today | codec-dependent |
| 41 | `Simple { value }` | same | codec-dependent |
| 42 | `Simple { value }` | same | codec-dependent |

The widget column is the target mapping. Until `sanitizeOptionSpec` accepts more
tokens, any row whose type is not `boolean`, `int`, `float` or `enum` (and `color` once
fixed) arrives as `TYPE_BOOLEAN`.

---

## 6. What cannot be represented without more information

| Factory / type | Missing information | Where it comes from |
|---|---|---|
| 1-6 numeric | min/max (and Float/Double step) are not on the factory | call-site `.method7`/`.method8`/`.method6`; `lunar-modules-options.json` has min/max for all 266 installed numerics |
| 20-22 `multiNumber` | element codec, min/max/step per element, names | call-site `.method20(codec)` and default list; `lunar-reversal-modules.json` only records the factory number |
| 23-26 `dropdown` / `namedDropdown` | choice list, element codec, display function | call-site `.method4(...)`/`.method5(...)`/`.method20(codec)`; `NamedDropdownOption` needs `Function<T,String>` |
| 27 `multiSelect` | selectable choices, display function, default set | call-site `.method3(Collection)` / `.method6(Function)`; catalog records none |
| 28 `itemSelect` | item registry contents | runtime `Bridge.method28().method99()` item list |
| 29-32 `list` | element codec, display function, reverse flag, scroll factory | call-site `.method20(codec)`, `.method5`, `.method6`, `.method7`; only `method32` forces `ScrollListWidget` |
| 33-35 `set` | element codec, element type | call-site `.method20(codec)`; factory has no codec |
| 36-38 `map` | key/value codecs | call-site `.method20(codec)` |
| 40-42 `simple` | arbitrary `T` and its codec | call-site `.method20(codec)`; erased at the factory |
| 8 `color` | `supports_alpha`, chroma capability, default chroma/speed/type, int range | call-site `.method15/16/17/18`, `.method4/5/6`; catalog default ARGB is in `lunar-modules-options.json`, chroma defaults are not recorded |
| 9/10 `enum` | full constant list and each constant's `id()` | the enum class named by `enumClass` in the catalog (sometimes truncated to `com` in `lunar-reversal-modules.json`) |
| 11 `triState` | render flag and optional lang key | call-site `.method11()` / `.method5(String)` |
| 12 `text` | max length, commit/cancel consumers, sanitiser, char filter | call-site `.method3(int)` and friends |
| 13 `sound` | available sound ids, volume default | runtime `Coordinates.method11()` sound list; volume child is fixed 25/0-100 |
| 14 `button` | click action (`Runnable`), width, disabled flag | call-site `.method4(Runnable)`, `.method5(float)`, `.method10()` |
| 15 `label` | child options, dynamic text supplier | call-site `.method8(Supplier)` and `.method3(...)` |
| 16 `autoTextHotkey` | hotkey index, initial key, nested child id | call-site `.method3(int)` / `.method4(KeyCode)`; the child keybind reuses the parent id |
| 17/18 `keybind` | disabled-in-GUI, ignore-recent-press, show-in-controls, ignore-clashing, singleplayer flag; `KeyCode` enum names | call-site builder methods; `KeyCode` lives in the game bridge |
| 19 `dynamicDropdown` | option provider and display function | call-site `.method4(Callable)` / `.method5(Function)` |
| 39 `unit` | nothing - it is deliberately value-less | n/a |

Also missing from the current harvests: min/max/step for most numeric options are only in `lunar-modules-options.json` (266 numbers, all with min/max), but its values can be strings with locale decimal commas (`"1,001"`, `"1,4"`) and need normalisation before use.

---

## 7. Evidence map

| Claim | File |
|---|---|
| 42 factory methods and exact return types | `src/reference/java/.../config/option/OptionFactory.java` |
| persistence rules, key = option id, default omission, children wrapper | `.../config/option/AbstractOption.java` |
| option contract, traits, `method24` coercion | `.../config/option/ClientOption.java` |
| builder pipeline, driver type, traits | `.../config/option/OptionBuilderBase.java`, `AbstractOptionBuilder.java` |
| colour value, chroma children, codec, hex parsing | `.../config/option/ColorOption.java` |
| menu JSON model (not persistence) | `.../config/option/OptionJsonProvider.java` |
| number rules and JSON metadata | `main/java/.../config/option/NumberRule.java`, `AbstractNumberRule.java`, `.../IntegerNumberRange.java`, `.../FloatNumberRange.java` |
| codecs and JSON ops | `%TEMP%\swarm\options\vf-dfu\Codec.java`, `JsonOps.java` (Vineflower of `com/lunarclient/dfu/serialization`) |
| codec helpers (`field22`, `field35`, `method23`, `method25`) | `.../client/util/nameplate/Nameplate.java` |
| ARGB/HSB math | `.../client/util/ThreadModuleDump23.java` |
| chroma animation enum | `.../client/util/rewindhandlers/Gui2Extension.java` |
| driver field types | `.../driver/core/DriverFieldTypeLegacy.java`, `.../driver/DriverFieldType.java` |
| picker geometry | `research/52-lunar-menu-ui-loader-re.md` §3.8 |
| installed type counts, colour count, numeric ranges | `research/57-lunar-module-catalog-diff.md`, `research/data/lunar-modules-options.json` |
| factory-kind counts (2.22.35 catalog) | `research/data/lunar-reversal-modules.json`: toggle 766, color 250, float 138, int 66, enum 92, modifierKeybind 55, button 46, text 29, keybind 16, multiSelect 8, double 7, itemSelect 4, dynamicDropdown 2, dropdown 1, label 1, list 1, long 1, triState 1 |
| stock `mods.json` value shapes | `src/main/resources/assets/profiles/{Arena PvP,Hypixel Skyblock,UHC}/mods.json` |
| our current option bridge | `java/ojbs-helper/src/OjbsHelper.java` (`sanitizeOptionSpec`, `getOptionSpec`), `java/ojbs-helper/src/OjbsScreen.java` (`TYPE_*`, `syncOptions`, picker) |
| our registry model | `crates/ojbs-core/src/modules.rs` (`ModuleDef.default_options`), `crates/ojbs-core/src/mods_spec.rs` (`OptionKind`, `ModOptionSpec`) |
