# 42 - Lunar in-game mod menu reverse engineering (1.8.9)

Read-only research. Inputs: `%TEMP%\lunar-re` (19,499 class files from the installed
`lunar.jar`), `%TEMP%\lunar-src` (partial decompile), `%TEMP%\lunar-src42b/c` (this pass's
Vineflower output for the mod-menu packages), the live
`settings/game/Default/mods.json`, `lunar-lang.jar`, and prior docs 13/21/27/35.
No repo code or other doc was modified.

Tags: **[LOCAL]** = read directly from bytecode, decompiled source or a local file;
**[INFERRED]** = deduced from call sites/usage, not observed at runtime. Obfuscated names are
quoted as-is with a role label. This is an implementation map, not a design spec.

Notation: `Class#method` always means the real obf class. `[ARG]` after a colour gives the
signed decimal literal as it appears in bytecode, so it can be checked against `javap -c`.

---

## 0. What the menu actually is

- The mod menu is a Java-drawn `GuiScreen`: `sexwudjluyhhpl extends zgwgfzqpddrsea`, language path `.settings`, panel **492 x 303** centred. [LOCAL] `sexwudjluyhhpl#init`, `#getLanguagePath`
- One root widget owns everything: `fjhwqdwpadgqzi` (header, tab strip, profile rail, content, footer). [LOCAL] `fjhwqdwpadgqzi#pdtascpqsxosir`, `#wfvqqugcswpwpd`
- Tabs are `mods`, `settings`, `waypoints`, plus `staff` only when a staff mod is enabled. [LOCAL] `fjhwqdwpadgqzi` ctor
- `waypoints` is not a Java page: the tab handler opens the WebOSR UI at route `/navigator` and selects tab index 2. [LOCAL] `fjhwqdwpadgqzi` ctor, lambda on `ldgisfbczyhyjs var5` -> `yqrlxlrxzcvqku#jcrbsycjvbfgjr("/navigator")`
- The Java menu and the WebOSR settings window are two different UIs. The web settings screen (doc 35) is not this menu; this menu's `settings` tab is Java-drawn by `gylxqrnwptrvra` with GENERAL / PERFORMANCE / CONTROLS categories. [LOCAL] `gylxqrnwptrvra#pdtascpqsxosir`

---

## 1. Class map

All `com.moonsworth.lunar.client.*` unless stated.

