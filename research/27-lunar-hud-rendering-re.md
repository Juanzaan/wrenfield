# 27 - Lunar HUD rendering and HUD editor RE (1.8.9)

Read-only research. Sources: extracted Lunar 1.8.9 classes at `%TEMP%\lunar-re`
(19,499 obfuscated classes), fresh Vineflower output of the HUD/editor/options
packages, `Default/mods.json` on this machine, and the earlier desk notes
(`research/21`, `research/12`, `research/16`). No repo code was touched.
Tag legend: **[LOCAL]** = read from the Lunar jar or a local file, **[INFERRED]** =
deduced from bytecode/usage, not directly observed. Obfuscated names are quoted as-is.

Notation used below: `class#method`.

---

## 0. Class map (HUD render side)

All paths under `com.moonsworth.lunar.client` unless noted. `[LOCAL]`

| Obf name | Role | Evidence |
|---|---|---|
| `szqtukmelnhzeu.bxnpicdzzudabz.fffhzjqphggrtu` | HUD element base (anchor, x/y, scale option, roundedCorners, static 2D render hook) | decompiled; `#weuzcolpbkacmn`, `#jklzfigwwdloko`, `#getScale` |
| `...bxnpicdzzudabz.qmxysybkamgmac` | HUD element interface (`medjksdegoufvr`, `getScale`, anchors, `aqtevgddgubbdr`) | decompiled |
| `...bxnpicdzzudabz.pvwphlfjzuztll` | 10-value anchor enum + origin/pivot maths | decompiled |
| `...bxnpicdzzudabz.zrdnggrxntpeoa<T>` | Typed text HUD renderer: background, border, text rows, options (`background`, `brackets`, `textShadow`, colours) | decompiled |
| `...bxnpicdzzudabz.ervtdafitiwape` | Panel occlusion/clipping engine used by background+border drawing | decompiled |
| `...bxnpicdzzudabz.ijesvhwlvbtksz` | Tracks which elements declared chroma this frame | decompiled |
| `...nfqkzzifmvsonp.hfxzeslmarxmyn` | HUD content interface (`getWidth/Height/Scale`, `nhqgtclquvcaud` = corner radius) | decompiled |
| `...nfqkzzifmvsonp.ejoyfeojgbrsmp.*` | Concrete HUD mods; `lihnjxamuuxrmj` = COORDINATES | decompiled; `getId() == "COORDINATES"` |
| `...util.jgdsjojdjbyvao.clbimfktwznkot` | Colour + text + panel/border drawing defaults (`czasxetncmkyzp`, `fadmuljlnppxqy`, `lelzjeaxltsbhx`) | decompiled |
| `...util.jgdsjojdjbyvao.jmqecxowhxomfl`, `.ttktctenkhtgwn` | Chroma-aware colour interface (`grqklzkxzhcibq(xy)`, HSB getters) and chroma type enum `WAVE`/`SHIFT` | decompiled |
| `...util.guqxwzteavxnzn` | 2D primitives: rounded fill, rounded border, gradients, outlines | decompiled |
| `muykmylajrcgzz.tywpacxvzklnav` | Colour option: ARGB value + chroma flag + speed + type | decompiled |
| `joimgashflihrd.mmkmjqqvegewvv` | Multi-line HUD panel layout (6 px pad, 3 px text inset) | decompiled |
| `bhpewoijxhvutg.qzccivjzzflgzg.hblryuzrcuopez.ifirnvugklvfem` | HUD editor widget: hit test, selection, drag, snap, undo | decompiled |
| `...hblryuzrcuopez.{hrcmlocdngdbol.caelilrkygjgvv, bxqmrbymfyrtov.tpsrxsarvphqvy, bxqmrbymfyrtov.nwzrpnlopcbeqi}` | Editor model: wrapper interface, wrapper impl (delegates to `qmxysybkamgmac`), element list | decompiled |
| `...hblryuzrcuopez.{bxqmrbymfyrtov.cskjxxxizavugn, mcdtemauvkmiia.yqirvmlhnjicmk}` | Editor command sink (save/settings/disable) and scale-handle state (pivot, drag delta) | decompiled |
| `...hblryuzrcuopez.dykyhzwcbyeqzz` | MovementUI screen hosting the editor | decompiled; `kyutmjznbhychp() -> HUD_EDITOR` |
| `fezrnkshcocqyz.ptqluowbnpxkso.ymcojylhbgyccw` | Mod manager / `mods.json` owner | decompiled; `hwpdpvggmueads() -> "mods.json"` |
| `...vahllbxkllsmdw.rdlpmogbrpgzma` | Mod-list grid; assigns `panelIndex` to grid cells | decompiled |
| `...vahllbxkllsmdw.feomieedcqcsmp` | `panelIndex` de-duplication and dense renumber | decompiled |

