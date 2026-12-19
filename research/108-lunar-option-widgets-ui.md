# 108 - Lunar option widgets and UI

Widget-level specification for all 42 `OptionFactory` entry points, grouped by the
runtime widget each option actually builds. This note is about the **Java mod-menu
widgets**, not the driver metadata that happens to share the same names.

## 0. Conventions and evidence

| Tag | Meaning |
|---|---|
| `[LOCAL]` | Read from the Reversal reference tree in this environment (`%TEMP%\swarm\web\Lunar-Client-Reversal\src\reference\java`). |
| `[INFERRED]` | Derived from draw order, widget bounds or the base hit test; no live menu session was run. |
| `[PRIOR]` | Already measured in research 52, 69, 87, 90, 95 or 97; cited, not re-derived. |

Source tree: `Lunar-Client-Reversal` at `06ad89a568f162d1436981f002291d086fc001a8`
(2026-09-16 snapshot, initial commit). The installed tree `%TEMP%\lunar-re` and the
Vineflower jar `%TEMP%\lunar-tools\vineflower.jar` were available; every class named below
was readable by its real name in the reference tree, so the obfuscated tree was not needed
for these reads.

One correction up front: **most of the 42 factory methods are not 42 different widgets.**
They collapse into 21 wired widget classes plus four no-widget families (#33-42). Five
"dropdown" factory methods are arrow cyclers, and `multiNumber` is a row of text fields,
not a multi-slider.

### 0.1 Corrections carried into this note

| Prior note | Prior statement | Source now |
|---|---|---|
| 52 §3.8 | favourite 6x6 is the conditional icon | favourite is always drawn; the `x+w-8` reset is the non-default-only icon (`ColorPickerOptionWidget.java:387-393`) `[LOCAL]` |
| 52 §3.9 | slider track `0xFF1A2323` | `-15066341` = `0xFF1A1B1B` (`NumberSliderWidget.java:131`) `[LOCAL]` |
| 52 §3.7 | min/max slider labels are drawn with `ROBOTO_10_BOLD` | `NumberOptionWidget.method6()` only reserves their width; no min/max text draw exists in this tree's source `[LOCAL]` |
| 69 §1.2 | `multiNumber` is a multi-slider | it is N `CommandFieldWidget` text fields, 16x12 `[LOCAL]` |
| 69 §1.2 | `dynamicDropdown` builds a slider | it builds `SliderOptionWidget`, an arrow cycler `[LOCAL]` |
| 97 §5.2 | toggle fade is 125 ms | `ToggleButtonWidget` (reset icon) is 125 ms; the main `HoverInfoOptionWidget` toggle is 100 ms `[LOCAL]` |

---

## 1. All 42 factory methods -> runtime option class -> widget

`OptionFactory` has 42 static methods (`OptionFactory.java:14-244`) `[LOCAL]`. The widget
comes from each option's `method25(GuiWidget)` override, except where a custom component
trait replaces it (`AbstractOption.method18`, `AbstractOption.java:452-459`) `[LOCAL]`.

| # | Factory return (abridged) | Runtime option class | Widget built by `method25` | Notes |
|---:|---|---|---|---|
| 1 | `DoubleOption.Data` | `DoubleOption` | `NumberOptionWidget` | Double rule |
| 2 | `FloatOption.Data` | `FloatOption` | `NumberOptionWidget` | Float rule |
| 3 | `LongOption.Data` | `LongOption` | `NumberOptionWidget` | Long rule |
| 4 | `IntegerOption.Data` | `IntegerOption` | `NumberOptionWidget` | Integer rule |
| 5 | `ShortOption.Data` | `ShortOption` | `NumberOptionWidget` | Short rule |
| 6 | `ByteOption.Data` | `ByteOption` | `NumberOptionWidget` | Byte rule |
| 7 | `ToggleOption.ToggleOptionBuilder` | `ToggleOption` | `HoverInfoOptionWidget`, or `ExpandableListOptionWidget` with children | Boolean |
| 8 | `ColorOption.Data` | `ColorOption` | `ColorPickerOptionWidget` | ARGB + chroma children |
| 9 | `EnumOption.Data<T>` | `EnumOption<T>` | `CyclingEnumOptionWidget` | Arrows, not a popup |
| 10 | `EnumOption.Data<T>` (default) | `EnumOption<T>` | `CyclingEnumOptionWidget` | Same |
| 11 | `TriStateOption.Data` | `TriStateOption` | `ToggleGroupWidget` | Three-segment control |
| 12 | `TextOption.Data` | `TextOption` | `CommandOptionWidget` | Editable text |
| 13 | `SoundOption.Data` | `SoundOption` | `SoundListOptionWidget` | Expandable picker + volume |
| 14 | `ButtonOption.Data` | `ButtonOption` | `TextOptionWidget` | Display-only chip |
| 15 | `LabelOption.Data` | `LabelOption` | `SpacerWidget`, or `ListOptionRowWidget` with children | Heading |
| 16 | `AutoTextHotkeyOption.Data` | `AutoTextHotkeyOption` | `KeybindCaptureWidget` | Hotkey + command |
| 17 | `SimpleKeybindOption.Data` | `SimpleKeybindOption` | `KeybindResetWidget` | One key |
| 18 | `ModifierKeybindOption.Data` | `ModifierKeybindOption` | `KeybindToggleWidget` | Key combo |
| 19 | `DynamicDropdownOption.Data` | `DynamicDropdownOption` | `SliderOptionWidget` | Arrow cycler despite the name |
| 20 | `MultiNumberOption.Data<T>` | `MultiNumberOption<T>` | `MultiNumberOptionWidget` | One text field per value |
| 21 | same, list default | same | same | |
| 22 | same, varargs default | same | same | |
| 23 | `DropdownOption.Data<T>` | `DropdownOption<T>` | `DeviceSelectOptionWidget` | Arrow cycler |
| 24 | same, default | same | same | |
| 25 | `NamedDropdownOption.Data<T>` | `NamedDropdownOption<T>` | `NavigationButtonWidget` | Arrow cycler + reset |
| 26 | same, default | same | same | |
| 27 | `MultiSelectOption.Data` | `MultiSelectOption` | `CrosshairEditorWidget` | Searchable multi-select |
| 28 | `ItemSelectOption.Data` | `ItemSelectOption` | `CrosshairEditorWidget` | Same widget; item registry choices |
| 29 | `ListOption.Data<?,T>` | `ListOption<T>` | `MultiSelectWidget` | Search + removable rows |
| 30 | same, list default | same | same | |
| 31 | same, codec | same | same | |
| 32 | same, codec + `ScrollListWidget::new` | same | `ScrollListWidget` | Reorderable rows |
| 33 | `SetOption.Data<V,S>` | `SetOption<V,S>` | **none** | `AbstractOption.method25` returns null |
| 34 | same, default | same | **none** | |
| 35 | same, codec | same | **none** | |
| 36 | `MapOption.Data<K,V,M>` | `MapOption<K,V,M>` | **none** | |
| 37 | same, default | same | **none** | |
| 38 | same, codec | same | **none** | |
| 39 | `OptionFactory.Data` | anonymous `AbstractOption<Void>` | **none** | Spacer/holder with no value |
| 40 | `OptionFactory.SimpleOptionBuilder<T>` | anonymous `AbstractValueOption<T>` | **none** | Custom component only |
| 41 | same, default | same | **none** | |
| 42 | same, codec | same | **none** | |

Counts: 6 number, 1 toggle, 1 colour, 2 enum, 1 tri-state, 1 text, 1 sound, 1 button,
1 label, 1 auto-text hotkey, 1 simple keybind, 1 modifier keybind, 1 dynamic "dropdown",
3 multi-number, 2 dropdown, 2 named dropdown, 2 multi-select/item-select, 3 list,
1 scroll list, 3 set, 3 map, 1 unit, 3 simple = **42** `[LOCAL]`.

### 1.1 Widget groups in one line each

- **Toggle family:** `HoverInfoOptionWidget`, `ExpandableListOptionWidget`, `ToggleGroupWidget` (#7, #11).
- **Number family:** `NumberOptionWidget` + `NumberSliderWidget` (#1-6); `SliderOptionWidget` (#19); `MultiNumberOptionWidget` (#20-22).
- **Colour:** `ColorPickerOptionWidget` (#8).
- **Enum/cycler family:** `CyclingEnumOptionWidget` (#9-10), `DeviceSelectOptionWidget` (#23-24), `NavigationButtonWidget` (#25-26).
- **Keybind family:** `KeybindResetWidget` (#17), `KeybindToggleWidget` (#18), `KeybindCaptureWidget` (#16).
- **Text/button/label:** `CommandOptionWidget` (#12), `TextOptionWidget` (#14), `SpacerWidget` / `ListOptionRowWidget` (#15).
- **Collection family:** `CrosshairEditorWidget` (#27-28), `MultiSelectWidget` (#29-31), `ScrollListWidget` (#32).
- **Sound:** `SoundListOptionWidget` (#13).
- **No widget:** `SetOption` (#33-35), `MapOption` (#36-38), unit (#39), simple (#40-42).

---

## 2. Shared widget contract

`OptionWidget<T extends ClientOption<?>> extends GuiWidget` (`OptionWidget.java:17-97`)
`[LOCAL]`:

- The **collapsed leaf row is 14 high** (`getHeight()` returns 0 when `option.isHidden()`,
  else 14 in `CheckboxToggleWidget:28`, `CheckboxWidget:35`, `NumberOptionWidget:170`,
  `HoverInfoOptionWidget:46`, `CyclingEnumOptionWidget:66`, `ToggleGroupWidget:54`,
  `CommandOptionWidget:73`, `TextOptionWidget:31`, `KeybindResetWidget:63`, etc.).
  Expandable widgets own taller heights: colour 80, sound 105, multi-select/list up to 140.
- `OptionWidget.method1(x,y,w)` calls `method2(x,y,w,getHeight())`; the row owns the full
  cell width, the label sits at `x`, and each widget places its controls inside that width.
- `OptionWidget.method3()` returns `option.method3(OptionTraits.field2).map(OptionDisplay::method5).orElse(false)`
  (`OptionWidget.java:34-36`). This is the builder's `method8()` flag, used by the parent
  `ListOptionWidget` to decide whether a row is **half width** and pairs into two columns.
  `ToggleOption.ToggleOptionBuilder.method8()` returns true (`ToggleOption.java:48-51`);
  `ToggleGroupWidget.method3()` overrides it to its tri-state render flag
  (`ToggleGroupWidget.java:57-60`). Number, enum, colour, text, keybind, sound, button and
  label builders do **not** override it, so they are full width `[LOCAL]`.
- `ListOptionWidget` lays out children at `x + column*(w/2) + method8()`, `y + method9()`,
  width `w/2 + method10()` for half rows, full width otherwise
  (`ListOptionWidget.java:160-200`). Base row pitch is the child's own 14, not a fixed 20.
- `GuiWidget.method1(pos)` is the base hit test: strict `>`/`<` against
  `x + field1`, `y + field2`, `width`, `height` (`GuiWidget.java:44-52`) `[LOCAL]`.
- `OptionWidget.method3(ctx,pos)` shows the option description tooltip when the translation
  `name + "Description"` exists (`OptionWidget.java:38-45`) `[LOCAL]`.
- `OptionWidget.method7()` resets the option when it is not default and re-inits the screen
  (`OptionWidget.java:84-91`).

### 2.1 Palette actually used by option widgets

Signed Java ARGB, from the decompiled constants `[LOCAL]`:

| Role | Int | ARGB |
|---|---:|---|
| Option label | -4079426 | `0xFFC1C0BE` |
| Secondary value / enum text | -1346256706 | `0xAFC1C0BE` |
| Toggle on | -1356212614 | `0xAF29D67A` |
| Toggle off | -1344396974 | `0xAFDE2152` |
| Toggle inner | 905969663 | `0x35FFFFFF` |
| Tri-state middle | -1349611890 | `0xAF8E8E8E` |
| Slider track | -15066341 | `0xFF1A1B1B` |
| Slider handle | -11561732 | `0xFF4F94FC` |
| Slider notch RGB | 3684416 | `0x00383840` (alpha supplied by the fade) |
| Colour hex text | -2134785858 | `0x80C1C0BE` |
| Keybind chip fill | 1076176165 | `0x40252525` |
| Keybind chip active border | 1174405119 | `0x45FFFFFF` |
| Keybind chip idle border | 553648127 | `0x20FFFFFF` |
| Keybind normal text | -4275267 | `0xFFBEC3BD` |
| Keybind clash text | -2538942 | `0xFFD94242` |
| Tooltip fill | -1275068416 | `0xB4000000` |
| Text field text | -1862270977 | `0x90FFFFFF` |
| Text field placeholder | 822083583 | `0x30FFFFFF` |
| Text selection | -16776961 | `0xFF0000FF` |
| Scrollbar track | 540884285 | `0x203D3D3D` |
| Scrollbar thumb | 551740130 | `0x20E2E2E2` |
| Scrollbar thumb hover | 1625481954 | `0x60E2E2E2` |

Research 52 §3.7 lists these too `[PRIOR 52]`; this table is the source-read set, and it
corrects two values: slider track is `0xFF1A1B1B`, not `0xFF1A2323`, and the keybind chip idle
fill is `0x40252525`, not a solid dark field.

---

## 3. Toggle (boolean) - #7

### 3.1 Class and widget choice

`ToggleOption.method25` (`ToggleOption.java:25-28`):

```text
return !this.getChildren().isEmpty()
    ? new ExpandableListOptionWidget(this, var1)
    : new HoverInfoOptionWidget(this, var1);
```

So a plain boolean is `HoverInfoOptionWidget`; a boolean with child options is
`ExpandableListOptionWidget` (the header row expands its children). `ToggleButtonWidget`
is **not** the main toggle - it is the small reset/icon button used by number, colour, enum
and keybind rows.

### 3.2 Plain toggle - `HoverInfoOptionWidget`

Constants and draw (`HoverInfoOptionWidget.java:13-75`) `[LOCAL]`:

- Row height **14**; label at `(x+36, y+1.5)`, `0xFFC1C0BE`.
- Track **30x10** at `(x, y+2)`, radius 5.
- Track fill: hovered/down `0x40E2E2E2` (1088611042), otherwise `0x20E2E2E2` (551740130).
- Inner track **28x8** at `(x+1, y+3)`, radius 2.5, fill `0x35FFFFFF`.
- Knob **20x10** at `(x + 10*t, y+2)`, radius 5; `t` animates 0..1 over **100 ms**
  (`HoverAnimation(100L)`).
- Knob on fill `0xAF29D67A`; off `0xAFDE2152`. Inner knob `18x8` at `+1,+3`, radius 2.5,
  `0x35FFFFFF`.
- The "on"/"off" caption is drawn inside the knob at `x + 10*t + 10`, `y+3`, white.
- Click: `HoverInfoOptionWidget.method1` flips `option.method10(!option.get())` and returns
  true with no local hit test (`HoverInfoOptionWidget.java:29-37`). The parent row's hit test
  supplies the bounds, so **the whole 14-high row is the hit box**, not just the 30x10 track
  `[INFERRED]` from `GuiWidget.method1` + the unconditional click handler.

### 3.3 Expandable toggle - `ExpandableListOptionWidget`

`ExpandableListOptionWidget.java:14-140` `[LOCAL]`:

- Header height **14**; expanded height = child list height + **7**.
- Toggle track is the same 30x10 at `(x, y+2)`, knob 20x10, label at `x+36`.
- Expand chevron is `arrow-right-18x18.png`, drawn **8x8** with its pivot at
  `(x + (expanded ? width/2 : width) - 11, y+7)` and its top-left at `pivot-4`, rotated 0..90
  degrees over **200 ms**.
- Hit split: if `mouseX < x + 32`, flip the boolean; otherwise toggle the expanded state
  (`method7`, lines 27-40).
- Expanded children are drawn in a `0x20B0B0B0` rounded panel at `(x, y+15, width-2,
  height+6-14)`, radius 6 (`lines 133-136`).
- Collapsed it is half width (`method3()` returns `!option.method9()`), expanded it is full
  width; the parent re-lays out on expand.

### 3.4 Our widget

`OjbsScreen.java:168-170` (12x6 track, 4 px knob), `8398-8402` (`drawToggle`), and
`13462-13465` (row-wide click for booleans).

What to fix:

1. Track **30x10**, radius 5; knob **20x10**, radius 5; inner **28x8 / 18x8** at
   `0x35FFFFFF`.
2. Colours `0xAF29D67A` / `0xAFDE2152`, not `0xFF5788D2` / `0xFF3A3F4A`.
3. Animate knob position over **100 ms** with an ease-out; the current draw is a binary
   position with no animation.
4. Keep the row-wide hit box for `HoverInfo`; add the `x+32` split for expandable toggles.
5. Label at `x+36`, not the current row-relative right alignment.

---

## 4. Number / slider - #1-6, #19, #20-22

### 4.1 Six numeric widths are one widget

`DoubleOption`, `FloatOption`, `LongOption`, `IntegerOption`, `ShortOption`, `ByteOption`
all return `new NumberOptionWidget<>(this, var1)` (`method25` in each class, e.g.
`IntegerOption.java:48-50`) `[LOCAL]`. There are **not six widget geometries**. The only
difference is the `NumberRule` type and the longest min/max string reserved by
`NumberOptionWidget.method6()`:

```text
NumberRule var1 = option.RHRHIOOCICIORIOCIHHCIIRCRHHOII(OptionTraits.field7);
return Math.max(font.method4(var1.method7(var1.getMin())),
                font.method4(var1.method7(var1.getMax())));
```

Ranges installed by the builders: Double `-Double.MAX..Double.MAX`, Float
`-Float.MAX..Float.MAX`, Long `Long.MIN..Long.MAX`, Integer `Integer.MIN..Integer.MAX`,
Short `-32768..32767`, Byte `-128..127` (`research/69` §1.2) `[PRIOR 69]`.

### 4.2 `NumberOptionWidget` row geometry

`NumberOptionWidget.java:24-232` `[LOCAL]`:

- Row height **14**. Label at `(x, y+1.5)`, `0xFFC1C0BE`.
- `sliderX = x + w/3`; `sliderW = w - w/3` initially. If that leaves too little room:
  `sliderW = w - (labelWidth + maxBoundWidth + 15)` and `sliderX = x + labelWidth + 5`.
- Slider gets `(sliderX, y, sliderW - (reset ? 10 : 0), 14)`.
- Reset `ToggleButtonWidget` **8x8** at `(x+w-9, y+3)` when enabled.
- Text-edit field **16x12** at `(sliderX-20, y+(14-12)/2)`, width animated 16..60.
- Value label is drawn at `sliderX - 8 - fontWidth(value)`, vertically centred,
  colour `0x8FFFFFFF`. It is **left of the slider**, not right.
- The value string is exactly `option.getValueAsString()`: Java `toString()` for the boxed
  number, not a fixed decimal format.

### 4.3 `NumberSliderWidget` track, handle, notches, drag

`NumberSliderWidget.java:14-209` `[LOCAL]`:

- Widget bounds are inset: `method2(x,y,w,h)` -> `(x+4, y, w-8, h)`.
- `trackW = width - height/3*2`; at height 14, `trackW = width - 9.3333`.
- `pad = (width - trackW)/2 = height/3` (4.6667 at 14).
- Track: `height/4` tall (3.5), vertically centred, fill `0xFF1A1B1B`. **There is no fill
  behind the handle**; only the track, notches and handle are drawn.
- Handle: **filled circle** radius `height/6` (2.3333, diameter 4.6667) at
  `x + pad + t*trackW`, centre y, fill `0xFF4F94FC`, plus a lighter inner pass.
- Notch count:
  - `major = 1`, `minor = 0`.
  - If the range is a whole number of hundredths:
    - if `NumberRule.method3() >= 2` (declared precision), `major = round(max-min)`,
      `minor = method3()`;
    - else if `NumberRule.method6()` (display as integer), `major = round(max-min)`.
  - If `major > 20`, `major = 1`.
  - Loop `0..major` inclusive: a major tick at `trackW*i/major`; then `minor-1` sub-ticks
    between majors.
  - Therefore a fractional range with no precision draws **two endpoint ticks**, not four.
- Notch ink: 1 px wide; major height `h/4+2` (5.5), minor `h/4` (3.5);
  colour `alpha<<24 | 0x00383840`.
- Notch alpha fades **40 per tick** toward 255 while dragging, and back to 0 when not;
  notches are skipped until alpha > 50 (`method4`, `update`).
- Drag math (`method3`, lines 86-108):
  - only while left mouse is down and the press began on this slider (`field21`);
  - `u = (mouseX - x - pad) / trackW`;
  - `u <= 0.01` -> min; `u >= 0.99` -> max; else `value = min + u*(max-min)`;
  - rounding step `0.01` by default;
  - with Shift: `step = 10^floor(log10(max-min) + 0.001)/10`, floored at 0.
  - setter `NumberRule.method5(round(value/step)*step)` clamps to range.
- Click-to-set: the press handler sets `field21 = true`; the next render computes from the
  mouse position, so a click anywhere on the track jumps to that value and starts a drag.
- Scroll: **none**. `NumberSliderWidget` does not override `method5(int)`.
- Keyboard: **none**. `method4(char,KeyCode)` is empty. Exact values are typed in the
  16x12 text field instead.
- Value display interpolates from the previous value over **500 ms**, then **250 ms**
  (`ColorAnimation(500L)`; lines 60-77).

### 4.4 `SliderOptionWidget` - #19 `dynamicDropdown`

`DynamicDropdownOption.method25` returns `new SliderOptionWidget(this, null)`
(`DynamicDropdownOption.java:38-40`) `[LOCAL]`. Despite the name it is an arrow cycler:

- Row height 14; label at x.
- Left arrow icon at `x+w-155`, right at `x+w-30`; hit boxes 13x13.
- Value at `x+w-84`, max **110 px**, ellipsized with `...`; colour `0xAFC1C0BE`.
- Left/right wrap around the provider list; empty list is a no-op.
- No track, no drag, no popup, no scroll.

### 4.5 `MultiNumberOptionWidget` - #20-22

`MultiNumberOptionWidget.java:15-187` `[LOCAL]`:

- Row height 14.
- One `CommandFieldWidget` per value, **16x12**, first at `x + w/3`, pitch = field width +
  4 (starting 20 px apart).
- Inactive values are plain text at the same x positions, colour `0x8FFFFFFF`.
- Each field accepts digits, one dot, optional leading minus, max 50 px of text; Enter or
  focus loss parses all fields as doubles and calls `MultiNumberOption.method1(List<Double>)`,
  converting back to the element type of the first value.
- There is no slider and no "apply to all" row in this class.

### 4.6 Our widget

`OjbsScreen.java:164` (`OPTION_ROW_H=20`), `9245-9293` (`layoutOptionWidget` slider arm),
`10029-10096` (`updateSlider`, `sliderStep`, `precisionStep`), `13732-13769`
(`valueToTrack`, `formatOptionValue`, `formatFloat`).

What to fix:

1. Handle is a 4x8 rounded rect (`2891`); Lunar is a **circle of diameter h/3**.
2. Ours draws an accent fill to the handle (`2888-2890`); Lunar has **no fill**.
3. Ours uses `range/100` for the normal step (`10086-10087`); Lunar uses **0.01** and lets
   the option's own `NumberRule` round. Shift formula is already correct.
4. Ours draws 4 reference notches for fractional ranges (`2982-2985`); Lunar draws
   **endpoint ticks only** unless the range is integral with a declared precision.
5. Ours uses static white notch alpha; Lunar fades `0x383840` notches at 40/tick while
   dragging.
6. Ours puts the value right of the track (`2892`); Lunar puts it left of the track
   (`NumberOptionWidget.java:193-201`).
7. Ours formats floats to 2 decimals (`13758-13770`); use the option's own
   `getValueAsString()`.
8. Track colour `0xFF1A1B1B`, not `0xFF1A2323` (`141`).
9. `MultiNumberOption` has no widget at all in ours; add the N-field row.

---

## 5. Colour - #8

### 5.1 Class and children

`ColorOption.method25` returns `new ColorPickerOptionWidget(this, var1)`
(`ColorOption.java:273-275`) `[LOCAL]`. A colour owns three child options:

- `field9` toggle `chroma` (`ToggleOption`),
- `field10` integer `chromaSpeed` (range 1..100, step 1, default 40),
- `field11` enum `chromaType` (`Gui2Extension.WAVE` / `SHIFT`).

`field12` is the flag that gates the chroma controls (`method9()`), read here as chroma
capability `[INFERRED]`; `field13` is alpha support (`method10()`) `[LOCAL]`. When alpha is
unsupported every setter forces `0xFF000000` (`ColorOption.java:111-118`, `235-241`)
`[LOCAL]`; `research/69` §3 agrees `[PRIOR 69]`.

### 5.2 Collapsed row and header

`ColorPickerOptionWidget.java:222-327`, `335-413` `[LOCAL]` (`research/52` §3.8
`[PRIOR 52]`):

- Collapsed height **14**; expanded **80**; hidden -> 0.
- Name at `(x, y+1.5)`, font 16 Light, `0xFFC1C0BE`.
- Hex `#AARRGGBB` right-aligned at `x+w-68`, `y+2.5`, `0x80C1C0BE`.
- Swatch **10x10** at `(x+w-84, y+2)`, radius 8 outer; inner 8x8 radius 3 `0xAFFFFFFF`.
- Favourite **6x6** at `(x+w-18, y+4)` always (yellow, alpha 0.5 idle / 0.8 hover).
- Reset **6x6** at `(x+w-8, y+4)` only when non-default.
- Header click zones: reset `x+w-10..`, favourite `x+w-20..`, hex `x+w-68..`; clicking
  anywhere else in the header toggles expanded.

### 5.3 Expanded picker - exact layout at 80 high

- Left panel: `(x, y+14, 112, 60)`, radius 4, fill `0x20000000`.
- If chroma-capable:
  - `chroma` checkbox **110x12** at `(x+7, y+17)`;
  - `chromaType` cycler at `(x+7, y+43)`, width 110;
  - `chromaSpeed` slider **43x12** at `(x+61, y+30)`;
  - speed label at `(x+7, y+31)`; value right-aligned at `x+59 - width`, `y+31`.
- SV square: `(x+118, y+14, 114, 60)`. The 114x60 image is generated per hue:
  `Color.HSBtoRGB(hue, u, 1-v)` per pixel, cached per hue, uploaded as
  `dynamic_hue_image_<optionId>`, deleted on close. No texture is uploaded unless the hue
  changed (`field28/field29`).
- Hue column `(x+238, y+14, 9, 60)`; alpha column `(x+252, y+14, 9, 60)` only when alpha is
  supported. Separators 0.5 px at `x+266`, `x+295`, `x+314`, `0x20A2A2A2`.
- SV drag: `u=(mouseX-svX)/(114-2)`, `v=1-(mouseY-svY)/(60-2)`, clamp 0..1; sets
  saturation and brightness.
- Hue drag: `v=(mouseY-(y+15))/(60-2)`, clamp; sets hue.
- Alpha drag: `a=1-(mouseY-(y+15))/(60-2)`, clamp; sets alpha.
- Swatches, all 8x8 with an 8x8 radius-4 backing `0x35000000`:
  - 12 defaults, 6 rows x 2 columns, at `(x+271.5+10*col, y+15+10*row)`;
  - up to 6 recent at `x+301`, same rows;
  - up to 12 saved/favourite at `x+318.5`, same rows.
  Research 52 §3.8 swaps which of the two 6x6 header icons is conditional; the decompiled
  draw order above is authoritative `[LOCAL]`.
- Hex field **45x10** at `(x+w-68, y+2.5)`, max 8 value chars, uppercase, strips
  `[^0-9A-F]`, pads to 8, forces `FF` alpha when unsupported.
- Recent deque cap **6**; saved colours cap **12**. A recent is pushed on release after a
  drag and when a swatch is chosen.
- Default swatch ints: `-5636096, -43691, -22016, -171, -16733696, -11141291, -11141121,
  -16733526, -16777046, -11184641, -43521, -5635926, -1, -5592406` (14 declared, the grid
  loop shows 12).

### 5.4 Chroma preview animation

`ColorOption.method14(float position)` (`ColorOption.java:244-251`) `[LOCAL]` delegates to
`Gui2Extension.color().apply(scaledWidth + scaledHeight - position, option)`. Exact
`Gui2Extension` math (`util/rewindhandlers/Gui2Extension.java:9-22`) `[LOCAL]`:

```text
float f = (100.1F - option.method11()) / 100.0F; // speed factor, speed 1..100
// WAVE
float hue = (float)((now + position * 2.0E7 * f) / (1.0E10 * f) % 1.0);
// SHIFT
float hue = (float)(now / (1.0E10 * f) % 1.0);
return alpha << 24 | Color.HSBtoRGB(hue, saturation, brightness) & 0xFFFFFF;
```

The swatch and the SV preview both call this through `option.method14(...)`; chroma is
purely a display transform and does not change the stored ARGB.

### 5.5 Our widget

`OjbsScreen.java:218-235` (picker constants), `3002-3028` (`layoutColorPicker`),
`3051-3119` (`drawColorPicker`), `3125-3198` (click/drag), `3200-3237` (commit/recent),
`3240-3278` (hex keys).

What to fix:

1. Ours is an **overlay** 190 wide x 90 high; Lunar is an **inline** row that grows to 80
   high and pushes scroll content. Change `getHeight`-equivalent and layout, not just paint.
2. Lunar is 338 px wide at minimum for the full swatch grid; ours is 190 and only 3 swatch
   columns. Implement the 112 px control panel + 114 SV + 9 hue + 9 alpha + separators +
   2/1/2 swatch columns.
3. Missing chroma children entirely: checkbox, type cycler, speed slider, speed label.
4. Missing saved/favourite colours (cap 12) and the favourite header icon.
5. Swatch grid is 14 defaults + 4 visible recent (18 slots); Lunar is 12 defaults + 6
   recent + 12 saved.
6. Hex field is below the SV square; Lunar puts it in the header at `x+w-68`.
7. Ours has no `0x20A2A2A2` column separators and no 112x60 left panel.
8. Ours forces `#` into the buffer and caps at 9 chars; Lunar stores 8 value chars and
   renders the `#` separately.
9. Ours does not implement chroma preview; it edits the stored ARGB only.

---

## 6. Enum / dropdown / namedDropdown / dynamicDropdown - #9-10, #19, #23-26

### 6.1 Enum - `CyclingEnumOptionWidget`

`EnumOption.method25` returns `new CyclingEnumOptionWidget<>(this, var1, field7)`
(`EnumOption.java:32-34`) `[LOCAL]`. Geometry (`CyclingEnumOptionWidget.java:13-97`):

- Row height **14**; label at `(x, y+1.5)`, `0xFFC1C0BE`.
- Left arrow at `x+w-115`; right arrow at `x+w-30`; each `IconWidget` hit box **13x13**
  (drawn icon size 4.5 at +2.25).
- Value at `x+w-64`, `y+2.5`, `0xAFC1C0BE`, font 13 Medium; no ellipsis or max width.
- Reset `8x8` at `(x+w-9, y+3)` only when non-default.
- Arrows wrap: left from ordinal 0 -> last; right from last -> 0.
- **No popup, no scroll, no search, no item rows, no checkmark.**

`EnumDropdownWidget` exists (`EnumDropdownWidget.java:17-100`) as a segmented control:
row height 15, `(w - 10*(n-1))/n` per segment, 10 px gaps, base fill `0x40252525`,
uppercase letter-spaced labels, selected fill animating `0x20FFFFFF -> 0xA0FFFFFF` and
hover fill `0x20FFFFFF -> 0x45FFFFFF`. It is **not wired** by `EnumOption` in this tree; it
is only reachable as a custom component `[LOCAL]`.

### 6.2 Dropdown - `DeviceSelectOptionWidget`

`DropdownOption.method25` returns `new DeviceSelectOptionWidget<>(this, var1)`
(`DropdownOption.java:32-34`) `[LOCAL]`:

- Row height 14; label at x.
- Value right-aligned at `x+w-textWidth-10`, `y+2.5`, max **30 chars** then `...`,
  `0xAFC1C0BE`.
- Left arrow immediately left of the text, right arrow at the text end; both 13x13.
- Arrows disable at the first/last choice (`method6(boolean)` on `IconWidget`), tinting the
  icon to `0x3333` instead of `0xFFFF`.
- **No popup, no list, no search, no checkmark.**

### 6.3 Named dropdown - `NavigationButtonWidget`

`NamedDropdownOption.method25` returns `new NavigationButtonWidget<>(this, var1, field8)`
(`NamedDropdownOption.java:38-40`) `[LOCAL]`:

- Same 14-high row, left/right arrows at `x+w-115` / `x+w-30`, reset 8x8 at `x+w-9,y+3`.
- Display text at `x+w-64`, `y+2.5`, supplied by `Function<T,String>` or `toString()`.
- Arrows wrap; empty options list is a no-op.

### 6.4 Dynamic dropdown - `SliderOptionWidget`

Already in §4.4: arrow cycler, no popup.

### 6.5 The only real scroll/list: `DropdownWidget`

`DropdownWidget` (`DropdownWidget.java:11-207`) is **not** the enum popup. It is the 4 px
scrollbar/scroll viewport used inside `MultiSelectWidget`, `CrosshairEditorWidget`,
`SoundListOptionWidget`, `ScrollListWidget` and `ResourcePackListWidget` `[LOCAL]`:

- Scroll offset `field18`; wheel accumulator `field17`; content height `field19`.
- Wheel adds `delta/3`, then each frame rounds to 5 px steps:
  `n = round(field17/5); field17 -= n; field18 += n`.
- Thumb height `max(min(h*h/content, h), min(16, h/2))`.
- Thumb y = `y + (-offset/(content-height)) * (h - thumbHeight)`.
- Track `0x203D3D3D`; thumb `0x20E2E2E2`, hover `0x60E2E2E2`; both are drawn only when
  content exceeds the viewport.
- Dragging the thumb maps `(mouseY - y - thumb/2)/(h-thumb)` clamped 0..1 to content offset.
- Hit test is `x <= mouseX <= x+w && y < mouseY < y+h` (strict y).

### 6.6 Our widget

`OjbsScreen.java:2827-2833` (enum chip), `2919-2961` (`positionDropdown`, `drawDropdown`),
`10256-10298` (`openDropdown`, `dropdownKey`), `1412-1419` (dropdown state).

What to fix:

1. Lunar enums are **arrow cyclers**, not popups. Ours opens a 6-row popup at
   `2919-2961`. Either replace with arrows/value/reset or label it a deliberate deviation.
2. Row pitch in our popup is 11; Lunar list rows are 12 and the scroll viewport is bounded by
   `DropdownWidget`.
3. Our popup has no scrollbar track/thumb; it only changes `dropdownScroll` on wheel.
4. Our named/dynamic dropdowns do not exist; `#23-26` and `#19` have no widget path.
5. Our enum is half-width (`9124-9128`); Lunar enum is full width.
6. No checkmark exists in Lunar's enum; ours highlights the selected row with accent text.
   That is acceptable only as a deviation, not parity.

---

## 7. Keybind / modifierKeybind / autoTextHotkey - #16-18

### 7.1 Shared chip geometry

From `KeybindResetWidget`, `KeybindToggleWidget`, `KeybindCaptureWidget` `[LOCAL]`, and
research 87 §3.3 `[PRIOR 87]`:

- Row height **14**; label at `(x, y+1.5)`, `0xFFC1C0BE`.
- Value chip **70x12** at `(x+w-82, y+2)` for simple/modifier; at `(x+w-90, y+2)` for
  auto-text, leaving 20 px on the right for the deny/lock icons. Exact simple/modifier line:
  `field16.method2(x+w-82, y+2, 70, 12)` (`KeybindResetWidget.java:74`).
- Chip radius **4**; fill is constant `0x40252525`; border animates `0x20FFFFFF` idle ->
  `0x45FFFFFF` active.
- Chip text: normal `0xFFBEC3BD`; clash `0xFFD94242`; capture literal `"?"`; centred with
  font metrics.
- Reset **8x8** at `(x+w-9, y+3)` only when non-default (simple/modifier; not auto-text).
- Clash is **text colour + tooltip**, not a Java badge. Tooltip: 14 high, radius 4,
  fill `0x90000000`, white text at `+12.5/+9`, width `fontWidth+10`
  (`KeybindOptionWidget.java:27-62`) `[LOCAL]`. Web UI additionally has 13x13
  `DUPLICATE_KEY` / `ADVANCED` pills (`research/87` §3.3 `[PRIOR 87]`).
- Assignment is not blocked by a clash; the chip turns red and the tooltip names the other
  owner.

### 7.2 `KeybindResetWidget` - #17 simple keybind

`SimpleKeybindOption.method25` returns `new KeybindResetWidget(this, var1)`
(`SimpleKeybindOption.java:79-81`) `[LOCAL]`.

State machine (`KeybindResetWidget.java:16-125`):

- Click chip: arm; text `?`.
- While armed: `Esc` -> `KEY_NONE` and disarm; left click -> `KEY_NONE`; mouse buttons 2..5
  -> `KEY_MOUSE(n+1)`; any other key -> that `KeyCode`.
- Reset 8x8 restores default, disarms, and resets text.
- `isEditing()` is the armed flag; `method1(pos)` returns true while editing even outside
  the row, so the screen keeps routing keys.

### 7.3 `KeybindToggleWidget` - #18 modifier keybind

`ModifierKeybindOption.method25` returns `new KeybindToggleWidget(this, var1)`
(`ModifierKeybindOption.java:50-52`) `[LOCAL]`.

- Same chip/reset geometry.
- Text is `CTRL + ALT + SHIFT + <key>` in that order (`ModifierKeybindOption.method17`,
  `ModifierKeybindOption.java:46`).
- While armed: `Esc` -> `KEY_NONE`; mouse 2..5 maps to `KEY_MOUSE(n+1)`; a modifier press is
  remembered in `field19`; on release (`update`, `KeybindToggleWidget.java:72-81`) it is
  committed as the value if still armed; a normal key builds
  `new KeyCombo(altDown, shiftDown, ctrlDown, key)` from live state (lines 94-115).
- Reset 8x8 restores default.

### 7.4 `KeybindCaptureWidget` - #16 autoTextHotkey

`AutoTextHotkeyOption.method25` returns `new KeybindCaptureWidget(this, var1)`
(`AutoTextHotkeyOption.java:44-46`) `[LOCAL]`.

`KeybindCaptureWidget.java:21-263`:

- Chip 70x12 at `x+w-90`, plus a **command text field 140x12 at `x+w-235, y+2`**.
- Deny icon 12x12 at `x+w-15, y+2` (only when the hotkey is not a locked/default row).
- Lock icon 12x12 at the right edge, tooltip `hotkeyBtnLocked`.
- Capture is the same `?` / Esc / mouse-map / modifier-release model as #18, plus the
  command field owns typing when not capturing.
- No reset chip; the deny icon is the clear path, and the option's own default/reset is via
  the feature settings header.
- `isEditing()` is true while capturing **or** while the command field is active.

### 7.5 Our widget

`OjbsScreen.java:551-553` (chip constants), `2841-2862` (chip draw, clash badge),
`6667-6673` (`optResetX`), `10191-10232` (`captureKeyName`, `assignCaptured`),
`10222-10232` (routing), `6690-6716` (hold state).

What to fix:

1. Chip fill `0x40252525`; border `0x20FFFFFF` idle, `0x45FFFFFF` active. Ours is
   `FIELD_BG` plus a `PANEL_BORDER` outline (`2846-2848`).
2. Lunar's clash surface is red text + tooltip. Ours adds a badge (`2860-2862`) but never
   draws the `clashesWith` tooltip. Add the tooltip; keep the badge only as a labelled
   deviation.
3. Capture must store modifiers as a chord (`KeyCombo`), not bake them into the display
   string from live keyboard state (`10196-10220`). The lone-modifier release commit exists
   (`6690-6716`) but the value model is still a string.
4. `autoTextHotkey` has no dedicated widget: no command field, deny, lock, or tooltip.
5. Reset hold-to-restore-all (`6675-6716`) is an Ojbs extension; Lunar's reset is a plain
   8x8 click. Keep it only if labelled.

---

## 8. Text - #12

### 8.1 `CommandOptionWidget`

`TextOption.method25` creates `CommandOptionWidget` (`TextOption.java:53-58`) `[LOCAL]`:

- Row height **14**; label at `(x, y+1.5)`.
- Field **90x12** at `(x+w-90, y+2)`: `field16.method2(x+w-90, y+2, 90, 12)`
  (`CommandOptionWidget.java:84`).
- Max length comes from `TextOption.field8` (default **256**, `TextOption.java:91`), set on
  the underlying button via `RRORIIRROCCRRRRIIIIOIIRRIHICIH(maxLen)`.
- A formatter, commit consumer and cancel consumer are attached from the option.

### 8.2 Underlying editor - `MenuButtonWidget`

`MenuButtonWidget.java:20-680` `[LOCAL]` (`research/97` §5.6 `[PRIOR 97]`):

- Text state, max length `field20=256`, cursor `field21`, selection anchor `field22`,
  first visible char `field23`, blink counter `field24`, focused `field31`.
- Padding 4 px; optional icon takes 12 px (`method19()` = `width-8-12` with icon).
- Text colour `0x90FFFFFF`; placeholder `0x30FFFFFF`; password mode repeats `*`.
- Cursor: 0.5 px-wide quad from `x+1.5` to `x+2` (reads as 1 px at GUI scale 1), blink
  **6 ticks on / 6 off**; when at end and below max, draws `_` glyph instead; at max draws
  the caret.
- Selection: blue `0xFF0000FF` quad between anchor and cursor, clipped to the field.
- Horizontal scroll: `field23` advances so cursor stays inside the visible width; no
  scrollbar.
- Keys: Ctrl+A/C/V/X, Backspace/Delete (Ctrl = word), Home/End, Left/Right
  (Shift = selection, Ctrl = word), Enter = onEnter, Esc = unfocus, printable chars through
  formatter. No tab-complete, no history.
- Click positioning: `mouseX - x - padding - icon` -> trim visible text -> set cursor; no
  drag-selection (keyboard only) `[INFERRED]` from the click handler.

### 8.3 Our widget

`OjbsScreen.java:2863-2871` (field draw), `10017-10020` (`beginTextEdit`),
`10234-10254` (`textEditKey`), `9274-9278` (layout).

What to fix:

1. Max length is **48** (`10250`); Lunar default is **256** and the option can set it.
2. No cursor movement, selection, clipboard, Home/End, Delete, word jumps, or horizontal
   scroll. Ours only appends, Backspace, Enter, Esc.
3. Ours draws `_` blink only; Lunar draws a 1 px caret, `_` at end, and a blue selection.
4. Field width 110 vs Lunar 90 (option-dependent); text colour and padding should match
   `0x90FFFFFF`, 4 px.
5. Ours does not honour a formatter/sanitiser or commit/cancel consumer lists.

---

## 9. Button and label - #14-15

### 9.1 Button - `TextOptionWidget`

`ButtonOption.method25` returns `new TextOptionWidget(this, var1, field8)`
(`ButtonOption.java:28-35`) `[LOCAL]`:

- Row height 14; `TextLabelWidget` at `(x, y)`, **12 high**, width = `ButtonOption.field8`
  (default **70**), text offset `-0.7`.
- The label is the click target; `ButtonOption.method7().run()` fires on click.
- When `field9` is true the widget overrides `method3()` to return true (half-width layout).
- No background of its own beyond the `TextLabelWidget` chip pass (`0x40252525` fill,
  `0x20FFFFFF` border, radius 4).

### 9.2 Label - `SpacerWidget` / `ListOptionRowWidget`

`LabelOption.method25` (`LabelOption.java:39-42`) `[LOCAL]`:

- No children: `SpacerWidget`, height **12**; uppercase label at
  `x + (option.method7() ? 0 : 8)`, `y+3`, colour `0xFFC1C0BE`, font 12 Bold.
- With children: `ListOptionRowWidget`; after its own `+14` layout shift the header text is
  at `(rowX+8, y+3)`, children start at `rowX+14`, and row height is `childHeight + 3`.

### 9.3 Our widget

`OjbsScreen.java:2872-2882` (`TYPE_ACTION` chip), `2795-2805` (section header).
Button is rendered as an accent chip, not Lunar's neutral text chip; label headers use an
accent-light letter-spaced style rather than `0xFFC1C0BE` 12 Bold. Low visual risk, but not
parity.

---

## 10. Tri-state - #11

`TriStateOption.method25` returns `new ToggleGroupWidget(this, var1)`
(`TriStateOption.java:40-43`) `[LOCAL]`. `ToggleGroupWidget.java:14-125`:

- Row height 14; track **40x10** at `(x, y+2)`, radius 5:
  `LcuiScreen.method101(var1, this.x, this.y + 2.0F, 40.0F, 10.0F, 5.0F, hover ? 1088611042 : 551740130, true, true, true, true)`
  (`ToggleGroupWidget.java:69`).
- Three segments, each **13.333** wide (`40/3`): `FALSE`, `DEFAULT`, `TRUE`.
- Track fill hovered `0x40E2E2E2`, idle `0x20E2E2E2`; inner 38x8 radius 2.5 `0x35FFFFFF`.
- Knob 13.333x10 radius 5; fill `0xAFDE2152` (false), `0xAF8E8E8E` (default),
  `0xAF29D67A` (true); inner `0x35FFFFFF`.
- Labels: `off`, `/`, `on`; `DEFAULT` uses `FontRegistry.method6()`, the other two use
  `method9()` (both 12 px, different family/weight); active white `0xFFFFFFFF`, inactive
  `0x50FFFFFF`; y = 3 (default) or 3.6.
- Label text at `x+46`, `y+1.5`.
- Hover animation **100 ms**; click maps `(mouseX-x)/13.333` to a segment and sets it.
- Tooltip on the middle segment when `TriStateOption.method8()` is non-null
  (`ToggleGroupWidget.java:90-98`).

Our screen has no tri-state type; `optType` only has boolean/int/float/enum/colour/text/
action/keybind (`708-713`, `9722-9757`). Add `TYPE_TRI_STATE` or encode it as a 3-value enum
with a dedicated renderer.

---

## 11. Sound picker - #13

`SoundOption.method25` returns `new SoundListOptionWidget(this, var1)`
(`SoundOption.java:50-53`) `[LOCAL]`.

`SoundListOptionWidget.java:22-405`:

- Collapsed height **14**; expanded **105**. Header label at x, `y+1.5`.
- Header value right-aligned at `x+w-24-textWidth`, `y+2.5`, `0x80C1C0BE`, ellipsized with
  `...` when wider than `w-24-labelW-10`; when volume is non-default it reads
  `value · volume%`, and `"none"` is localized.
- Reset 6x6 at `(x+w-19, y+4)` when non-default.
- Expand chevron 7x7 at `(x+w-9, y+3.5)`, `0xA0FFFFFF`.
- Expanded panel `(x, y+14, w, h-14)`, radius 4, fill `0x20000000`.
- Search field: `(x+5, y+19, w-61, 13)`, icon `magnifying-glass-12x12.png`; play, folder and
  refresh icons are 13x13 each with 4 px gaps.
- Sound list viewport: `(x+5, y+36, w-14, 48)`, scrollbar **4 px** at `x+w-9`; rows **12**
  high.
- Row selected fill `0x18FFFFFF`, radius 3; the `accept-16x16.png` asset is drawn at
  `(x+4, y+4, rowHeight-8, rowHeight-8)` = 4x4 on a 12-high row, tinted `0xCC80FF80`;
  hover fill `0x10FFFFFF`.
- Row text starts at `x+rowHeight`, centred, `0xFFFFFFFF` hover / `0xAFFFFFFF` idle.
- Volume label at `(x+5, y+89)`; slider at `x+labelWidth+7, y+88,
  w-labelWidth-width("100")-14, 12`; value right-aligned at `x+w-5-textWidth`, `y+89`.
- Selected sound drives `SoundOption`; volume is its `IntegerOption` child, 0..100, default
  25.

Ours has no sound widget. A sound option would currently be coerced by the bridge to a
string/boolean; `chatWidgetType` has no sound token (`6900-6920`).

---

## 12. itemSelect / multiSelect / list / set / map - #27-38

### 12.1 itemSelect and multiSelect - `CrosshairEditorWidget`

`MultiSelectOption.method25` returns `new CrosshairEditorWidget(this, var1)`
(`MultiSelectOption.java:77-80`); `ItemSelectOption` inherits it `[LOCAL]`.
`CrosshairEditorWidget.java:21-265`:

- Max height **140**; actual height `min(140, 17 + 12*rows + 2)`.
- Search field `IconTextButton` 13 high at `(x, y+2, w, 13)`, icon `add-12x12.png`;
  Enter adds the typed value only when it is a known choice, or when exactly one row is
  currently filtered (then that row's value is used).
- List viewport starts at `y+17`; scrollbar **4 px** at `x+w-4`, height `h-17-4`:
  `field23.method2(x+w-4, y+17, 4, h-17-4)` (`CrosshairEditorWidget.java:130`).
- Rows **12** high, pitch 12; `ConfirmButtonWidget` each.
- Row backing `0xCF1F1F1F` fill, `0xCF1D1D1D` border; accept/deny icon 4x4 at `x+4`;
  text at `x+rowHeight`; selected state shows the accept icon.
- Choices are sorted selected-first, then by display text. Search matches both id and
  display text, case-insensitive.
- `ItemSelectOption` choices are the runtime item registry ids (`Bridge.method28().method99()`),
  display text from the item map; the row still draws text + accept/deny, not an item icon.
- `MultiSelectOption` choices are the builder-supplied collection; display function maps
  each id.

### 12.2 list - `MultiSelectWidget` / `ScrollListWidget`

`ListOption.method25` returns `new MultiSelectWidget(this, var1)` (`ListOption.java:121-124`)
`[LOCAL]`. `MultiSelectWidget.java:21-238`:

- Max height **140**; actual `min(140, 17 + 12*rows + 2)`.
- Search chip 13 high at `(x, y+2, w, 13)`, add icon; rows 12 high from `y+17`;
  scrollbar 4 px at `x+w-4`.
- Each row is a removable `ConfirmButtonWidget`; no addable choice list - add by typing in
  the search field and pressing Enter.
- Wheel forwards to the scrollbar.

`OptionFactory.method32` swaps the widget factory to `ScrollListWidget`
(`OptionFactory.java:181-183`; `research/69` §1.3 `[PRIOR 69]`). `ScrollListWidget.java:16-188`:

- Max height **140**; `min(140, 12*rows + 2)`.
- No search field. Rows 12 high, each with up/down reorder arrows (`arrow-up/down-17x17-small`)
  at the row's left, text after them.
- Scrollbar 4 px at `x+w-14`, height `h-4`; reset 6x6 at `x+w-8, y+3` when non-default.
- Height clamped; row order is the `ListOption` order (`reverse` prepends if enabled).

### 12.3 set and map - #33-38

`SetOption` and `MapOption` have **no widget**: `AbstractOption.method25` returns null
(`AbstractOption.java:457-459`) and neither class overrides it `[LOCAL]`. Their values are
mutated in place and re-published through `method2(collection)`. A UI can only show them via
a custom component trait (`OptionTraits.field13`) or by the owning feature rendering its own
screen. Do not coerce them to a boolean row.

### 12.4 Our widget

`OjbsScreen.java:9722-9757` (spec parser), `9790-9835` (normalise), `708-713` (type set).
Ours has no multi-select, item-select, list, set or map type. The parser maps anything
unknown to `TYPE_BOOLEAN`, then heuristically recovers keybind/text from the value shape
(`9745-9751`). That is the root of the "42 types -> 5" loss.

What to fix:

1. Add explicit type tokens for multiSelect/itemSelect/list/set/map and keep them distinct
   from boolean.
2. Port `CrosshairEditorWidget` and `MultiSelectWidget` as the two searchable list widgets;
   add `ScrollListWidget` for the reorderable list variant.
3. Enforce the 140 px cap and 4 px scrollbar with the Lunar thumb formula.
4. Keep set/map as no-widget or custom-component-only; do not invent a boolean.

---

## 13. Unit / simple - #39-42

- #39 `OptionFactory.Data` builds an anonymous `AbstractOption<Void>` with `get()` always
  null and a no-op setter (`OptionFactory.java:246-279`) `[LOCAL]`. No widget.
- #40-42 `SimpleOptionBuilder<T>` builds an anonymous `AbstractValueOption<T>` with the
  supplied codec/default (`OptionFactory.java:281-300`) `[LOCAL]`. No widget unless a
  custom component trait is attached at the call site.
- In a menu these are spacers/holders or plugin extension points; they should not render a
  toggle just because the bridge cannot carry their value.

---

## 14. Conditional and guarded options, greying, tooltips

### 14.1 The two wrappers

`ConditionalOption<T>` and `GuardedOption<T>` both implement `ClientOption<T>` by
delegating to an inner option and checking a `BooleanSupplier` (`ConditionalOption.java:28-127`,
`GuardedOption.java:27-126`) `[LOCAL]`:

- When the supplier is true, every mutator (`method10/11/12/13/21/reset/method19`) is a
  no-op, e.g. `if (!this.field2.getAsBoolean()) { this.field1.method10((T)value1); }`
  (`GuardedOption.java:47-51`).
- `get()`, `getValue()`, `isDefault()`, `isHidden()`, `method18(widget)` delegate unchanged.
- `ConditionalOption` is used by `UnlockableFeature.method1()` for locked mods
  (`UnlockableFeature.java:28-32`); `GuardedOption` by `Nameplate.method1()`
  (`Nameplate.java:28-32`).

### 14.2 There is no automatic greying

Neither wrapper changes alpha, text colour, hover, or tooltip. The widget still renders at
full alpha and still consumes clicks; the click simply does not change the value. That is a
dead control, not a greyed control. `OptionWidget.method3()` is a layout/visibility flag from
`OptionDisplay.method5()`, not a guard check (`OptionWidget.java:34-36`) `[LOCAL]`.

A separate `OptionDisplay` boolean supplier can hide a row: `DisplaySpec.method4()` returns
the supplier's value, `AbstractOption.isHidden()` returns it, and every widget's `getHeight()`
returns 0 when hidden (`DisplaySpec.java:72-90`, `AbstractOption.java:181-184`) `[LOCAL]`.
That is the only built-in visual condition.

Widget-specific disabled tinting exists only for arrow icons at the first/last choice
(`IconWidget.method6` -> `0x3333` instead of `0xFFFF`) and for the web UI's badge pills
`[PRIOR 87]`.

### 14.3 Tooltips

- Option description: `OptionWidget.method3(ctx,pos)` looks up `name + "Description"`; if
  the translation exists it wraps at **150 px**, 8 px line pitch, background
  `0xB4000000`, radius 4, white 12 Light at `+12.5/+9` (`OptionWidget.java:38-73`) `[LOCAL]`.
- Tri-state middle segment: uses `TriStateOption.method8()` (`ToggleGroupWidget.java:90-98`).
- Keybind clash: `clashesWith` tooltip, 14 high, `0x90000000` (`KeybindOptionWidget.java:27-62`).
- Colour alpha unsupported: `infoAlphaSupport` tooltip when hovering the alpha column while
  the option does not support alpha (`ColorPickerOptionWidget.java:522-524`).
- No "locked" tooltip is attached by `ConditionalOption` or `GuardedOption`.

### 14.4 Our widget

`OjbsScreen.java:2807` (`optInert` label colour `TEXT_DISABLED`), `13442-13446`
(reference-row toast), `2626-2634` (header tooltips only).

What to fix:

1. `optInert` is an Ojbs concept ("reference row - option table not pushed"), not Lunar's
   conditional/guarded state. Do not use it to model locked options.
2. If a guard is present, either keep the row fully live-looking and silently reject writes
   (Lunar's current behaviour, poor UX) or add an explicit disabled style + lock tooltip as
   a documented improvement. Do not claim greyed parity when there is none.
3. Add description tooltips to every option row, not just the detail-pane header icons.

---

## 15. Variance, layout and hit-test notes

- **Half-width rule:** Lunar derives it from `OptionDisplay.method5()` (builder
  `method8()`); Toggle sets it true, TriState's widget overrides it, `ButtonOption` can
  override it when its `field9` flag is set, and `ExpandableListOptionWidget` returns true
  while collapsed. Every other factory widget defaults to full width. Ours hard-codes
  boolean/enum/keybind (`OjbsScreen.java:9124-9128`) - enum and keybind should be full
  width `[LOCAL]`.
- **Row pitch:** Lunar option rows are 14 high; ours are 20 (`OjbsScreen.java:164`). This is
  a 43% density loss and compounds with every expanded widget.
- **Indent:** both use 15 px for nested options; ours matches (`211`, `2817`).
- **Hit boxes:** Lunar's base is the widget rectangle, but several widgets intentionally
  extend clicks to the whole row (HoverInfo toggle, Expandable header split, colour header
  zones, keybind chip). Ours mostly uses the widget rectangle or the whole row
  (`13460-13465`); align each widget's intended target rather than a single rule.
- **Reset:** Lunar reset is a plain 8x8 (or 6x6 colour/sound) click. Ours adds a 200 ms hold
  to reset the whole page (`6675-6716`); keep only as a labelled extension.
- **Scrollbars:** Lunar thumb
  `max(min(h*h/content, h), min(16, h/2))`; ours `max(8, h*view/content)`
  (`OjbsScreen.java:2350-2360`). Ours has a lower minimum and no 5 px wheel quantiser.

---

## 16. Top-10 widget parity gaps, ranked

| Rank | Gap | Evidence | Fix | Effort |
|---:|---|---|---|---|
| 1 | **Type collapse:** only ~8 widget shapes exist for 42 factory types; set/map/simple have no widget, and sound/tri-state/multi-number/multi-select/list are absent. | `OjbsScreen.java:708-713`, `9722-9757`; §1 table | Add explicit type tokens and the missing widgets; never coerce unknown to boolean. | L |
| 2 | **Toggle is 12x6 with a 4 px knob**, not 30x10 with a 20x10 knob, and has no 100 ms slide or Lunar colours. | `OjbsScreen.java:168-170`, `8398-8402`; `HoverInfoOptionWidget.java:53-66` | Rebuild the toggle geometry, colours and animation. | S |
| 3 | **Colour picker is a 190x90 overlay**, missing the 112 px chroma panel, saved colours, header hex and 338 px swatch layout. | `OjbsScreen.java:3002-3119`; `ColorPickerOptionWidget.java:222-327` | Make it inline 80 high; port the full layout and chroma children. | M |
| 4 | **Slider handle/fill/step/notches/value side are all off**: 4x8 rect + accent fill + range/100 + 4 ticks + right label vs circle + no fill + 0.01 + endpoints + left label. | `OjbsScreen.java:2884-2893`, `10076-10096`; `NumberSliderWidget.java:86-137` | Port the exact track/handle math and option-step rounding. | S-M |
| 5 | **Text editing is a 48-char append-only field** with no cursor, selection, clipboard, word jumps or scroll; Lunar is 256 default with full `MenuButtonWidget`. | `OjbsScreen.java:10234-10254`; `MenuButtonWidget.java:246-445` | Port the editor state machine and caret/selection draw. | M |
| 6 | **Keybind capture stores a display string**, not a `KeyCombo`; no clash tooltip; no autoText command/deny/lock widget. | `OjbsScreen.java:10191-10232`, `2841-2862`; `KeybindCaptureWidget.java:21-263` | Split key + modifiers in the model; add the tooltip and auto-text row. | M |
| 7 | **Enum/dropdown family is a popup in ours and arrows in Lunar**; named/device/dynamic cyclers have no path. | `OjbsScreen.java:2919-2961`; `CyclingEnumOptionWidget.java:13-97` | Replace the popup with arrow/value/reset, or label the deviation; add the three cyclers. | S-M |
| 8 | **No sound picker**; a sound option is coerced to boolean/text. | `SoundListOptionWidget.java:22-405`; `OjbsScreen.java:6900-6920` | Port the 14/105 expandable picker with search, list, volume. | M |
| 9 | **Layout density and half-width rule:** 20 px rows vs 14; enum/keybind are half-width in ours and full-width in Lunar. | `OjbsScreen.java:164`, `9124-9128`; `ListOptionWidget.java:160-200` | Row height 14 (with explicit compact list rows where needed); derive half-width from display flag. | S |
| 10 | **Conditional/guarded and disabled states are not modelled**; `optInert` stands in, and option description tooltips are missing. | `OjbsScreen.java:2807`, `13442-13446`; `ConditionalOption.java:28-127`, `GuardedOption.java:27-126` | Separate hidden / guarded / inert; add tooltip on every row; document any added disabled style. | S-M |

Effort: S = under a day, M = 1-3 days, L = structural/several widgets.

---

## 17. Evidence index and limits

| Claim | Source |
|---|---|
| 42 factory methods and return types | `.../config/option/OptionFactory.java:14-244` |
| Widget choice per option | each option's `method25`; summary in §1 |
| Toggle geometry/colours | `.../ui/widget/HoverInfoOptionWidget.java:53-66`, `ExpandableListOptionWidget.java:82-138` |
| Slider geometry/math | `.../ui/widget/NumberSliderWidget.java:38-208`, `NumberOptionWidget.java:100-201` |
| Colour picker layout | `.../ui/widget/ColorPickerOptionWidget.java:222-562`, `ColorPickerWidget.java:34-38` |
| Chroma math | `.../util/rewindhandlers/Gui2Extension.java:9-22`, `ColorOption.java:244-251` |
| Enum/cycler geometry | `CyclingEnumOptionWidget.java:13-97`, `DeviceSelectOptionWidget.java:11-86`, `NavigationButtonWidget.java:15-114` |
| Scroll viewport math | `DropdownWidget.java:11-207` |
| Keybind chip/capture | `KeybindResetWidget.java:12-125`, `KeybindToggleWidget.java:15-151`, `KeybindCaptureWidget.java:21-263`, `KeybindOptionWidget.java:20-68` |
| Text editor | `MenuButtonWidget.java:20-680`, `CommandOptionWidget.java:21-136` |
| Tri-state | `ToggleGroupWidget.java:14-125` |
| Sound picker | `SoundListOptionWidget.java:22-405` |
| Multi-select/list | `CrosshairEditorWidget.java:21-265`, `MultiSelectWidget.java:21-238`, `ScrollListWidget.java:16-188` |
| Guard/condition | `ConditionalOption.java`, `GuardedOption.java`, `DisplaySpec.java:72-90` |
| Prior geometry/palette | research 52 §3.7-3.10; 69 §1-3; 87 §3.3 and §5; 90 §4/§6; 95 §3; 97 §5 |

Limits:

- No live Lunar menu session was run; click boxes marked `[INFERRED]` come from the base
  hit test and the unconditional click handlers, not from a pixel capture.
- The `OptionFactory` and widget classes are decompiled; method names `methodN` are stable
  only within this tree snapshot.
- Sound list contents and item registry contents are runtime data; only their widget shapes
  and caps are specified here.
- `ColorPickerOptionWidget`'s dynamic texture path assumes a texture-upload bridge; our
  1.8.9 helper instead dithers 3 px cells, which is a documented rendering deviation, not a
  geometry one.
- The exact ARGB of anti-aliased text and blended edges depends on the 1.8.9 GL blend state;
  the constants above are the unblended source colours.