| Obf name | Role | Evidence |
|---|---|---|
| `bhpewoijxhvutg.qzccivjzzflgzg.sexwudjluyhhpl` | Mod-menu screen host; fixed 492x303; owns root widget | [LOCAL] `#init`, `#getLanguagePath` |
| `...qzccivjzzflgzg.vahllbxkllsmdw.fjhwqdwpadgqzi` | Menu root: header logo/close, tab strip, profile rail, footer buttons, content dispatch | [LOCAL] `#pdtascpqsxosir`, `#wfvqqugcswpwpd`, ctor |
| `...vahllbxkllsmdw.rdlpmogbrpgzma` | Mods tab: category chips, search field, sort button, layout toggle, 3-col grid / compact list, drag reorder, scroll | [LOCAL] `#jlxxjdghzgfjgz`, `#pdtascpqsxosir`, ctor |
| `...vahllbxkllsmdw.liydtmnolcswvu` | Full mod card, 115x112 | [LOCAL] constants `elifjhilufdbkk=112`, `bmtgmcdnyjhezj=115` |
| `...vahllbxkllsmdw.kbrjqhhtkeqlvm` | Compact mod row, 115x22 | [LOCAL] constants `qrpzvblvgimygo=22`, `rjzohfrhrbbjmm=115` |
| `...vahllbxkllsmdw.ipmwnevqkatseb` | Mod detail pane: title/back, description, option search, option widgets, reset defaults/position/keybind | [LOCAL] `#pdtascpqsxosir`, ctor |
| `...vahllbxkllsmdw.gylxqrnwptrvra` | Settings tab: category rail + search + 2-column option list | [LOCAL] `#pdtascpqsxosir` |
| `...vahllbxkllsmdw.zmsrknsxwciqws` | Staff tab: same card grid filtered to staff mods | [LOCAL] `#pdtascpqsxosir` |
| `...vahllbxkllsmdw.ewasxipcfriehq` | Category/filter chip (14 px high) | [LOCAL] `#nkuydgfyiafizx` |
| `...vahllbxkllsmdw.ldgisfbczyhyjs` | Header tab button (16 px high, width text+16) | [LOCAL] `#nkuydgfyiafizx` |
| `...vahllbxkllsmdw.qsvtjupexlwcpd` | Profile row in the rail (105 wide, 16 hit) | [LOCAL] `#wfvqqugcswpwpd` |
| `...vahllbxkllsmdw.fakaeqjouwwjql` | "Edit HUD layout" footer button | [LOCAL] ctor `editHudLayout` |
| `...vahllbxkllsmdw.lkatmlqbsdalgv` | Sort indicator (icon 12x12, tooltip 150 px wide) | [LOCAL] `#wfvqqugcswpwpd` |
| `...vahllbxkllsmdw.znvuexovlhpqbb` | Grid/compact toggle (12x12 icon) | [LOCAL] `#wfvqqugcswpwpd` |
| `...jerkmdnjhrjkte.fptvuzeilaqkvu.wgzlycmwstkmau` | Option-row base: label, height, tooltip, reset | [LOCAL] `#cnkgagxhesdift`, `#hvyowlepcyndxs` |
| `...fptvuzeilaqkvu.lmsagvaapngybn` | Boolean toggle row | [LOCAL] `#wfvqqugcswpwpd`, `#nhhppmtunsmlxl` |
| `...fptvuzeilaqkvu.femfzvwhzexprq` / `izfesurphgnqwq` | Number slider row + multi-value slider | [LOCAL] `#wfvqqugcswpwpd`, `#cnkgagxhesdift` |
| `...fptvuzeilaqkvu.vliztcnosjptts` | Slider track/handle, smoothing, notches, Shift precision | [LOCAL] `#wfvqqugcswpwpd`, `#update`, `#ynbshvdcdorlve` |
| `...fptvuzeilaqkvu.cgzlzntgbawazr` | Enum option as left/right arrows (no dropdown) | [LOCAL] `#wfvqqugcswpwpd` |
| `...fptvuzeilaqkvu.kqtzwpaftqaocc` | Colour option, expanded HSV picker (80 px) | [LOCAL] `#getHeight`, `#wfvqqugcswpwpd` |
| `...fptvuzeilaqkvu.mlhrzoylcrlewc` | Multi-modifier keybind option + capture | [LOCAL] `#fvvafqncuuyyza`, `#update` |
| `...fptvuzeilaqkvu.xbahabuzivdswj` / `xriansanqcoatz` | Generic text field + search field | [LOCAL] `#tifjsyappqvovo`, `#dbjpawbgdtjril` |
| `...fptvuzeilaqkvu.trhrefvqmkaxdo` | List option as left/right carousel | [LOCAL] `#wfvqqugcswpwpd` |
| `...fptvuzeilaqkvu.qthwbsbcloqqxd` / `swckecqglyhydi` | Collapsible group / section header | [LOCAL] `#hrouasnnxmqnaf` |
| `...fezrnkshcocqyz.ptqluowbnpxkso.ymcojylhbgyccw` | `mods.json` aggregate manager | [LOCAL] `#hwpdpvggmueads` returns `mods.json` |
| `...fezrnkshcocqyz.rlgophwzdyzdhy` | Feature manager: per-mod file and aggregate save, locking, coalescing | [LOCAL] `#awzxnbyyaalwxu`, `#tathgwdyvfnwtl` |
| `...fezrnkshcocqyz.jxiwshadsbitmp` | Savable-file contract (`load`/`save`/merge) | [LOCAL] `#tquqiuobeuedkt`, `#xqfnwcknyadgkk` |
| `...util.hjdgkypmarcnnt.iyheoklbmdnukn` | Atomic writer + `.settings.lock` file lock | [LOCAL] `#fuxoqnvewcjdst`, `#xqcmsdytitocqx` |
| `...kflpdlsnedgziu.wqplyigusdcloy` | Profile manager (switch/clone/delete, cap 8) | [LOCAL] `#izzkxeudczofbr`, `#kehuirftdomfkc`, `#infmyetfabzxkl` |
| `...fezrnkshcocqyz.ptqluowbnpxkso.kvmcavphcxdgtk` | Mod-menu settings object (sort mode, compact, search options, branding colour) | [LOCAL] `rdlpmogbrpgzma` reads `#xkrjjqfedpqkoe` |
| `...witpntmnmvjldu.jiisrrsfutmvgh$epswbcyymxpcii` | Sort enum `LAST_MODIFIED, ALPHABETICAL, CUSTOM` | [LOCAL] javap constants; ids `lastModified`, `alphabetical`, `custom` |
| `...szqtukmelnhzeu.ksgosktpkefgzu` | Mod category enum `new, hud, server, mechanic, dev, none` | [LOCAL] javap constant pool |
| `...szqtukmelnhzeu.dkglwlxbrjglnf` | Per-mod metadata: `seen`, `lastModified`, `favorite` | [LOCAL] `#load`, `#djjzrttvgwvcss` |
| `...vahllbxkllsmdw.tjguwrzbgfhxzt` | Favourite star (9x9), toggles `dkglwlxbrjglnf` | [LOCAL] `#wfvqqugcswpwpd` |
| `...vahllbxkllsmdw.vpidbdmgavccip` | Card enable pill + locked/override state | [LOCAL] `#wfvqqugcswpwpd` |
| `...vahllbxkllsmdw.plfloitdlmazwm` | Card gear -> detail | [LOCAL] ctor wiring in `liydtmnolcswvu` |
| `com.lunarclient.apollo.module.modsettings.ModSettingModuleImpl` | Apollo configurable-settings handler | [LOCAL] `#handleConfiguration`, `#updateOptions` |
| `com.lunarclient.apollo.configurable.v1.ConfigurableSettings` | Proto: oneof target, `enable`, `properties` map | [LOCAL] javap fields |
| `...eqejaykhrtlfix.mhqmidaryaagqs.eifocywhylrcuy` | Per-option server/client override interface read by cards | [LOCAL] `liydtmnolcswvu` ctor; enum `hkrwqtbzjxmabj` |