---

## 1. HUD element rendering chain

**Registration.** A HUD module implements `qcrqzatktkaicr` and pushes its `HudElement`
into the global HUD registry in the constructor (`research/21` §2, `fxtouiynnapyit` ctor;
`fffhzjqphggrtu#rpxdrddcafnprl` iterates that registry). `[LOCAL]`

**One draw hook for every element.** `fffhzjqphggrtu.<clinit>` subscribes two static
handlers on the global bus: `getssrglmerver` (the post 2D screen render event) and its
nested `zpqewlibzfbwdw` -> `fffhzjqphggrtu::kgbmejgwxxfzyq`. `[LOCAL]`
`kgbmejgwxxfzyq` gates on: debug screen override (`upqlpsvergfion`), "vanilla only"
server gate, mod-menu-open state (`gzrudelwuqtocl`), then calls
`weuzcolpbkacmn(element, event, isPost)`. `[LOCAL]`

**Per-element transform** (`fffhzjqphggrtu#weuzcolpbkacmn`): `[LOCAL]`

```
gui.push()
scale = element.getScale()
gui.scale(scale, scale, 1.0)
mouse = event.mouseRect()                       // current scaled viewport
element.jklzfigwwdloko(mouse)                  // cache screen x/y from anchor
ervtdafitiwape.gzevfshyczmaxf(element, x*scale, y*scale, width*scale, ...)
ijesvhwlvbtksz.begin()
element.medjksdegoufvr(event, cachedX, cachedY, isPost)
// finally:
ervtdafitiwape.tewufobrvkprfa(); ijesvhwlvbtksz.aemptqmiqviwpk(element)
gui.pop()
```

So the whole element, including its text, is matrix-scaled around the GUI origin (0,0);
position is computed in unscaled GUI units and multiplied by scale at draw time.
`getScale()` = scale option / GUI scale factor, or `1/guiScale` when the
`useMinecraftGUIScale` option is on (`fffhzjqphggrtu#getScale`,
`qmxysybkamgmac#pwwssgftudfrrk`, `dvrqlycmoiurbq#getScale`/`#gutqvdtfsijoux`). `[LOCAL]`

**Screen position** (`fffhzjqphggrtu#ojndarfwxeirsw` / `#xvfsgrmhmpbrvy`): `[LOCAL]`

```
anchorOriginX(anchor, mouseW/scale, width) + x/scale
anchorOriginY(anchor, mouseH/scale, height) + y/scale
```

`jklzfigwwdloko` stores those into `zuslrggqfwhrml/jdeabzdbkagfrb`, floored when
`integerSnapping` is on, else rounded to the GUI pixel (`#aeaskhmmgwjkjv`). `[LOCAL]`

**Element body** (`zrdnggrxntpeoa#medjksdegoufvr`): `[LOCAL]`

1. Pull the element's text (`prjtjijvwboibk`), measure max line width and total line height.
2. Width/height = content + 8 px when `background` is on (4 px each side), else content
   (`#lleziywcicyqgt`, `#byqvyzvlcujzfd`). An 8 px pad constant `napnpbltqrweox = 8.0F`
   and 16 px icon constant `dvqykvbsahkwgw = 16.0F` sit at class level. `[LOCAL]`