---

## 2. Layout geometry and style constants

### 2.1 Shell

All [LOCAL] `fjhwqdwpadgqzi#pdtascpqsxosir` / `#wfvqqugcswpwpd` unless noted.

| Region | Geometry |
|---|---|
| Panel | 492 x 303 at `(screenW-492)/2, (screenH-303)/2`; header 32; body to footer |
| Header divider | `y+32.5`, 0.5 px, `0x20FFFFFF` [ARG 553648127] |
| Tab strip | y+8, each tab 16 high, width `font(text)+16`, 8 px gaps, whole strip centred |
| Close button | 16x16 at `(w-24, 8)` |
| Profile rail | x=0, width 105; list panel at `y+42`, height `h-70`, radius 8; footer panel at `y+h-66` (h 38) or `y+h-80` (h 52 when profile sharing is available), radius 8 |
| Profile rows | start `y+43`, pitch 16, row 14 high, full 105 width; icon 8x8 at x+2; label x+12 (x+8 without icon), letter-spaced; pencil 8x8 at x+95, hit x+95..104 |
| Content region | `(x+110, y+42.5, w-115, h-48)` |
| Footer buttons | Edit HUD 88x11 at `(8, h-15.5)`; New Profile 94x12 at `(5,h-46)`; Profile sharing 94x12 at `(5,h-60)`; Import 94x12 at `(5,h-74)` |

### 2.2 Mods tab (content-local coordinates)

[LOCAL] `rdlpmogbrpgzma#pdtascpqsxosir`, `#wfvqqugcswpwpd`, `#cnkgagxhesdift`.

- Top row: chips at y+1 (14 high, width text+16, 4 px gaps); sort icon 14x14, layout icon 14x14; search field y+1, 14 high, x after the icons, width to the right edge.
- Grid: starts y+22; **3 columns**; normal card **115 x 112**, compact card **115 x 22**; gap **8** both axes. Column x = `x + (115+8)*col`; row y = `y + 22 + (112+8)*row`.
- Card internals (normal): icon 26x26 at centre, `y+h/2-40`; name centred at `y+h/2-3`; enable pill full-width 20 high at `y+h-20`; gear row 20 high at `y+h-40`; favourite star 11x11 at `(x+3,y+3)`.
- Compact internals: 115x22; icon 10x10 at `(x+6,y+6)`; name at x+20; 22x22 enable toggle at right edge.
- Scroll viewport: `(x, y+20, w, h-20)`; scroll bar 4 wide at `x+w-6`, `y+20`, height `h-20`.
- Dragging a card: on press the card is recorded with a 350 ms settle timer; the list re-orders live and `panelIndex` is rewritten when the pointer crosses another card. [LOCAL] `rdlpmogbrpgzma#wfvqqugcswpwpd`, `#civhephjkkjtdy` (`350L`)

### 2.3 Detail pane

[LOCAL] `ipmwnevqkatseb#pdtascpqsxosir`, `#wfvqqugcswpwpd`.

- Header: back chevron 8x8 at `(x+7,y+4)`, hit `x<=25` and `y+3..y+21`; title at `(x+30,y+7)`; divider 1 px at y+24.
- Right icon row at y+6: reset defaults 14x14, reset position 14x14 (HUD mods only), keybind 14x14; icons march left in 18 px steps; search field 100x14 is placed left of them.
- Option list starts `y+27` (plus description block height: 8 px per wrapped line + 8, plus 8+4 for author lines).
- Option rows: full width by default; "half" options split into **two columns** of `w/2`; non-list options are indented **15 px**; group headers get no indent.
- Scroll bar: 4 wide at `x+w-6`, `y+27`, height `h-40-description`.

### 2.4 Palette (ARGB)

[LOCAL] literals in `fjhwqdwpadgqzi`, `rdlpmogbrpgzma`, `liydtmnolcswvu`, `kbrjqhhtkeqlvm`, `lmsagvaapngybn`, `vliztcnosjptts`, `ewasxipcfriehq`, `ldgisfbczyhyjs`, `cbpislvyaiqrss`.

| Use | ARGB | Decimal |
|---|---|---|
| Panel outer edge | `0x601E1E1E` | 1612586526 |
| Panel inner fill | `0x401E1E1E` | 1075715614 |
| Panel border | `0xB21A1818` | -1306912744 |
| Header wash | `0x36000000` | 905969664 |
| Divider / hairline | `0x20FFFFFF` | 553648127 |
| Rail list panel | `0x20000000` | 536870912 |
| Footer panel | `0x40000000` | 1073741824 |
| Active profile row | `0x20FFFFFF` | 553648127 |
| Profile pencil | `0x33FFFFFF` | 872415231 |
| Profile icon | `0xA6FFFFFF` | -1493172225 |
| Profile label | `0xAFFFFFFF` | -1342177281 |
| Card fill | `0x20E2E2E2` | 551740130 |
| Card hover gradient | `0x20575757` -> `0x50676767` | 542594903 -> 1348953959 |
| Option label | `0xFFC1C0BE` | -4079426 |
| Secondary value | `0xAFC1C0BE` | -1346256706 |
| Mod name on compact row | `0xFFB5B5B5` | -4868683 |
| Chip active | `0x60A2A2A2` | 1621271202 |
| Chip inactive | `0x20A2A2A2` | 547529378 |
| Chip blue (special) | `0x805788D2` | -2141746990 |
| Tab active text | `0xFFBEC3BD` | -4275267 |
| Tab idle text | `0x96BEC3BD` | -1765882947 |
| Toggle on / hover | `0xAF29D67A` / `0xFF29D67A` | -1356212614 / -14035334 |
| Toggle off / hover | `0xAFDE2152` / `0xFFDE2152` | -1344396974 / -2219694 |
| Toggle inner | `0x36000000` | 905969663 |
| Toggle hover track | `0x40E2E2E2` | 1088611042 |
| Slider track | `0xFF1A2323` [INFERRED name] | -15066341 |
| Slider handle | `0xFF4F94FC` | -11561732 |
| Scrollbar track | `0x203D3D3D` | 540884285 |
| Scrollbar thumb / hover | `0x20E2E2E2` / `0x60E2E2E2` | 551740130 / 1625481954 |
| Tooltip background | `0xB4000000` | -1275068416 |
| Text field text | `0x90FFFFFF` | -1862270977 |
| Text field placeholder | `0x30FFFFFF` | 822083583 |
| Selection / drag highlight | `0x2AFFFFFF` | 721420287 |

### 2.5 Radii, fonts and scrollbar

- Radii: panel outer 4, inner 3.25, border stroke 5; header 5; rail list 8; rail footer 8; profile row 5; tab/chip 4; card 6; toggle 5 (inner 2.5); tooltip 4; compact card 3. [LOCAL] the rounded-rect calls above.
- Font registry ids actually used: `ROBOTO_18_LIGHT` option/mod labels, `ROBOTO_13_MED` enum values and search, `ROBOTO_12_BOLD` toggle ON/OFF, `ROBOTO_10_BOLD` slider min/max, `ROBOTO_14_BOLD` slider value editor, `ROBOTO_12_LIGHT` tooltips and profile rows. [LOCAL] call sites in `wgzlycmwstkmau`, `lmsagvaapngybn`, `vliztcnosjptts`, `qsvtjupexlwcpd`.
- Scrollbar: track width 4; thumb height `max(min(h*h/content, h), min(16, h/2))`; wheel delta accumulates and is rounded in steps of 5 (`cldpycywlhyyzf`), giving smooth wheel movement; dragging the thumb jumps proportionally. [LOCAL] `cbpislvyaiqrss#aoipezkxbppkll`, `#foxmpqetxkwnwh`, `#jfxcotaauqpqzo`

---

## 3. Widget behaviour

[LOCAL] all rows below; each names the class that owns the behaviour.