3. If background: `backgroundColorOption.czasxetncmkyzp(gui, this, x, y, w, h)`.
4. If border: `borderColorOption.fadmuljlnppxqy(gui, this, x, y, w, h, thickness)`.
5. Per line: `zamnltekyktusu` -> the typed renderer (`tczlhmgjmcaljy`), with text x per
   alignment: LEFT `x+4`, CENTER `x + w/2 - textW/2`, RIGHT `x + w - 4 - textW`
   (the 4 px inset only when background is on, `#gduiknfezfdzci`). Single-line baseline
   is `y + h/1.88F - lineH/2 + 0.5F` (`/1.88`, not `/2`). `[LOCAL]`

**Panel/background primitive** (`clbimfktwznkot#czasxetncmkyzp`): asks
`ervtdafitiwape.acpbkmmvjuxyzd(element, w, h, colour)` for the visible sub-rectangles
(occlusion against every other HUD element and the screen edges, 200 ms cache,
50 ms sample window, `ervtdafitiwape` fields), then calls
`guqxwzteavxnzn.ltyvxytqqtzvaz(gui, x, y, w, h, cornerRadius, colour, clipTop, clipBottom,
clipLeft, clipRight)`. The border path is the same with `xnktffnoeosaid` and a thickness.
`[LOCAL]`

`ltyvxytqqtzvaz` fills the rect and, where a corner is not clipped, replaces the square
corner with a quarter disc built from `cornerRadius` line segments (`#dkqshrhgnsbxeq`,
`#sgyjnctrpfeewl`). Radius is shrunk when the element is too small (`#sbhnshmszcvkzy`).
`[LOCAL]`