| Widget | Option type | Metrics | Behaviour |
|---|---|---|---|
| Boolean row `lmsagvaapngybn` | `xbypqowvbvnpmq` | 30x10 track at y+2, radius 5; knob 20x10; text at knob+10, y+3 | Click anywhere on the row calls `option.update(!get())`; knob slides with a 100 ms animation (`xirksnkedtrrum(100L)`); on green / off red; optional consumer fires after update |
| Boolean pill `vpidbdmgavccip` | card enable | 30x10, radius 10, inner 5 | Click toggles `option.update(!get())` unless a server/override value exists (`nbedzxctdgmyqz != null`); then it renders LOCKED and does nothing; tooltip names allowed/disallowed or modpack allowed/disallowed |
| Slider `vliztcnosjptts` | `yfatypbqllqzre` | Row 14 high; track height `h/4`; handle `h/3`; notch ticks; value text right | Press-drag and click-jump both update immediately: `t = (mouseX - x - pad)/trackW`, clamped; edges snap to min/max at `t<=0.01`/`>=0.99`; Shift gives a precision step `10^floor(log10(range))/10`; values are rounded to that step. Display is interpolated from the previous value over 500 ms, then 250 ms; notches fade in with a 40/255 alpha ramp |
| Slider text edit `femfzvwhzexprq` | same | 16x12 field, width text+12 clamped 16..60 | Click the value text to edit; input is sanitised to one dot and `[0-9.-]`; on blur it parses to the option's numeric type (Integer/Long/Short/Byte/Double/Float) and commits; reset button 8x8 appears when non-default |
| Multi-value slider `izfesurphgnqwq` | `yfatypbqllqzre` with list | One 16x12 field per value, 20 px pitch; "apply to all" 12 px text at right | Each field edits independently; "apply to all" forwards the click to every value; row label is drawn at `x-24` |
| Enum row `cgzlzntgbawazr` | `mptyhmccliabmt` | Left arrow at `w-115`, right at `w-30`, value text at `w-64` | Arrows wrap modulo the enum constants; right-click on the value area does not open a popup; value is `13_MED`, reset 8x8 when non-default |
| Colour row `kqtzwpaftqaocc` | `tywpacxvzklnav` | Collapsed 14; expanded 80; SV square 114x60; hue/alpha columns 9 wide; hex field 45x10; swatch grid 6x2 at two x positions | Header click toggles expansion; expanded height recomputes layout. SV image is generated from HSB at 114x60 and cached per hue. Drag inside sets saturation/brightness; hue and alpha columns set their channels; hex accepts 1..8 hex chars, pads with zeros, forces alpha 0xFF when the option does not support alpha. 12 default swatches + 12 recent (cap 6 in the recent deque? field `faaevfcmlzimck` is an ArrayDeque(6)) |
| Keybind chip `mlhrzoylcrlewc` | `rghasejmfutemn` | Chip at `w-12-textWidth`, 12 high | Click arms capture and shows `?`; Esc clears to `KEY_NONE`; left click while armed clears; mouse buttons 2..5 map to `KEY_MOUSE*`; Shift/Ctrl/Alt/F1..F25 are captured as modifiers; on commit it builds `fajrokncsieayj{alt,shift,control,modifier,value}` through `#unuqicgnpwqmtc`; clashing binds render red via `cvxzwmhgrlnypq#isUnique` |
| Single-key chip `mdeqcdkcmgtqip` | `wdsjuweixzradp` | Same chip | Mirrors the bound Minecraft `KeyBinding`; same capture/clear/clash rules |
| Text field `xbahabuzivdswj` | string option / colour hex | Caret 1 px, blink 6 ticks; max 256 chars | Full editing: Ctrl+A/C/X/V, Home/End, Shift selection, Ctrl+Arrow word move, Backspace/Delete, clipboard sanitised to one line; text scrolls to caret |
| List carousel `trhrefvqmkaxdo` | `jpzzxdiuvnslhv` | Left arrow `w-115`, right `w-30`, value at `w-64` | Arrows move through the option's allowed values and wrap; no editable rows |
| Enum-of-objects carousel `jdfrhmonplaxzl` | `xhplxvmxynmqhn` | Arrows beside a 30-char ellipsised value | Arrows move through registered devices/options; endpoints disable the arrow |
| Group header `swckecqglyhydi` | `lnmkfvnctptioq` | Header 14 high; children indented | Click toggles collapse; rows are rebuilt when the option tree changes; hidden groups are pruned |
| Reset per option `vvartfsmmkobfm` | any | 8x8 icon at `w-9, y+3` | Calls `option.reset()`; shown only when `!isDefault()`; for HUD position, calls `qmxysybkamgmac#xpyzdyouwxxvwh` |

---

## 4. Search, sort, chips, favourites

### Search [LOCAL]

- Query normalisation: `flcfmicrtbjetk.qqbdhhaucprwhi` (lowercase, formatting stripped) in both the mod list and the detail pane.
- Mod matching is **prefix per token**, not substring/fuzzy. `crpfbfrubuiwoh#qlpgtoiseoayju` builds two token lists per mod: name/description/id tokens and option-name tokens. `#ecjfauqsycpqmh` returns true if any token `startsWith(query)`. `#ddnyxrhprlphsi` does the same for option names but only when the "search options" setting is on (`kvmcavphcxdgtk#...aftiutdqbzzxek`). `rdlpmogbrpgzma` tries the first list, then the second.
- Detail-pane matching (`ipmwnevqkatseb#dqanohagpnzwri`) is different: display name `contains(query)`, or any split word `startsWith(query)`; group children are searched recursively via `qthwbsbcloqqxd#hrouasnnxmqnaf`.
- **Debounce: none.** Text changes call the on-change hook and the list is filtered in the next layout pass. The only timer in the flow is the 350 ms drag-settle in the mod grid. [LOCAL] absence of any timer in `rdlpmogbrpgzma#civhephjkkjtdy`; `350L` literal.

### Sort [LOCAL]

- Enum order is `LAST_MODIFIED, ALPHABETICAL, CUSTOM`; render default when absent is `ALPHABETICAL` (`lkatmlqbsdalgv#wfvqqugcswpwpd` orElse).
- `LAST_MODIFIED`: comparator `favorite desc`, then `-lastModified` desc. No name/id tie-break (`rdlpmogbrpgzma#pdtascpqsxosir`).
- `ALPHABETICAL`: comparator `favorite desc`, then display name. No id tie-break.
- `CUSTOM`: no comparator; the list keeps `panelIndex` order and drag rewrites `panelIndex`.
- Sort button click: left = next enum, right = previous enum, then the list is rebuilt (`rdlpmogbrpgzma` ctor branch on `azfrhlikwnhgib`).

### Chips [LOCAL]