**Text primitive** (`clbimfktwznkot#lelzjeaxltsbhx`): font is
`gfowfcpasbomxa.font()` (Minecraft's font), shadow is the per-element `textShadow`
option. Colour is `nfbzxywytdowxd.omctotdwnnhozj(colour, 4)` - text alpha is clamped to
a minimum of 4 so fully transparent text never disappears silently. When the colour has
chroma enabled (`#xybcshutlzkcos`), the string is drawn one character at a time and each
char gets `grqklzkxzhcibq(x + y)` (see §4). Two-colour text (brackets) goes through
`#ialrmsnsulksru`. `[LOCAL]`

**Multi-line panel helper** (`mmkmjqqvegewvv#hsinssrvwaeypk`): starts at 6x6 padding,
width = max(6 + line width), height = 6 + sum(line heights); draws background with
`czasxetncmkyzp`, border with `fadmuljlnppxqy`, then lays lines at `x+3, y+3` with
`alignment` (LEFT/CENTER/RIGHT) and advances by each line's height. `[LOCAL]`

**Concrete example - COORDINATES** (`ejoyfeojgbrsmp.lihnjxamuuxrmj`): the element is an
inner class `orihotrmwehchv extends fffhzjqphggrtu` constructed `(0,0,TOP_LEFT)`; it
computes X/Y/Z/biome/direction strings, draws `qisdlfvyabltpq.czasxetncmkyzp(gui, this,
x, y, getWidth(), getHeight())` and the border when enabled, translates by `(x,y)`,
draws each coloured segment via the colour option's `lelzjeaxltsbhx`, then translates
back. The child lines are `oibqowmelvhfov.enenjvioucussm extends zrdnggrxntpeoa`. `[LOCAL]`

---

## 2. Geometry constants

All **[LOCAL]** from the decompiled classes named in the Evidence column.

| Constant | Value | Evidence |
|---|---|---|
| Screen-edge padding `PAD` | `2.0f` | `pvwphlfjzuztll.PAD` |
| Bottom-centre reach | `30.0f` either side of hotbar centre | `pvwphlfjzuztll.BOTTOM_CENTER_REACH` |
| Anchor origin X | `LEFT -> 2`; `CENTER -> W/2 - w/2`; `RIGHT -> W - w - 2`; `BOTTOM_CENTER_L -> W/2 - w + 30`; `BOTTOM_CENTER_R -> W/2 - 30` | `pvwphlfjzuztll#anchorOriginX` |
| Anchor origin Y | `TOP -> 2`; `MIDDLE -> H/2 - h/2`; `BOTTOM -> H - h - 2` | `pvwphlfjzuztll#anchorOriginY` |
| Scale pivot X/Y | `origin - edgeRate*scale`; edgeRate `2` left/top, `-extent/2` centre, `-extent-2` right/bottom, `30-extent`/`-30` bottom-centre pair | `pvwphlfjzuztll#scalePivotX/Y`, `#edgeRateX/Y` |
| HUD corner radius | `4.0f` when `roundedCorners`, else `0` | `fffhzjqphggrtu#nhqgtclquvcaud` (`buflxrwbahuufm = 4.0F`) |
| Element scale | default `1.0`, range `0.25..5.0` | `qmxysybkamgmac#fmkyoxgrwpzycx`/`#wllewzyfqbfidx`, `fffhzjqphggrtu` scale option |
| Panel background (default) | `0x6F000000` (alpha 111) | `zrdnggrxntpeoa` `backgroundColor` default `1862270976` |
| Panel border (default) | `0x9F000000` (alpha 159) | `zrdnggrxntpeoa` `borderColor` default `-1627389952` |
| Border thickness | default `0.5`, range `0.5..3.0` | `zrdnggrxntpeoa` `borderThickness` |
| Text colour | `0xFFFFFFFF` | `zrdnggrxntpeoa` `textColor` default `-1` |
| Bracket colour | `0xFFFFFFFF` | `zrdnggrxntpeoa` `bracketColor` |
| `textShadow` default | `true` | `zrdnggrxntpeoa` `textShadow` option |
| `background` default | `true` | `zrdnggrxntpeoa#etvrjvducywtse` |
| Editor handle | `8x8`, hit box `8+2` px, hit padding `8.0f` | `ifirnvugklvfem#qzbjnrdyqowzlg`, `#hnvmqcsayzoqgi`; `syhwbonuodnehj = 8.0F` |
| Snap threshold (screen centre) | `5.0f` | `ifirnvugklvfem#yvkmoohfemxych` |
| Snap threshold (element edge) | `2.0f` | same, `var19 >= -2.0F && var19 <= 2.0F` |
| Drag threshold | `3.0f` | `ifirnvugklvfem#gveybclacwdymy` |
| On-screen clamp | `2.0f` padding | `ifirnvugklvfem#tzotrcnkzlbgzo` |
| Undo history cap | `50` | `ifirnvugklvfem#update` (`size() > 50`) |
| Double-click window (RMB reset) | `250 ms` | `ifirnvugklvfem#refvwliyviyygg` |
| Mod grid columns / scale step | `3` (`panelIndex = row*3 + col`) / `0.01` | `rdlpmogbrpgzma#pdtascpqsxosir`; `ifirnvugklvfem#update` |

**Anchor cross-check with `research/21` §3:** the 10 anchor ids, `PAD = 2.0`,
`BOTTOM_CENTER_REACH = 30.0`, the `x/scale` offset rule and the pivot formulas all match
exactly (`pvwphlfjzuztll`, `fffhzjqphggrtu`). One correction: 21 says `panelIndex` orders
elements "stacked in one panel"; the only reader found drives the **mod-list grid order**
(`rdlpmogbrpgzma`), not the HUD draw order. Draw-order use is **[INFERRED]** at best.

**Editor colours** (`ifirnvugklvfem`, `[LOCAL]`):

| Use | ARGB |
|---|---|
| Element outline, unselected hover | `0x20FFFFFF` |
| Element outline, hovered | `0x80FFFFFF` |
| Element outline, selected/dragging | `0x507FFFD4` |
| Inner outline | `0x80000000` |
| Snap guide line | `0xFFD93CFF` (from `new Color(-2540289, true)`) |
| Scale handle | `0xFF7FFFD4` |
| Handle icon (gear), normal/hover | `0x80FFFFFF` / `0xFFFFFFFF` |
| Handle icon (hide X), normal/hover | `0x80FF3333` / `0xFFFF3333` |
| Shortcut panel background | `0x80000000` |
| Shortcut key chip | `0xFF000000` text on `0xFFFFFFFF` chip |

---

## 3. The HUD editor

**Host and list.** `dykyhzwcbyeqzz extends zgwgfzqpddrsea` is the MovementUI screen
(`kyutmjznbhychp() -> HUD_EDITOR`); it owns `ifirnvugklvfem`, a `tdpauruvfvpdet` canvas,
three footer buttons (mods / cosmetics / emotes) and a report-a-bug button.
`nwzrpnlopcbeqi#hrkwungyvlkwtq` enumerates every enabled module that publishes a
`qmxysybkamgmac` with non-zero size, including children of `rigkhzgayypqgv`. `[LOCAL]`

**Selection.** Every frame `ifirnvugklvfem#teypbkfwkoocug` hit-tests all elements in
list order; the last hit wins (`bpsokicpcqsnqc`). A click on the body: if not already
selected, clear (unless Ctrl), add, capture the per-element drag offset
(`nvxzojkoidafst`); Ctrl+click toggles. Dragging from empty space starts a marquee
(`ztzdoejvpduvfh` = intersecting elements) which becomes the selection on release. `[LOCAL]`

**Drag.** `#refvwliyviyygg` commits: past a `3.0f` threshold all selected elements get
the same delta; each is clamped so its scaled box stays at least 2 px on screen
(`#vxacinkdevuzta`, `#tzotrcnkzlbgzo`). Multi-select drag routes through the same clamp
(`#gynkuvhdhkxikv`); `hgrtiwarnkkdff(x, y)` writes x/y back to the HUD element. `[LOCAL]`

**Snap.** While dragging, the element's left/right/centre and top/bottom/centre are
compared to the screen centre lines (5 px) and to every other element's edges (2 px).
On a match the delta is corrected and a guide line is drawn (`#opnwgmyvprqpur` vertical,
`#cdmcfjjdugdpnb` horizontal) in the magenta guide colour. `[LOCAL]`

**Handles.** Top-right of the hovered element: an 8x8 gear (opens the element's existing
mod-settings screen) and an 8x8 X (hide/disable, one undo step). The anchor corner is
computed from the anchor's alignment and available space (`#kipbpnfoeialww`,
`#mmsbcuagplqkwf`, `#daiariqmautvfy`). `[LOCAL]`

**Resize (scale) handle.** `yqirvmlhnjicmk` stores the element, the corner and the handle
geometry: pivot from `qmxysybkamgmac#owqcrpgucxtilm`/`#zjvsndlufsnvmx`, delta
`(corner - pivot)/scale` zeroed below `0.5` (`wzmdezptxhgtil#qnpdzuxhznxhpm`). While
grabbed, `#update` computes `scale = round(mouseFactor*100)/100`, clamps to the element's
min/max (`irglvjzbjdykuw`/`byfailwvrvccrf`, default `0.25/5.0`) and calls
`qydeclsdmjulck(id)` to record a history step. `[LOCAL]`

**Options panel.** There is no bespoke options panel inside the editor: the gear handle
calls `odepvvyqsmwtnv#yrjyjvbmqmwfkx` -> `jfwkojafvwsxtu#gmtpcatsyxjogf(element, parent)`,
the same mod-settings screen the mod menu uses. `[LOCAL]` (Research 12's
`FeatureSettingsWidget` is the mod menu side.)

**Undo/redo.** History entries are immutable snapshots
`xnhlljskrleusf(id, anchor, scale, x, y, enabled, stepId=System.currentTimeMillis())`;
a group is every entry sharing a `stepId`. `Ctrl+Z` pops one group into redo and restores
it, `Ctrl+Y` replays it, `Ctrl+X` disables the selection as one group. History is capped
at 50; a new edit clears redo. Arrow nudges coalesce while the key is held
(`karvbtssmjmpee`) and repeat accelerates after 10 frames, doubling after 20. `[LOCAL]`

**Save path.** The command sink `cskjxxxizavugn#vcccclqlwepspp` calls
`ymcojylhbgyccw#cpacjryfywgmyb()` -> `jxiwshadsbitmp#xqfnwcknyadgkk(false)`, which merges
the on-disk `mods.json` (unless told to overwrite), serialises every module and writes it
via `iyheoklbmdnukn#pmwmeoaffiwhhx` - temp file in the same dir, then
`Files.move(..., REPLACE_EXISTING, ATOMIC_MOVE)` with a non-atomic fallback. So Lunar
saves synchronously at each editor commit, not on a debounce. `[LOCAL]`