- Chip set: `all` plus `ksgosktpkefgzu.gxtdosimowehvj()` -> `new, hud, server, mechanic, dev` (`none` is excluded). Each chip is 14 high, width `text+16`, radius 4, 4 px gaps, rendered with letter spacing.
- Single-select: clicking clears every chip and activates one; `all` clears the category filter. Chips filter by the mod's category list (`yjyxzioyjhaefa#hlpyvugevkduzg`).
- Active fill `0x60A2A2A2`, inactive `0x20A2A2A2`; hover only brightens text.

### Favourites [LOCAL]

- Star is a separate 11x11 widget at the card's top-left; it appears when hovered or already favourited (`tjguwrzbgfhxzt#wfvqqugcswpwpd`).
- Click toggles `dkglwlxbrjglnf#haalznsyfdpshm(!nqzfcyjaqmomde())`.
- Persisted per mod as `"favorite": true` (only when true) next to `seen` and `lastModified` (`dkglwlxbrjglnf#djjzrttvgwvcss`, `#load`). There is no favourites filter chip in this build; favourites only pin at the top of `LAST_MODIFIED` and `ALPHABETICAL`.

---

## 5. Data flow

### Option objects [LOCAL]

- `muykmylajrcgzz.gzexorphvgcbmi<T>` holds id, default, current value, a `Codec`, children and consumers. `#update(T)` sets and notifies; `#pypxhcyhnmsifl` registers a consumer without firing; `#ekphxddupqrpzt` registers and fires immediately.
- `rryjgwqvmdohei#mgqoxmzdjoptoj` attaches a change listener to every option after children init; keybind options additionally get press/release consumers.
- Each option has a JSON form: `#djjzrttvgwvcss(JsonObject)` writes, `#load(JsonObject)` reads; defaults are skipped by the per-mod metadata writers where noted in doc 21.

### mods.json and per-mod files [LOCAL]

- Aggregate path: `<settings>/<activeProfile>/mods.json` (`ymcojylhbgyccw#file`, `#hwpdpvggmueads`). The live file is a map `MOD_ID -> {enabled, options, x, y, position, seen, lastModified, panelIndex, ...}` with 98 entries in Default.
- Per-mod path: `<settings>/<activeProfile>/mods/<MOD_ID>.json` (`rlgophwzdyzdhy#zmtbiufdhiuetx` builds `mods/<id>.json`).
- Load: aggregate `mods.json` is read first (`ymcojylhbgyccw#qwrenxwjzhfwvj`), then per-mod files are compared by `lastModified`; a newer per-mod file wins and older aggregate entries are imported/merged (`rlgophwzdyzdhy#zmtbiufdhiuetx`). A corrupt file is copied to `<name>.corrupt` before recovery (`#wmktfrqgibbfrd`).
- Change: `option.update` -> module listener -> `rlgophwzdyzdhy#awzxnbyyaalwxu`. If a save is already running, `bgwtmmgqxuevzz` is set and the save is collapsed into one follow-up; otherwise it runs synchronously.
- Per-mod save: `jxiwshadsbitmp#xqfnwcknyadgkk(false)` re-reads the target, merges (`#tquqiuobeuedkt` -> `#djjzrttvgwvcss`), serialises, writes. Aggregate save: `ymcojylhbgyccw#cpacjryfywgmyb` on menu close and profile switch.
- **No time debounce.** The only coalescing is "one save in flight": `scnlhjuseublhy` increments `yhqmkfjubniqsc`; in the `finally`, when it hits 0 and `bgwtmmgqxuevzz` is set, one save is issued (`rlgophwzdyzdhy#scnlhjuseublhy`, `#awzxnbyyaalwxu`). [LOCAL]
- Atomic write: `iyheoklbmdnukn#fuxoqnvewcjdst` compares existing bytes, creates `<name>.tmp` in the same directory, writes, then `Files.move(..., ATOMIC_MOVE)`; on `AtomicMoveNotSupportedException` it retries with `REPLACE_EXISTING`, with a retry loop. `#xqcmsdytitocqx` takes an OS file lock on `.settings.lock` (FileChannel.lock) around the write.
- Version header: `version: 44`, `coreVersion: 4` written by `slibzgqdetljpd`; `#hemirtpjontkti` migrates older objects on load.

### Profile switching [LOCAL]

`wqplyigusdcloy#izzkxeudczofbr(newProfile)`:
1. Close the mod menu and the settings screen (`kvmcavphcxdgtk`, `noskzayixfchmi`).
2. Flush `mods.json` (`ymcojylhbgyccw#cpacjryfywgmyb`) and every option manager (`eqmtygwjnmswyu#save`).
3. `dsplnkhucshlpu.deferKeyBindUpdates()`.
4. Reload the new profile's files and re-init the UI.
5. Re-run the deferred keybind conflict refresh.

Create = clone the active profile directory then switch to it immediately (`#kehuirftdomfkc`); cap is 8 (`vcgpckbrrqrisb` constant `cpoayrsjlkyzjl = 8`). Delete removes the directory (`#infmyetfabzxkl`) but the UI path defers it to the next world load (doc 35). The index is `profile_manager.json` as an array of `{name, displayName, default, active, iconName, server, shareCode, shareHash}`.