**Real values on this machine** (`Default/mods.json`): `FPS {scale:1.05, textShadow:false,
background:false, x:-0.099999905, y:27.9, position:topLeft, panelIndex:1}`,
`CPS {scale:1.09, x:51.679993, y:27.82, panelIndex:2}`,
`POTION_EFFECTS {scale:0.78, background:false, textShadow:false, panelIndex:15}`,
`ARMORSTATUS {x:0.5, position:bottomRight, panelIndex:10}`,
`KEYSTROKES {panelIndex:11, children with x:19.0/28.5/38.0, y:1.0..3.0, position:topLeft}`. `[LOCAL]`

---

## 4. Colour and chroma system

**Representation.** Everything is a signed 32-bit ARGB int (`0xAARRGGBB`), matching
Lunar's JSON `value` fields. Packing is `(a<<24)|(r<<16)|(g<<8)|b`
(`nfbzxywytdowxd#fgurjeibdpkgmv`); helpers extract each byte, set/scale/minimum alpha,
blend, and lerp in RGBA (`#zknogaqotrzffa`, `#qoldlubizeoewz`, `#eqojhwkjaejqay`,
`#omctotdwnnhozj`, `#fikcqcomniwmpq`, `#qqvjtgfgowmhre`). Hex parsing accepts
`#RRGGBB`, `#AARRGGBB`, `0x...` (`#fohspvvzcyitqy`). `[LOCAL]`

**Colour option** (`tywpacxvzklnav`): value int + `chroma` bool + `chromaSpeed` int
(default 40, range 1..100) + `chromaType` enum (default `WAVE`). JSON accepts
`{"value": <int>}`, `{"chroma": {...}}`, `{"hex": "..."}`, `{"hue","saturation",
"brightness","opacity"}` (`#alstziixbwayae`). The mod-option view (`gooqiacbyqpsrm#provide`)
emits `"value": "#RRGGBBAA"` (byte-rotated `<<8 | >>>24`), plus `hex`, `hue`,
`saturation`, `brightness`, `alpha`. If the colour does not "allow alpha", the alpha
byte is forced to `255` on get and set (`#kocekqpmkibxxr`, `#ewzfgwfbcgybmt`). `[LOCAL]`

**Chroma evaluation** (`tywpacxvzklnav#ethuxiukrobofk(position)` + `ttktctenkhtgwn`):

```
if !chroma: return base colour
p = (scaledWidth + scaledHeight) - position      // hue flows from bottom-right
speedFactor f = (100.1 - chromaSpeed) / 100.0
WAVE : hue = ((nanoTime + p * 2.0e7 * f) / (1.0e10 * f)) mod 1
SHIFT: hue = (nanoTime / (1.0e10 * f)) mod 1
argb = alpha << 24 | HSBtoRGB(hue, saturation(base), brightness(base)) & 0xFFFFFF
```

At the default speed 40 one full hue cycle is `1e10 * 0.601 ns = 6.01 s`; each unit of
position advances the hue by `0.002` of a cycle (`0.72 deg`). `WAVE` offsets by position,
`SHIFT` does not. Chroma is declared per frame through `ijesvhwlvbtksz#skyqchdgvuierf`.
Text passes `x + y` as the position (`clbimfktwznkot#lelzjeaxltsbhx`), so the hue runs
diagonally across a string; the base alpha is preserved (`#dckjiarwhplldt`). `[LOCAL]`

**Opacity.** Alpha lives only in the int's high byte: panel alpha `colour >>> 24 == 0`
means "transparent, use the unclipped path" (`ervtdafitiwape`), and text is clamped to a
minimum alpha of 4. Background/border default to `0x6F`/`0x9F` alpha. The contrast
luminance test is `r*77 + g*150 + b*29 >> 8 < 96` (`ervtdafitiwape#qxxmgyjaxnqnoh`). `[LOCAL]`

---

## 5. Match-it list (Lunar -> our HUD)

Mapped to `crates/ojbs-hud/src/hud.rs`, `crates/ojbs-hud/src/editor.rs`,
`java/ojbs-helper/src/OjbsHelper.java`.