### Apollo `ConfigurableSettings` [LOCAL]

- Proto fields: `targetCase` oneof `lunar_client_mod | apollo_module`, `enable`, `properties: map<string, Value>` (`ConfigurableSettings` javap).
- `ModSettingModuleImpl#handleConfiguration` unpacks `OverrideConfigurableSettingsMessage` (or a single `ConfigurableSettings`) and iterates. It processes only entries where `hasApolloModule()` is true **and** `getApolloModule().equals(this.getId())`; everything else is skipped.
- For a match it calls `#updateOptions(player, properties, true)`: look the key up in `StatusOptionsImpl#getRegistry`, unwrap the protobuf `Value` with `NetworkOptions#unwrapValue(value, option.getType())`, then `StatusOptionsImpl#set(player, option, value)`.
- `StatusOptionsImpl#set` writes the per-player map `playerOptions` and posts `ApolloUpdateModOptionEvent`; it does **not** call `gzexorphvgcbmi#update` and does not touch `mods.json`.
- The mod menu's card/pill reads a separate per-option override object `eifocywhylrcuy` (methods `qyncmdfmofvrxx`, `geqdcgegeipbpi`, `wudapzxefmzvad`, `vijhamzdhmrmtt`; enum `hkrwqtbzjxmabj` = `SERVER, CLIENT_INTERNAL, CLIENT_REMOTE, CLIENT_CRITERIA, CLIENT_OVERRIDE`), registered as option metadata by `xbypqowvbvnpmq` (`tdparxqcjgbkoi.ucufjlrlmejnzb` -> `new ctyababllapovw(...)`).
- Consequence: the "Apollo properties become ordinary option values and persist" statement in doc 21 §4 is **not supported** for the `lunar_client_mod` target in this build. [INFERRED] from the absence of any `getLunarClientMod()` consumer outside the proto classes and from `StatusOptionsImpl#set` writing only its own registry.

---

## 6. Comparison: our `OjbsScreen` vs Lunar's menu

Ours is `java/ojbs-helper/src/OjbsScreen.java` (492x303, header tabs, left rail, detail pane, option rows, 3 sort modes, keybind capture). Lunar is the classes above.

| Capability | Lunar | OjbsScreen | Highest-value gap |
|---|---|---|---|
| Tabs | mods / settings / waypoints / staff | HUD / Mods / Cosmetics / Emotes / Apollo / Settings | Lunar routes waypoints to the WebOSR navigator; ours keeps everything in one Java screen |
| Mod list shape | 3-column 115x112 cards, or 115x22 compact rows | Single-column 20 px rows | **Card grid + compact mode**; scan density is the visible difference |
| Reorder | Drag card, live reorder, 350 ms settle, writes `panelIndex` | No card drag | **Drag-to-reorder with persisted order** |
| Search scope | Prefix-per-token over mod name/id + option names (setting-gated) | Multi-word prefix over name/id/option keys (spec) | Option-name search toggle and exact token list |
| Search timing | Immediate, per layout pass | Immediate per frame | No gap; both have no debounce |
| Sort | 3 modes, favourites pin in 2 of them, enum cycles on click | 3 modes, no favourites pin | **Favourites as a persisted sort key** |
| Favourites | Star on card, `favorite` in per-mod JSON | None | Same as above |
| Filter chips | all + new/hud/server/mechanic/dev | All/On/Off/Has settings | **Category chips** driven by the category enum |
| Boolean | 30x10 animated pill, 100 ms, on green / off red | 12x6 track + 4x4 knob | **Toggle geometry/animation** and on/off semantics |
| Slider | Multi-value sliders, Shift precision, notches, 500/250 ms smoothing, editable value | Single-value track, drag | **Multi-value + precision + text entry** |
| Enum | Left/right arrows with wraparound + reset | Row widget | Arrow cycling and reset affordance |
| Colour | Full HSV popover: SV square 114x60, hue/alpha, hex, 12+12 swatches | No colour widget | **Colour picker** (267 string/colour options in the catalogue, doc 13) |
| Keybind | Multi-modifier capture, F-key modifiers, mouse 2..5, clash chip red, reset | Capture chip exists | Modifier capture + clash presentation |
| Text | Full field with selection/clipboard/caret | No generic text option | Text option widget |
| List | Left/right carousel | No list option | List option widget |
| Option layout | 2-column for "half" options, 15 px indent, per-option reset, per-option search | Single column 24 px rows | **Density + per-option reset/search** |
| Profile rail | 105 px rail, 16 px rows, pencil editor, New/Import/Share, cap 8, clone-on-create | Header profile text only | **Profile rail with create/switch/import** |
| Persistence | Per-mod files + aggregate `mods.json`, save-on-change, coalesced, locked atomic writes | Rust-owned debounced config (250 ms per spec) | **Save-on-change coalescing + file lock + per-mod mirror** |
| Apollo | Override chip on card (server/client/locked) + Apollo module options | Apollo tab read-only | **Override state on the mod card** |
| Tooltips | 150 px wrap, 4 px radius, 12_LIGHT, 8 px line pitch | Text hints only | Shared tooltip primitive |

Ten highest-value gaps, in build order:

1. Card grid with compact-mode toggle and drag reorder (`rdlpmogbrpgzma`).
2. Persisted favourites as a sort key (`dkglwlxbrjglnf`, `tjguwrzbgfhxzt`).
3. Category chips from the category enum (`ksgosktpkefgzu`, `ewasxipcfriehq`).
4. 2-column option layout with 15 px indent and per-option reset/search (`ipmwnevqkatseb`).
5. Multi-value slider with Shift precision, notches, smoothing and editable value (`vliztcnosjptts`, `femfzvwhzexprq`).
6. Colour picker (HSV square, hue/alpha, hex, swatches) (`kqtzwpaftqaocc`).
7. Multi-modifier keybind capture with F-key modifiers and clash chip (`mlhrzoylcrlewc`).
8. Profile rail with create-by-clone, switch, import/share, cap 8 (`fjhwqdwpadgqzi`, `wqplyigusdcloy`).
9. Save-on-change with one-in-flight coalescing, file lock and atomic tmp+move (`rlgophwzdyzdhy`, `iyheoklbmdnukn`).
10. Apollo override state surfaced on the mod card (`eifocywhylrcuy`, `vpidbdmgavccip`).

---

## 7. Evidence index and limits

Verified locally in this pass: `sexwudjluyhhpl#init`; `fjhwqdwpadgqzi#pdtascpqsxosir`, `#wfvqqugcswpwpd`, ctor; `rdlpmogbrpgzma#pdtascpqsxosir`, `#wfvqqugcswpwpd`, `#civhephjkkjtdy`, `#jlxxjdghzgfjgz`, `#ukoviwiuonfwle`, `#crytvdwfokeqyw`; `liydtmnolcswvu#wfvqqugcswpwpd`; `kbrjqhhtkeqlvm#wfvqqugcswpwpd`; `vpidbdmgavccip#wfvqqugcswpwpd`; `lmsagvaapngybn#wfvqqugcswpwpd`, `#nhhppmtunsmlxl`; `vliztcnosjptts#wfvqqugcswpwpd`, `#update`, `#ynbshvdcdorlve`, `#aoipezkxbppkll`; `femfzvwhzexprq#wfvqqugcswpwpd`, `#cnkgagxhesdift`; `izfesurphgnqwq#cnkgagxhesdift`; `cgzlzntgbawazr#wfvqqugcswpwpd`; `kqtzwpaftqaocc#wfvqqugcswpwpd`, `#rcfbbobohkiycl`, `#cnkgagxhesdift`, `#getHeight`; `mlhrzoylcrlewc#fvvafqncuuyyza`, `#update`; `xbahabuzivdswj#tifjsyappqvovo`, `#dbjpawbgdtjril`; `trhrefvqmkaxdo#wfvqqugcswpwpd`; `ipmwnevqkatseb#pdtascpqsxosir`, `#dqanohagpnzwri`; `gylxqrnwptrvra#pdtascpqsxosir`; `zmsrknsxwciqws#pdtascpqsxosir`; `cbpislvyaiqrss#aoipezkxbppkll`, `#foxmpqetxkwnwh`, `#jfxcotaauqpqzo`; `ymcojylhbgyccw#file`, `#hwpdpvggmueads`, `#qwrenxwjzhfwvj`; `rlgophwzdyzdhy#awzxnbyyaalwxu`, `#tathgwdyvfnwtl`, `#zmtbiufdhiuetx`, `#scnlhjuseublhy`; `jxiwshadsbitmp#xqfnwcknyadgkk`, `#tquqiuobeuedkt`, `#cpacjryfywgmyb`; `iyheoklbmdnukn#fuxoqnvewcjdst`, `#xqcmsdytitocqx`; `wqplyigusdcloy#izzkxeudczofbr`, `#kehuirftdomfkc`, `#infmyetfabzxkl`; `dkglwlxbrjglnf#load`, `#djjzrttvgwvcss`; `ModSettingModuleImpl#handleConfiguration`, `#updateOptions`; `StatusOptionsImpl#set`; `ConfigurableSettings` fields.

Limits:

- Runtime pixels were not captured; every size is the literal constant/CSS-equivalent in bytecode. [INFERRED] for how values compose at a given GUI scale.
- Some font-registry getters (`ardnxrgazptdcy`, `zfchjqxzejdsrf`, `aexvkdcovcqqtk`) resolve to names I did not read; only the ids passed literally are named.
- `panelIndex` collision/stack resolution in the HUD panel (`klerfwlvbtglqg`) was not re-read here; doc 21 covers the HUD side.
- Apollo `lunar_client_mod` handling was searched across all 19,499 classes: only the proto classes reference `getLunarClientMod()`. [LOCAL] absence, so the negative in §5 is strong but is still an absence argument.