| # | Lunar behaviour (evidence) | Ours today (observed) | Change to match |
|---|---|---|---|
| 1 | Corner radius is exactly `4.0` when `roundedCorners`, else `0` (`fffhzjqphggrtu#nhqgtclquvcaud`) | Fixed `6.0*s`/`7.0*s` on most panels (`hud.rs` draw_watermark, draw_status_panel) | Draw panels with `4.0 * s` when the module's `roundedCorners` option is true, square otherwise; add the option to the module option surface. |
| 2 | Panel/border defaults `0x6F000000` / `0x9F000000`, thickness `0.5` (`zrdnggrxntpeoa`) | Theme defaults are `panel [10,12,18,185]`, `border [255,255,255,30]` (`hud.rs` theme) | Keep the user theme but set the Lunar-compatible defaults (or a "Lunar look" preset) to `0x6F000000`/`0x9F000000` and draw the border at `0.5` px. |
| 3 | Per-element `textShadow` option, default `true`, fed to the font call (`zrdnggrxntpeoa`, `clbimfktwznkot#lelzjeaxltsbhx`) | Text drawn without a per-module shadow switch (`hud.rs` draw_status_panel text paths) | Read `textShadow` from the module options and pass it as the shadow flag on every text draw. |
| 4 | Chroma colour option with `chromaSpeed` (1..100, default 40) and `WAVE`/`SHIFT`; hue from HSB (`tywpacxvzklnav#ethuxiukrobofk`, `ttktctenkhtgwn`) | No chroma in the theme/text path (`hud.rs`; `editor.rs` has no colour row) | Add a `chroma` flag + speed + type to colour options; evaluate per character using `(screenW+screenH) - (x+y)` as the position, with the exact period `1e10*f` ns. |
| 5 | Text alpha is floored at 4 and chroma preserves alpha (`nfbzxywytdowxd#omctotdwnnhozj`, `clbimfktwznkot`) | Alpha passed through unchanged | Clamp text alpha to `>= 4`; keep panel alpha free (0 stays fully transparent). |
| 6 | Element scale is `option / guiScale` (or `1/guiScale`), and x/y offsets are divided by scale before being multiplied back at draw (`fffhzjqphggrtu#getScale`, `#ojndarfwxeirsw`, `#weuzcolpbkacmn`) | `module_scale` multiplies a global `hud.scale` and clamps `0.05..20` (`hud.rs`); position adds `dx` directly | Separate the per-element scale from the GUI scale factor; store the raw offset in GUI units and apply `x/scale` at resolve time so the anchor stays pinned while scaling. |
| 7 | Anchor origin includes the bottom-centre pair with a `30` px reach and a `2` px edge pad (`pvwphlfjzuztll#anchorOriginX/Y`) | `PAD = 2.0` present; `anchor_origin` has the 10 anchors (`hud.rs`) - verify the two bottom-centre arms | Confirm `BottomCenterLeft = cw/2 - w + 30` and `BottomCenterRight = cw/2 - 30`; keep one formula shared by renderer and editor. |
| 8 | Editor undo keeps 50 entries, groups by `stepId`, clears redo on edit, coalesces held-arrow nudges (`ifirnvugklvfem#update`, `#ghhepatuyennxi`) | `UNDO_DEPTH = 32`, snapshot stack, redo cleared (`editor.rs`) | Raise the cap to 50 and coalesce a held-key nudge burst into one snapshot (currently each mutation records). |
| 9 | Editor snap: screen centre at 5 px, element edges at 2 px, drag threshold 3 px, 2 px clamp, handles 8x8, scale handle 5x5 `0xFF7FFFD4` (`ifirnvugklvfem`, `yqirvmlhnjicmk`) | Grid snap `snap_value`, snap threshold in `hud.editor` config, `handle_padding` (`editor.rs` constants) | Add edge-to-edge and centre-line snapping at the exact thresholds, draw the guide in `0xFFD93CFF`, and render the 8x8 gear/X handles plus the 5x5 scale handle with the Lunar colours. |
| 10 | `panelIndex` is a persisted per-element int, renumbered densely from a 3-column grid and written only when non-zero (`fxusgpcgbaixqy`, `rdlpmogbrpgzma`, `feomieedcqcsmp`) | `panelIndex` option exists, `0` removed, draw order sorted by it (`hud.rs`), but the editor does not renumber (`editor.rs`) | On editor save, renumber `panelIndex` densely by the visible order (3-column grid or list order), write only non-zero values, and re-sort the HUD stack. |

Two smaller ones worth folding in: text is drawn with Minecraft's own font and a 4 px
horizontal inset when a background is present (`zrdnggrxntpeoa#gduiknfezfdzci`), and
multi-line panels use 6 px padding with 3 px text inset (`mmkmjqqvegewvv`). On the Java
side (`OjbsHelper.java`), the matching change is the same ARGB helper set plus
shadow-aware text: keep `argb` math byte-identical (`a<<24|r<<16|g<<8|b`) and add a
`textShadow` boolean to the text draw wrapper.

---

## 6. Evidence index and open threads

**Verified [LOCAL] (class#method):** `fffhzjqphggrtu#<clinit>`, `#kgbmejgwxxfzyq`,
`#weuzcolpbkacmn`, `#jklzfigwwdloko`, `#ojndarfwxeirsw`, `#getScale`,
`#nhqgtclquvcaud`, `#djjzrttvgwvcss`, `#load`, `#uaqqggstepjuqz`;
`qmxysybkamgmac#pwwssgftudfrrk`, `#owqcrpgucxtilm`; `pvwphlfjzuztll#anchorOriginX/Y`,
`#scalePivotX/Y`, `#edgeRateX/Y`, `#fromMouse`; `zrdnggrxntpeoa#medjksdegoufvr`,
`#gduiknfezfdzci`; `ervtdafitiwape#gzevfshyczmaxf`, `#qxxmgyjaxnqnoh`;
`clbimfktwznkot#czasxetncmkyzp`, `#fadmuljlnppxqy`, `#lelzjeaxltsbhx`;
`guqxwzteavxnzn#ltyvxytqqtzvaz`, `#xnktffnoeosaid`; `tywpacxvzklnav#ethuxiukrobofk`,
`#kocekqpmkibxxr`, `#alstziixbwayae`; `ttktctenkhtgwn#color`;
`ifirnvugklvfem#update`, `#teypbkfwkoocug`, `#refvwliyviyygg`, `#goodcbxdxgkoek`,
`#ghhepatuyennxi`, `#tzotrcnkzlbgzo`, `#yvkmoohfemxych`, `#gveybclacwdymy`;
`yqirvmlhnjicmk#wzmdezptxhgtil.qnpdzuxhznxhpm`; `nwzrpnlopcbeqi#hrkwungyvlkwtq`;
`tpsrxsarvphqvy#setScale`; `cskjxxxizavugn#vcccclqlwepspp`;
`ymcojylhbgyccw#cpacjryfywgmyb`; `jxiwshadsbitmp#xqfnwcknyadgkk`;
`iyheoklbmdnukn#pmwmeoaffiwhhx`; `rdlpmogbrpgzma#pdtascpqsxosir`;
`feomieedcqcsmp#qeiyijgtwotjjr`; `mmkmjqqvegewvv#hsinssrvwaeypk`;
`lihnjxamuuxrmj#getId`; `dvrqlycmoiurbq#getScale`, `#gutqvdtfsijoux`;
`nfbzxywytdowxd#fgurjeibdpkgmv`, `#zkhtqwtqcyslcc`.

**[INFERRED] and open threads:**
- Draw order of HUD elements = event-bus registration order; `panelIndex` is proven only
  for the mod-list grid, not for HUD draw order. Worth reading the registry iteration
  (`rigkhzgayypqgv` / `ymcojylhbgyccw`) to settle it.
- `ervtdafitiwape` clipping is only partly read: the overlap test and 200 ms cache are
  clear, but which element wins on equal edges is not.
- Chroma: Lunar's hue conversion is `java.awt.Color.HSBtoRGB`, so a Rust port should
  match that conversion, not a hand-rolled HSV. Font heights differ (MC font is 9 px).
