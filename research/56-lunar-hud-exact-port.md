# 56 - Lunar HUD: exact port spec ("steal Lunar's HUD")

Date: 2026-12-18. Read-only research on the installed Lunar jar; no repo code touched.
One new file, this one.

**Sources [LOCAL]**
- `%TEMP%\lunar-re` - 19,499 classes extracted from
  `%USERPROFILE%\.lunarclient\offline\multiver\lunar.jar` (see `research/17`).
- Fresh Vineflower output of the HUD framework, the HUD mod packages, the HUD editor
  package and the util primitives, under `%TEMP%\swarm\hud\src` (scratch, not committed).
- `%USERPROFILE%\.lunarclient\settings\game\Default\mods.json` - live HUD module values.
- Our code: `crates/ojbs-hud/src/{hud.rs,editor.rs}`, `crates/ojbs-core/src/config.rs`,
  `java/ojbs-helper/src/OjbsHelper.java`, `java/ojbs-helper/assets/lunar-gui/`.
- Prior desks: `research/27`, `research/36`, `research/12`, `research/28`, `research/46`.

**Tags.** `[LOCAL]` = read from the jar or a local file in this session. `[INFERRED]` =
reasoned from bytecode/usage, not directly observed. `class#method` notation throughout.
Obfuscated names are quoted exactly as they appear.

**Corpus caveat [LOCAL].** This extraction is 19,499 of Lunar's ~32,174 classes
(`research/06`). Every element listed below was found in this jar slice; elements absent
here are named as absent, not "not in Lunar".

---

## 0. Executive summary - the five things that make Lunar's HUD look like Lunar's

1. **One anchor model, one formula.** Ten anchors, `PAD = 2`, bottom-centre reach `30`,
   offsets stored in GUI units and divided by the element scale at resolve time
   (`pvwphlfjzuztll#anchorOriginX/Y`, `fffhzjqphggrtu#ojndarfwxeirsw`). [LOCAL]
2. **Every element is drawn inside `push/scale/pop`.** The whole element (text, background,
   border) is matrix-scaled around the GUI origin; scale is `option / guiScale` or
   `1/guiScale` when `useMinecraftGUIScale` is on (`fffhzjqphggrtu#getScale`). [LOCAL]
3. **Text is Minecraft's font, with a hard alpha floor of 4 and optional per-character
   chroma.** Shadow is a per-element option, default `true`
   (`clbimfktwznkot#lelzjeaxltsbhx`, `#hxujykazicdfho`). [LOCAL]
4. **Panels are 4 px rounded rects built from 4-segment quarter discs, clipped against every
   other HUD element.** Radius is exactly `4.0` when `roundedCorners`, else `0`
   (`fffhzjqphggrtu#nhqgtclquvcaud`, `guqxwzteavxnzn#ltyvxytqqtzvaz`). [LOCAL]
5. **The HUD is cached in a framebuffer and redrawn at 20 Hz.** One fullscreen blit per
   frame, HUD redraw throttled to 50 ms with a dirty flag (`research/36` §2,
   `zukxqbcgtkwgft`, `tzrytpbucmgzuy`). [LOCAL]

Everything else in this document is the exact numbers behind those five.

---

## 1. Framework architecture

### 1.1 Class map (HUD render side)

All paths under `com.moonsworth.lunar.client` unless noted. [LOCAL]

| Obf class | Role | Key members |
|---|---|---|
| `szqtukmelnhzeu.bxnpicdzzudabz.qmxysybkamgmac` | HUD element interface | `getX/Y/Width/Height`, `setScale`, `getScale`, `medjksdegoufvr`, `axqoekpmypkney`, `jklzfigwwdloko`, `nhqgtclquvcaud`, `mkyyhstawzcxft` |
| `...bxnpicdzzudabz.fffhzjqphggrtu` | Element base | `buflxrwbahuufm = 4.0F`, scale option, `roundedCorners`, static draw hook `weuzcolpbkacmn` |
| `...bxnpicdzzudabz.zrdnggrxntpeoa<T>` | Typed text renderer | `napnpbltqrweox = 8.0F`, `dvqykvbsahkwgw = 16.0F`, background/border/text options |
| `...bxnpicdzzudabz.pvwphlfjzuztll` | 10-value anchor enum | `PAD = 2.0F`, `BOTTOM_CENTER_REACH = 30.0F`, `anchorOriginX/Y`, `scalePivotX/Y`, `edgeRateX/Y`, `fromMouse` |
| `...bxnpicdzzudabz.pzcrjembbczauf` | Box size record | `HudSize(minHeight, height, maxHeight, minWidth, width, maxWidth)` |
| `...bxnpicdzzudabz.ervtdafitiwape` | Occlusion / clip engine | `gzevfshyczmaxf`, `acpbkmmvjuxyzd`, 200 ms cache |
| `...bxnpicdzzudabz.ijesvhwlvbtksz` | Per-frame chroma registry | `begin`, `skyqchdgvuierf`, `aemptqmiqviwpk` |
| `...util.jgdsjojdjbyvao.clbimfktwznkot` | Draw mixin interface | `czasxetncmkyzp`, `fadmuljlnppxqy`, `lelzjeaxltsbhx`, `ialrmsnsulksru`, `bbrmkhvuabxucm` |
| `...util.guqxwzteavxnzn` | 2D primitives | `ltyvxytqqtzvaz`, `xnktffnoeosaid`, `oypkhrtkqahegy` |
| `...util.nfbzxywytdowxd` | ARGB helpers | `fgurjeibdpkgmv`, `omctotdwnnhozj`, `qoldlubizeoewz`, ... |
| `...muykmylajrcgzz.tywpacxvzklnav` | Colour option | value + `chroma` + `chromaSpeed` + `chromaType` |
| `...muykmylajrcgzz.ttktctenkhtgwn` | Chroma type enum | `WAVE`, `SHIFT` |
| `...szqtukmelnhzeu.vcpaphjctnfutn` | HUD trait registry | `lkslfrrzcsmmci` = `hud_renderer`, `mqyuxtzsmhizhp` = `child` |
| `...szqtukmelnhzeu.rryjgwqvmdohei` | Feature/module base | `fluqhzhskdcayg` registers an element |
| `...szqtukmelnhzeu.nfqkzzifmvsonp.hfxzeslmarxmyn` | HUD content interface | `getWidth/Height`, `nhqgtclquvcaud` = corner radius |
| `...fezrnkshcocqyz.ptqluowbnpxkso.hblryuzrcuopez.ifirnvugklvfem` | HUD editor | handles, snap, undo |
| `...bhpewoijxhvutg.qzccivjzzflgzg.vahllbxkllsmdw.rdlpmogbrpgzma` | Mod list grid | `panelIndex = row*3 + col` |
| `...bhpewoijxhvutg.jerkmdnjhrjkte.zgwgfzqpddrsea` | Screen base | static rounded-rect helper used by scoreboard/bossbar |

### 1.2 Draw chain

`fffhzjqphggrtu.<clinit>` subscribes to the post-2D-screen event (`getssrglmerver`) and its
nested `zpqewlibzfbwdw`; both call `fffhzjqphggrtu::kgbmejgwxxfzyq`. [LOCAL]

`kgbmejgwxxfzyq(event)`, in order:

1. Resolve `ymcojylhbgyccw` (mod manager) from the services registry; bail if absent.
2. `bsufjtpibawixg()`: no world, OR a screen that is the mod menu / HUD editor, OR the
   current screen is a `dndpfavewpbpel` (Lunar screen base).
3. `gzrudelwuqtocl(editorOrMenuOpen)`: false if the OSR overlay is capturing; false if the
   capture overlay is shown; false when the F3 debug screen is open and the "vanilla HUD"
   option is off.
4. For each registered element in registry order: if the element's module passes
   `scgmadbtrfthek` (debug/vanilla gating) and `axqoekpmypkney(isPost)`, call
   `weuzcolpbkacmn(event, element, isPost)`.

`weuzcolpbkacmn(event, element, post)` [LOCAL] - the exact transform:

```
matrix = event.kujfwxnrukukhb()          // RenderContext
s      = element.getScale()
mouse  = event.rrsnqfjplqhzuz().tkmcdydewplrbo()
element.jklzfigwwdloko(mouse)           // cache screen x/y from anchor
matrix.push()
matrix.scale(s, s, 1.0)
clip = ervtdafitiwape.gzevfshyczmaxf(element,
          cachedX * s, cachedY * s, ...element.qejmnlnvluxmei(),
          occlusionEnabled, textOverride, overrideColour)
ijesvhwlvbtksz.begin()
try   { element.medjksdegoufvr(event, cachedX, cachedY, post) }
finally { ervtdafitiwape.tewufobrvkprfa(); ijesvhwlvbtksz.aemptqmiqviwpk(element); matrix.pop() }
```

Draw order is registry iteration order (`vcpaphjctnfutn` trait registry, `rigkhzgayypqgv`
children). `panelIndex` is **not** read in this path; it drives the mod-list grid
(`rdlpmogbrpgzma#pdtascpqsxosir` assigns `row*3+col`) and `feomieedcqcsmp` renumbers it.
[LOCAL for the code paths; INFERRED that registry order equals draw order - the registry
iteration is a plain `jqkwglyujpynue` consumer and no sort by panelIndex exists in it.]

### 1.3 Anchor model - exact formulas

`pvwphlfjzuztll` has exactly **ten** constants [LOCAL]:

`TOP_LEFT, TOP_CENTER, TOP_RIGHT, MIDDLE_LEFT, MIDDLE_CENTER, MIDDLE_RIGHT, BOTTOM_LEFT,
BOTTOM_CENTER_L, BOTTOM_CENTER_R, BOTTOM_RIGHT`

(ids `topLeft, topCenter, topRight, middleLeft, middleCenter, middleRight, bottomLeft,
bottomCenterLeft, bottomCenterRight, bottomRight`.)

This corrects the "11 anchors" line carried in `research/12` and the ticket: the enum on
this machine has ten. `research/12` §1.1 itself lists ten names, so the "11" was a count
typo, not a missing anchor.

```
PAD = 2.0f
BOTTOM_CENTER_REACH = 30.0f

anchorOriginX(a, W, w):
  LEFT family            -> 2
  CENTER family          -> W/2 - w/2
  RIGHT family           -> W - w - 2
  BOTTOM_CENTER_L        -> W/2 - w + 30
  BOTTOM_CENTER_R        -> W/2 - 30

anchorOriginY(a, H, h):
  TOP family             -> 2
  MIDDLE family          -> H/2 - h/2
  BOTTOM family (all 4)   -> H - h - 2

scalePivotX(a, origin, w, scale) = origin - edgeRateX(a, w) * scale
edgeRateX(a, w):
  LEFT family -> 2
  CENTER family -> -w/2
  RIGHT family -> -w - 2
  BOTTOM_CENTER_L -> 30 - w
  BOTTOM_CENTER_R -> -30
edgeRateY(a, h):
  TOP family -> 2
  MIDDLE family -> -h/2
  BOTTOM family -> -h - 2
```

`fromMouse(mx, my, W, H)` picks the anchor by thirds: each axis `< W/3`,
`< 2W/3`, else; the bottom-middle band splits at `W/3 + W/6`: left of it
`BOTTOM_CENTER_L`, right `BOTTOM_CENTER_R` [LOCAL]. This is exactly what RMB
"reset to closest anchor" uses.

### 1.4 Element position and scale

`fffhzjqphggrtu` [LOCAL]:

```
getScale() = useMinecraftGUIScale ? 1.0f / guiScale
                                    : (scaleOption / guiScale)
pwwssgftudfrrk() = guiScale

resolveX(mouseW) = anchorOriginX(anchor, mouseW / getScale(), getWidth())
                   + x / getScale()
resolveY(...)    = anchorOriginY(anchor, mouseH / getScale(), getHeight())
                   + y / getScale()

// integerSnapping option:
snap(v) = integerSnapping ? floor(v + 0.01)
                          : roundToGuiPixel(v, guiScale)   // guqxwzteavxnzn.lrizcwzeybyhbi
```

So the x/y offset is stored in the element's own scaled units but applied at
`1/scale`, and the anchor origin is evaluated in unscaled GUI space. Moving the scale does
not move the anchor edge - the element grows away from the anchor by `edgeRate * scale`
(§1.3 pivot). This is the behaviour to copy; our current code adds `dx` directly after
scaling.

Serialisation (`#uaqqggstepjuqz`, `#djjzrttvgwvcss`) writes `x*2`, `y*2`, `scale`,
`position`, and omits `x/y/position` when equal to the constructor defaults.

### 1.5 Panel and border primitives

`clbimfktwznkot#czasxetncmkyzp(gui, element, x, y, w, h)` [LOCAL]:

```
clip = ervtdafitiwape.acpbkmmvjuxyzd(element, w, h, this)   // visible sub-rects
guqxwzteavxnzn.ltyvxytqqtzvaz(gui, x, y, w, h, element.nhqgtclquvcaud(),
                              this, clip.top, clip.bottom, clip.left, clip.right)
clip.apmulbjmpyxbwb(gui, x, y, this)                        // restore clip region
```

Border: `#fadmuljlnppxqy` -> `ervtdafitiwape.mmsasjufosgepw` + `guqxwzteavxnzn#xnktffnoeosaid`
with thickness.

**Rounded rect `guqxwzteavxnzn#ltyvxytqqtzvaz`** [LOCAL], exact shape:

```
r = sbhnshmszcvkzy(radius, w, h, clipTop, clipBottom, clipLeft, clipRight)
// r = min(radius, (both top or bottom unclipped ? w : w/2),
//                 (both left or right unclipped ? h : h/2))
if r <= 0: plain quad(x, y, w, h)
else:
  top    = clipTop    ? r : 0
  bottom = clipBottom ? r : 0
  left   = clipLeft   ? r : 0
  right  = clipRight  ? r : 0
  // three flat rects:
  rect(x + (clipLeft ? r : 0), y,                x + w - (clipRight ? r : 0),  y + top)
  rect(x,                     y + top,          x + w,                      y + h - bottom)
  rect(x + (clipLeft ? r : 0), y + h - bottom,   x + w - (clipRight ? r : 0), y + h)
  // four quarter discs, only for unclipped corners:
  quarterDisc(x + r,     y + r,     r, -1, -1)
  quarterDisc(x + w - r, y + r,     r, +1, -1)
  quarterDisc(x + w - r, y + h - r, r, +1, +1)
  quarterDisc(x + r,     y + h - r, r, -1, +1)
```

`#dkqshrhgnsbxeq` (quarter disc) is **4 triangle segments** using
`cos/sin(k * PI/8)`, k = 0..4 - a 5-point arc table built once per JVM
(`fkdpcwyghdnumn`). Not a texture, not a shader: 4 triangles per corner. [LOCAL]

`#sbnofskgiqmciu` chooses the vertex sink: flat colour uses `cumdqazremroeq` directly;
chroma-enabled colours draw through a shader-backed consumer (`ryivuivwmkclpb`
font/colour shader). [LOCAL]

### 1.6 Text renderer - exact

`clbimfktwznkot#lelzjeaxltsbhx(gui, text, x, y, shadow)` [LOCAL]:

```
if text == null: return x
gui.rokjnyestxpfbc(mcFont, text, x, y,
      colourWithAlphaFloor4(this.getColor()), shadow)
return x + mcFont.getStringWidth(text)
```

- `colourWithAlphaFloor4` = `nfbzxywytdowxd.omctotdwnnhozj(colour, 4)`: alpha is clamped
  to a minimum of 4 so fully transparent text still draws (and stays hittable in the editor).
- Shadow flag comes from the element's `textShadow` option (default true).
- **Chroma path** `#hxujykazicdfho`: if the colour has chroma enabled, the string is
  stripped of formatting codes and drawn **one character at a time**; each char's colour is
  `this.grqklzkxzhcibq(x + y)` with `x` advanced by that char's width. The hue therefore
  runs diagonally across the string, not per string.
- **Two-colour (bracket) path** `#ialrmsnsulksru(gui, text, x, y, shadow, bracketColour)`:
  first and last characters use the bracket colour, the middle uses the element colour;
  with chroma on, each character is evaluated individually; without chroma the middle
  substring is drawn once.

Alignment inset (`zrdnggrxntpeoa#gduiknfezfdzci`):

```
LEFT   -> x + (background ? 4 : 0)
CENTER -> x + w/2 - textWidth/2
RIGHT  -> x + w - (background ? 4 : 0) - textWidth
```

Single-line vertical baseline (`#medjksdegoufvr`): `y + h/1.88 - lineH/2 + 0.5`.
The `1.88` divisor is deliberate; do not replace with `/2`.

Multi-line (Iterable content): first line `y + (h/2 - (sumLineHeights + lineCount)/2 + 1)`,
then `+ lineHeight + 1` per line.

Icon+text content (`oiqbbrmbrchonp`): 16 px icon column; if an ItemStack is present the
item is rendered at z-level `-200` with the current ZLevel saved/restored, then text is
offset `+24 x`, `+8 - fontHeight/2 y` [LOCAL].

### 1.7 Colour and chroma

- Everything is a signed 32-bit ARGB int `0xAARRGGBB`; packing
  `(a<<24)|(r<<16)|(g<<8)|b` (`nfbzxywytdowxd#fgurjeibdpkgmv`). Helpers extract bytes,
  set/scale/min alpha, blend and lerp. Hex parsing accepts `#RRGGBB`, `#AARRGGBB`, `0x...`.
  [LOCAL]
- Colour option `tywpacxvzklnav`: `value:int`, `chroma:boolean`, `chromaSpeed:int`
  (default 40, range 1..100), `chromaType` (`WAVE` default, `SHIFT`). JSON accepts
  `{"value":int}`, `{"chroma":{...}}`, `{"hex":"..."}`,
  `{"hue","saturation","brightness","opacity"}`. [LOCAL]
- Chroma evaluation `#ethuxiukrobofk(position)` [LOCAL]:

```
if !chroma: return value
p = (scaledWidth + scaledHeight) - position
f = (100.1 - chromaSpeed) / 100.0
WAVE : hue = ((nanoTime + p * 2.0e7 * f) / (1.0e10 * f)) mod 1
SHIFT: hue = (nanoTime / (1.0e10 * f)) mod 1
argb = alpha << 24 | HSBtoRGB(hue, saturation(base), brightness(base)) & 0xFFFFFF
```

At the default speed 40 one hue cycle is 6.01 s and each position unit advances the hue by
0.002 of a cycle (0.72 deg). Text passes `x + y` as position. `HSBtoRGB` is
`java.awt.Color.HSBtoRGB`; a port must match that conversion, not a hand-rolled HSV.

### 1.8 Occlusion / clipping

`ervtdafitiwape` clips a panel's background and border against the screen edges and every
other HUD element [LOCAL]:
- visible sub-rectangles are computed per element, then passed to the rounded-rect filler;
- 200 ms result cache, 50 ms sampling window (fields in the class);
- transparent panel colour (`alpha == 0`) takes the unclipped path;
- contrast test for text-visible-vs-panel: `r*77 + g*150 + b*29 >> 8 < 96`
  (`#qxxmgyjaxnqnoh`).

Occlusion is why Lunar panels never overlap each other opaquely: the later element clips
the earlier one's rect. Copy this only if we want overlapping panels to behave; our panels
never overlap today.

---

## 2. HUD element inventory in this jar

`ID` is the module id returned by `getId()`. `element` is the `fffhzjqphggrtu` /
`zrdnggrxntpeoa` subclass. `anchor` is the constructor default. `scale` is the element's
min..max override (base default 0.25..5.0).

All rows [LOCAL] from decompiled classes; ids cross-checked against `Default/mods.json`.

| ID | element class | anchor default | scale | notes / key defaults |
|---|---|---|---|---|
| FPS | `ilsmdzftggkrtu#hadjrtjisvdgqk` | TOP_LEFT | - | text factory; `showFPSText=true`, `reverseOrder=false`; size 56x18 (50..62 x 10..22) |
| CPS | `synckasigeeemw#wjmcbencrjuuwo$msevhooihvhnsd` | TOP_LEFT | - | `showCPSText=true`, `rightClick=false`, `reverseText=false`, `ignoreCancelledClicks=false`, `lineColor=0xFF202020`; size 56x18 |
| KEYSTROKES | `mcbprrhorsyjvs#qbktdjeawytlvh$qmatvbxqjphxha` + key widgets | TOP_LEFT | - | W/A/S/D/SPACE/LMB/RMB/mouse tracker; `boxSize=18`, `borderThickness=1`, `backgroundColor=0x6F000000`, `backgroundPressedColor=0x6FFFFFFF`, `textPressedColor=0xFF000000`, animation duration 0.5 s |
| COORDINATES | `ejoyfeojgbrsmp#lihnjxamuuxrmj$orihotrmwehchv` | TOP_LEFT | - | X/Y/Z, biome, direction, chunk count; `background=true`, `textShadow=true`, `border=false`, `borderThickness=0.5`, `backgroundColor=0x6F000000`, `borderColor=0x9F000000`, `cardinalDirection=true`, `directionAffect=true`, `decimalPlaces=2`, `showLabel=true` |
| POTION_EFFECTS | `mcqgaalqtllgbd#lzwvazyucmydul` | MIDDLE_LEFT | - | NORMAL/MINIMAL/VANILLA modes; `background=true`, `textShadow=true`, `borderThickness=0.5`, `backgroundColor=0x6F000000`, `borderColor=0x9F000000`, `effectName/Duration/Amplifier=true`, `potionBlink=true`, `blinkDuration=10` |
| ARMORSTATUS | `ogfqushcdmvqdh#fkftzbfzmzymer` (protection) + `#kdbbihobxirpuk` (bars) | BOTTOM_RIGHT | - | `itemCount=true`, `itemName=false`, `damageOverlay=true`, `background=false`, `border=false`, `vanillaMode=false`, `hotbarAnchor=true`; 2 px item gap, 4 px panel pad |
| SCOREBOARD | `giltpdfyoaucdx#gtsytwlbifmrwl$rwhugammruexzt` | MIDDLE_RIGHT | - | `backgroundColor=0x50000000`, `headerColor=0x50000000`, `borderColor=0x9F000000`, `borderThickness=0.5`, `border=false`, `textShadow=false`, max 15 rows |
| BOSSBAR | `ebxfsodkcdkaas#xcdlploxmymghb$jobmalenrnhaez` | TOP_CENTER (0,1) | 0.5..1.5 | fixed 182 wide; `barColor = cthwmyrtqcvyrb` (`0xFFF249F2` on old MC, `-1` on 1.8.9+), `renderBar=true`, `renderBossText=true`, `customBossBar=false` |
| ACTION_BAR | `dlifbdjfennrjl#shptnjaeeksexy$xviarowxpfxbcw` | - | - | `lockToVanillaPosition` option |
| CHAT | `iuribgnvrjlohh#...` | - | - | `chatShadow=true`, `unlimitedChat=true`, `smoothChat=true`, `chatBackgroundOpacity=1.0`, `inputFieldOpacity=5.0`, many tab/popup/emoji options |
| CROSSHAIR | `felusymyejqsej#qrzpyzyoqsnkez` | - | - | `crosshairThickness=1`, `crosshairWidth=4`, `crosshairHeight=4`, `crosshairGap=0`, `color=-1`, `dotSize=3`, outline `0x88000000`, `gridStretch=true` |
| HURT_CAM | `hoamrllbyvdzui#...` | - | - | `disableHurtCam=false`, `hurtShakingIntensity=1.0`, `oldCameraTilt=false` |
| ITEM_PHYSICS | `zdybcslhpsidwp#...` | - | - | `rotationSpeed=0.5` |
| PING | `phthzboijltadx#tqtvufchfjvpzy$lozxwlnjkjcgta` | TOP_LEFT | - | width 56, height 10/18/28 by options; `background=true`, `brackets=true`, `textShadow=true`, `backgroundWidth=56`, `backgroundHeight=18`, `iconMode` etc. |
| SERVER_ADDRESS | `kevyywnskfndlr#xkmxrkjpxbrgyt` | TOP_LEFT | - | `serverIcon=true`; size 56x18 |
| COOLDOWNS | `czusuwippleoys#uercpemwawifgm` | BOTTOM_CENTER_L | - | `cooldownCircleStartColor=0x99595959` (`-1722197671`), `cooldownCircleEndColor=0xFFE5E5E5` (`-1710619`), `cooldownEdgeColor=0xFF404040` (`-12566464`), `textColor=-1` |
| TITLES | `tbkqvzopesfmsl#pitjymrlvsqfbn$irkrsqtnocmnbo` | MIDDLE_CENTER | 0.5..1.5 | `showTitle=true`, `showSubtitle=true`, `keepTitleCentered=true`, `showInHudEditor=false` |
| TEAM_VIEW | `sbmhhurucwazbr#...` | - | - | `apolloTeams=true`, `teamviewHypixel=true`, `hypixelTeamColor=-13893823`, `hypixelPartyColor=-604620` |
| WEATHER_CHANGER | `fjmmzlrquxxfea#gtibxcywbftqyr` | - | - | `rainStrength=1.0`, `rainColor=-1`, `playThunderSound=true`, `lightningFreq=1.0`, `lightningRadiusXZ=128`, `lightningOffsetY=0` |
| MEMORY | `nhaqkwuvqwyubv#mgrcfmypzbujdx$ipqrrawvbattdd` | TOP_RIGHT | - | text colour option overridden from a mod option |
| CLOCK | `jzgzmfwljrgbaq#deipurofucbldj` | - | - | `militaryTime=false`, `showAmPm=true` |
| REACH_DISPLAY | `ikyhayuwskuacp#ycmnnbdinlrmdb` | TOP_LEFT | - | text factory size 65x18 (40..72 x 10..22); `reverseOrder`, `hideZero`, `highlightAttackablePlayers`, `highlightColor=0x4D00FF00` (`1291910912`) |
| COMBO | `sptyvufvqlakkf#taikdofidwjfgo` | - | - | text element |
| DIRECTION_HUD | `knmklfyteoyfwy#boglqosobphnuj$okqhiadabxvoeg` | TOP_CENTER | - | `width=280`, `showMarker=true`, `showMarkerValue=true`, `directionColor=-1`, `markerColor=-1`, `backgroundColor=0x6F000000`, `borderColor=0x9F000000`, `showTeammates/showWaypoints/showExternalMarkers=true` |
| ITEM_COUNTER | `goaoombpagxigl#thzhpblvczzbfc$whhhccxnxlfnfh` | TOP_LEFT | - | `renderItemIcon=true`, `background=true`, `backgroundColor=0x6F000000`, `borderColor=0x6F000000`, `borderThickness=0.5`, `childScale=1.0` |
| SATURATION | `ddcuddjayxtpib#angncyizukiwbw` (+ child) | - | - | `showSaturationOverlay=true`, `saturationColor=0xFFFFC600` (`-14848`), `useInverseColor=false` |
| DAY_COUNTER | `lobxkaimrkmfyh#atxgmroisokfuu$fntrqpthpnokmz` | TOP_CENTER | - | size 46x18 |
| POTION_COUNTER | `bpuoycnxvfixlo#zmsfqqerbmjmfo$csekznvvpuoprp` | TOP_CENTER (0,62) | - | size 56x18 |
| PLAYTIME | `akrabeoqhgqqls#...` | - | - | - |
| MOMENTUM | `bsdlglkvwlpncv#...` | - | - | `useGroundSpeed`, `useAverageVelocity`, `averagingPeriod=8` |
| FOV | `gxkoyhklezuosf#ugdhzfyyddozku` | - | - | - |
| INVENTORY_MOD | `dpluyuehzoaanj#...` | - | 0.25..2.0 (one child) | hotbar customizer, item drop protection, key overlay, potion quick display, slot locking/binding, inventory HUD, animations, search |
| TAB | `eyxpwpscxrmdcp#...` | - | - | `headerColor/footerColor/backgroundColor = 0x80000000` (`Integer.MIN_VALUE`) |
| NAMETAG | `rlhjpficylpvew#...` | - | - | - |
| TOOLTIP_PREVIEW | `huqjjwamocswtm#pzxxpsepvtnkbs` | - | - | shulker / pick-block / map / ender-chest variants |
| PVP_INFO | `tfhufdtokkmjtz#caprbtaouqlqaw` | - | - | health / melee / projectile children |
| STOPWATCH | `vwmohhsaupnejo#...` | - | - | - |
| MARKERS | `vqfczgqwqhxwyp#...` | - | - | - |

Additional HUD elements present with ids but not in the minimum list: `LOCATOR_BAR`
(`iojjurufmzntdu`), `MINIMAP` (`qljfkeophvctkx`), `WAILA` (`gndpksscojhwor`),
`AUDIO_SUBTITLES` (`nxgtkwgckiuzca`), `KNOCKBACK_GROUND_GRAPH`
(`jntugsxbxyaamk$qzcueaygiegthf`, 70,70), `KNOCKBACK_JUMP_TIMING`
(`mxfcrjfwymrerg$bzjipovkyoqizb`, MIDDLE_CENTER, 0,-22), `COSMETICS_DEBUG_WAILA`,
`HYPIXEL_BEDWARS_*`, `SKYBLOCK_*`, `REPLAYMOD_RECORDING_INDICATOR_CHILD`,
`TOTEM_ANIMATION_OVERLAY_CHILD`, `STICKY_NOTES`, `HOTBAR_CUSTOMIZER`, `INVENTORY_HUD`.
All [LOCAL] from `getId()` returns in the decompiled set.

**Mods present in `Default/mods.json` but with no HUD element class in this jar slice**
[LOCAL]: `MEMORY` (element found but outer mod package partly missing), `COMBO` (outer
only), `TEAM_VIEW` (outer only), `TAB`, `NAMETAG`, `TOOLTIP_PREVIEW`, `PVP_INFO`,
`WEATHER_CHANGER`, `STOPWATCH`, `FOV`, `SATURATION`, `INVENTORY_MOD` - these have mod
classes but their element draw bodies live in classes not extracted here. Treat their row
as "id/anchor verified, drawing math unknown".

---

## 3. Per-element specs (the ones with exact math)

### 3.1 FPS (`ilsmdzftggkrtu#hadjrtjisvdgqk`)

[LOCAL]
- Creates one text element via
  `zrdnggrxntpeoa.ddidnvlcwnezdy(0, 0, TOP_LEFT, HudSize(10,18,22,50,56,62), supplier)`.
- `supplier(editor)` = `showFPSText ? (reverseOrder ? tr("reverse",{fps}) : tr("fps",{fps})) : Integer.toString(fps)`.
- `fps` is read from the game's debug FPS counter (`bridge$getDebugFPS`).
- Registered as `hud_renderer` on the module; options `showFPSText=true`, `reverseOrder=false`.
- Default profile on this machine: `scale 1.05`, `background false`, `textShadow false`,
  `x -0.1`, `y 27.9`, `topLeft`, `panelIndex 1`.

Our port: text = `fps` or `"<fps> FPS"`; size clamp 50..62 wide, 10..22 high.

### 3.2 CPS (`synckasigeeemw#wjmcbencrjuuwo$msevhooihvhnsd`)

[LOCAL]
- `super(0, 0, TOP_LEFT)`, size 56x18 (40..62 x 10..22).
- Content: `leftCPS` [+ two spaces if `rightClick`] [+ rightCPS] [+ " " if `showCPSText`]
  [+ suffix string]; `reverseText` puts the suffix first.
- Extra pass `#ghhzacycptmrro(..., post)` draws, only on the post pass and only when
  `rightClick` is on, a 1x9 px separator line at
  `x + w/2.04 - textW/2 + rightWidth + (suffixWidth if reverse)` with the shadow offset
  `+0.25, +0.5` when `textShadow`; the line colour is `lineColor` (default `0xFF205020`).
- `lineColor` is a `tywpacxvzklnav` (chroma-capable).

### 3.3 KEYSTROKES (`mcbprrhorsyjvs`)

[LOCAL] The element is a thin wrapper: it translates to its position and calls
`wopwowcpwtdbjs#ysaztgikjydwaj(gui, x + y)`; size is the union of the child boxes.

`wopwowcpwtdbjs` layout (`#ryldrcjkfidnoo`, `#vynzabhkpzntdu`, `#qgpqbftvxkjpio`,
`#xofpugrpmpqjmb`) [LOCAL]:

- keys are W, A, S, D, SPACE, MOUSE1, MOUSE2 plus a mouse tracker;
- column x: `W` at `x(A) + 1`; A/S/D/SPACE start at 0; D adds `x(S)+1`; mouse buttons sit
  right of A/S or under D depending on state;
- row y: A/S/D/SPACE are below W (`y(W)+1`); SPACE is below the middle of A/S/D
  (`y = max(x(...)) + 1`); mouse buttons stack below SPACE;
- each key's pressed state scales the box: pressed width/height are read from the
  key's own animated `zvcwiyjggqlbbv` option (0..1), so the press animation is a float,
  not a boolean;
- the compact mode is chosen when `keyStrokesMovement && keyStrokesSpacebar &&
  keyStrokesClicks && mode == COMPACT`.

Key widget defaults (§2): 18x18, border 1, radius = element corner radius (4 or 0),
background `0x6F000000`, pressed `0x6FFFFFFF`, text white, pressed text black, shadow off.

### 3.4 COORDINATES (`ejoyfeojgbrsmp#lihnjxamuuxrmj$orihotrmwehchv`)

[LOCAL] `super(0,0,TOP_LEFT)`. Content in HORIZONTAL mode, left to right:
`X: <x>[, Y: <y>][, Z: <z>][, C: <chunks>][, <biome>][, <facing>]` with per-segment
`tywpacxvzklnav` colours (label colour, value colour, biome colour, direction colour).
Vertical mode stacks each segment at `x = 5`, `y += fontHeight + 2`.
- Background + border are drawn first via `qisdlfvyabltpq.czasxetncmkyzp` and
  `fnnjwqzkwagjbp.fadmuljlnppxqy`, only when the options are on.
- Text starts at `x+3` when background is on, else `x`.
- `tpbylmlnywwnpg(maxLineWidth + 5, totalHeight)` at the end; zero if empty.
- The element also draws the direction marker (`N/S/E/W` with `+/-` sign when
  `directionAffect`), and the biome via `var1.mvkzlzecyfwxze(font, biomeName, ...)`.
- The child text element `oibqowmelvhfov$enenjvioucussm` is a `zrdnggrxntpeoa` with
  `HudSize(10,10,10,0,0,0)` - it exists only to host the per-line options.

### 3.5 POTION_EFFECTS (`mcqgaalqtllgbd#lzwvazyucmydul`)

[LOCAL]
- `super(0,0,MIDDLE_LEFT)`; when `lockToVanillaPosition` is on it resolves to TOP_RIGHT
  at `1,1` and `getScale() = 1/guiScale`.
- Collects active potion effects each tick, excluding hidden ones; if empty and the
  editor is open, injects two dummy effects (`speed 1200s`, `strength 30s`) so the element
  stays draggable [LOCAL].
- Three renderers picked by mode enum: NORMAL (`zlxivioiwjqwss`), MINIMAL
  (`uafmmyxfsryoye`), VANILLA (`otyiswxpvqwetm`).
- `axqoekpmypkney(editor)`: hidden if `hideInInventory`-style option set, hidden while chat
  is open unless `showWhileTyping`, returns `true` in editor mode, else non-empty.
- Options in §2. Vanilla mode reuses the vanilla effect list positions
  (`vanillaModeHorizontal=true`, `vanillaModeTilesPerLine=10`).

### 3.6 ARMORSTATUS (`ogfqushcdmvqdh`)

[LOCAL] two elements, both `BOTTOM_RIGHT`:
- `fkftzbfzmzymer` (protection bars) and `kdbbihobxirpuk` (durability bars).
- Layout `#udflqancspopfq`: items in a row or column with a **2 px gap** between items;
  panel width/height = content + **4 px**; background drawn with `czasxetncmkyzp`, border
  with `fadmuljlnppxqy` when enabled; content origin `+2 x, +3 y`.
- Item direction resolves from the anchor: right-facing anchors put the durability text on
  the left; vertical + `AUTO` centres.
- Scale can be forced to `1/guiScale` when `hotbarAnchor` is on (`#getScale`).
- `axqoekpmypkney`: hidden while chat is open unless `showWhileTyping`; in editor it shows.

### 3.7 SCOREBOARD (`giltpdfyoaucdx#gtsytwlbifmrwl$rwhugammruexzt`)

[LOCAL] `super(0,0,MIDDLE_RIGHT)`. This is a full replacement of the vanilla sidebar.

- Entry source: world scoreboard objective in display slot 1, or a synthetic
  "Lunar Client" objective when none; rows whose player name starts with `#` are filtered;
  max **15** rows.
- Width `w = max(titleWidth, lineWidth + ": " + scoreWidth) + 4`.
- Height `h = rows * fontHeight + 10`.
- Row pitch = fontHeight (9 px). Row y from the bottom:
  `y + h - (i+1) * fontHeight`.
- Title is centred on the last row, one font height above it:
  `x + 2 + (w-4)/2 - titleWidth/2`, `y + lastRowY - fontHeight`.
- Text x inset **2 px**.
- Background is two rounded rects, both clipped by the occlusion pass:
  `bodyTop = h - rows*fontH - 1`, `headerTop = bodyTop - fontH`;
  header at `(x, y+headerTop, w, fontH)`, body at `(x, y+bodyTop, w, h-fontH)`;
  colours `headerColor` / `backgroundColor`, both default `0x50000000`
  (`1342177280`), border `0x9F000000` thickness 0.5.
- Rows draw with `ndambzmacszozq(font, text, x, y, -1, textShadow)`; `textShadow=false`.
- `lockToVanillaPosition` switches the element to the vanilla anchor math
  (`opjmsnjatgcnnx(mouseW) - width - 1`, `mouseH/2 + rows*9/3 - height`).
- `hidden`/`hideScoreboard` gating, `displayToggleMessage=true`.

### 3.8 BOSSBAR (`ebxfsodkcdkaas#xcdlploxmymghb$jobmalenrnhaez`)

[LOCAL] `super(0, 1, TOP_CENTER)`, fixed `182 x 16` (height recomputed as
`entries * 16`). Scale 0.5..1.5, `useMinecraftGUIScale=true`.
- Reuses vanilla's boss bar drawing (`zgwgfzqpddrsea.oaityvllwezapf` with the vanilla
  icons texture and uv rects `0,74,182,5` background, `0,79,182,5` bar), then restores
  colour.
- Bar colour default `cthwmyrtqcvyrb`: `0xFFF249F2` when `MC_VERSION <= 1`, otherwise
  `-1` white (the vanilla texture is tinted). [LOCAL]
- Each entry advances `y += 19`, stops at `y + 9 >= maxY`.
- `renderBar`, `renderBossText`, `customBossBar`, `lockToVanillaPosition` options.
- Ender-dragon name is drawn white when the dragon bar is active.

### 3.9 PING (`phthzboijltadx#tqtvufchfjvpzy$lozxwlnjkjcgta`)

[LOCAL] `super(0,0,TOP_LEFT)`, width 56, height `10 / 18 / 28` from
`(!background && !icon) ? 10 : background ? 18 : 28`.
- Bars: 5 bars, each `1 px` wide on a `2 px` pitch and `7 px` tall, texture
  `lunar:icons/icons.png` region `(i*2, 7, 1, 7)`, entire bar group scaled `2x`;
  filled bars = ping tier:
  `<0 -> 0; <150 -> 5; <300 -> 4; <600 -> 3; <1000 -> 2; else 1`.
- If background is on, the panel is drawn first; ping text/icon is centred
  `x + w/2 - contentWidth/2 + 4` unless neither background nor icon, then `x`.
- Text: `[<ping>ms]` with `[` `]` in bracket colour and the number in text colour
  (Component path); `textShadow` default true.
- `pingIconColor = 0xFF00FF1B` (`-16711909`), `pingIconBackgroundColor = 0xFF606060`?
  (`-10461088`), `dynamicPingColor=true`, thresholds 150/300/600/1000.

### 3.10 REACH_DISPLAY (`ikyhayuwskuacp#ycmnnbdinlrmdb`)

[LOCAL]
- Text factory size 65x18 (40..72 x 10..22), anchor TOP_LEFT.
- Tracks the last attack: entity id, distance, tick of the hit; shows
  `min(player.attackRange, distance)` only if the hit landed within 4 ticks.
- Format `DecimalFormat("#.##")`, suffix from `cmzjpmvkdvsqgp.umamtabkvyopkn` (unit,
  e.g. "m" or " blocks"); `reverseOrder` puts `"Reach: "` before the number.
- `hideZero` hides when distance is 0; `highlightAttackablePlayers` tints with
  `highlightColor` (`1291910912` = `0x4CFF0000`?).
- Resets to 0 when no attack for 80 ticks.

### 3.11 ACTION_BAR (`dlifbdjfennrjl#shptnjaeeksexy$xviarowxpfxbcw`)

[LOCAL] `super(...)`, text element that mirrors the vanilla action bar; `lockToVanillaPosition`
option routes it to the vanilla slot. Background/border/text options are the standard
`zrdnggrxntpeoa` set.

### 3.12 TITLES (`tbkqvzopesfmsl#pitjymrlvsqfbn$irkrsqtnocmnbo`)

[LOCAL] `super(0,0,MIDDLE_CENTER)`, scale 0.5..1.5, `useMinecraftGUIScale`.
- Title and subtitle lines; `keepTitleCentered` centres the title even when the subtitle
  is wider.
- `showTitle`, `showSubtitle`, `titleColor`, `subtitleColor`, `showInHudEditor`.
- In the editor it only renders when `showInHudEditor` is on - the one element that opts
  *out* of the editor's show-everything behaviour.

### 3.13 CHAT (`iuribgnvrjlohh`)

[LOCAL] The mod replaces the vanilla chat renderer and adds tabs, popups and emoji. The
element files in this jar are the surrounding widgets (`wornklrrxfmabw` = the chat HUD,
`uxxzvuohlhmcep` = tab strip, `wbyuovgzaevyhc` = popups). Defaults: `chatShadow=true`,
`unlimitedChat=true`, `smoothChat=true` speed 3, `chatBackgroundOpacity=1.0`,
`inputFieldOpacity=5.0`, `chatHeads=false`, `stackMessages=false`, `messageTimestamps=true`,
`showBrackets=true`, `twelveHourClock=true`, `timestampItalics=true`,
`chatTabsRememberTab=true`, `chatPopupsMaxShown=5`, `chatPopupsDurationSeconds=15`.
The emoji font is `assets/lunar/font/emoji.json` + 8 x 512x512 sheets (§5).

### 3.14 CROSSHAIR (`felusymyejqsej#qrzpyzyoqsnkez`)

[LOCAL] Replaces the vanilla crosshair: `crosshairThickness=1`, `crosshairWidth=4`,
`crosshairHeight=4`, `crosshairGap=0`, `color=-1`, `dotSize=3`, `dotCircle=false`,
`dynamicDot=true`, `dotOutline=false`, `outlineThickness=0.5`,
`outlineColor=-2013265920` (`0x88000000`), `crosshairOutline=false`,
`crosshairColorVanilla=true`, `customScale=false`, `healthColorShift=false`,
`healthShiftColor=0xFFFF0000`, `healthShiftThreshold=5`, `crosshairDynamicBow=false`,
`dynamicBowScale=2.0`, `crosshairDynamicAttack=false`, `dynamicAttackScale=2.0`,
`visibleInSpectator=true`, `gridStretch=true`, `offset=10`,
`showElytraCrosshairFireworkIcon=true`, `crosshairFireworkOffset=7`.
Drawing is 1 px thick plus-sized bars with a gap and optional centre dot, all in ARGB;
the `gridStretch` option snaps the bars to GUI pixels.

### 3.15 HURT_CAM (`hoamrllbyvdzui`)

[LOCAL] Not a HUD panel - a camera-effect mod. Options `disableHurtCam=false`,
`hurtShakingIntensity=1.0`, `oldCameraTilt=false`. It hooks the hurt camera effect in the
world render pass (vanilla `bfk.d(F)` in our mappings, `research/25` §2.5) and scales or
cancels the tilt. Port as a camera transform, not a HUD element.

### 3.16 ITEM_PHYSICS (`zdybcslhpsidwp`)

[LOCAL] One option: `rotationSpeed=0.5`. The actual physics (items lying flat, spinning
around Y) is applied in the item renderer, not a HUD element. Port as a render-item
transform: rotate dropped items to lie flat and spin at `rotationSpeed`.

### 3.17 CLOCK / COMBO / MEMORY / DAY_COUNTER / POTION_COUNTER / PLAYTIME / MOMENTUM / FOV / SERVER_ADDRESS

[LOCAL] all are text elements built on `zrdnggrxntpeoa`:
- CLOCK `deipurofucbldj`: `HH:mm` (or 12 h with `showAmPm`), size default from the factory.
- COMBO `taikdofidwjfgo`: hit-combo counter, decays on timeout.
- MEMORY `mgrcfmypzbujdx$ipqrrawvbattdd`: used/heap MB text; text colour option overridden
  from a mod option.
- DAY_COUNTER `atxgmroisokfuu$fntrqpthpnokmz`: world day count; size 46x18.
- POTION_COUNTER `zmsfqqerbmjmfo$csekznvvpuoprp`: MIDDLE_LEFT (0,62); active potion count;
  size 56x18.
- PLAYTIME `hjdcssvcitguxt`: session timer.
- MOMENTUM `eqktphddpwkbqg`: speed/velocity text; `averagingPeriod=8`.
- FOV `ugdhzfyyddozku`: current FOV degrees.
- SERVER_ADDRESS `xkmxrkjpxbrgyt`: server IP/domain, optional server icon; size 56x18.
Because they share the base, they inherit §1.6's text math exactly; only the supplier and
the default size anchor differ.

### 3.18 TEAM_VIEW / TAB / NAMETAG / TOOLTIP_PREVIEW / PVP_INFO / WEATHER_CHANGER / STOPWATCH / SATURATION / INVENTORY_MOD / MINIMAP / WAILA / LOCATOR_BAR / AUDIO_SUBTITLES

[LOCAL] ids and anchors verified; drawing bodies are in classes not extracted here except
where noted. Their option defaults are in §2. For the port, treat them as standard
elements with their listed defaults; the shared framework does the rest.

---

## 4. HUD editor - spec and corrections to research/12

Source: `...bhpewoijxhvutg.qzccivjzzflgzg.hblryuzrcuopez.ifirnvugklvfem` and
neighbours, decompiled fresh this session. [LOCAL]

### 4.1 Verified constants

| Constant | Value | Where |
|---|---|---|
| Handle size (gear / X) | `8 x 8` px, hit box `8 + 2` px, hit padding `8.0` | `ifirnvugklvfem`, `syhwbonuodnehj = 8.0F` |
| Snap threshold, screen centre | `5.0` | `ctpdwazjnnpmmb = 5.0F` |
| Snap threshold, element edge | `2.0` | `cqzyzkrkrfqhtb = 2.0F` |
| Drag threshold | `3.0` | `gveybclacwdymy` |
| On-screen clamp | `2 px` padding | `tzotrcnkzlbgzo` |
| Undo history cap | `50` groups | `#update`, `size() > 50` |
| Double-click window (RMB reset) | `250 ms` | `#refvwliyviyygg` |
| Scale rounding | `0.01`, clamped to element min/max | `yqirvmlhnjicmk`, `0.5F` dead zone |
| Mod-list grid | 3 columns, `panelIndex = row*3 + col` | `rdlpmogbrpgzma#pdtascpqsxosir` |

### 4.2 Behaviour

- **Selection.** Every frame hit-tests all elements in list order; the last hit wins.
  A click on the body: if not selected, clear (unless Ctrl), add, capture offset.
  Ctrl+click toggles. Drag from empty space starts a marquee; intersecting elements become
  the selection on release.
- **Drag.** Past 3 px, all selected elements receive the same delta; each is clamped so at
  least 2 px of its scaled box stays on screen. Multi-select drag uses the same clamp.
- **Snap.** While dragging, left/right/centre and top/bottom/centre are compared to the
  screen centre lines (5 px) and every other element's edges (2 px). On a match the delta
  is corrected and a magenta guide (`0xFFD93CFF`) is drawn.
- **RMB reset.** On an element, resets to the closest anchor (`pvwphlfjzuztll#fromMouse`);
  double-click within 250 ms also resets.
- **Scale handle.** Pivot from `qmxysybkamgmac#owqcrpgucxtilm`/`#zjvsndlufsnvmx`; delta
  zeroed below 0.5; `scale = round(mouseFactor*100)/100`, clamped.
- **Undo.** Immutable snapshots `(id, anchor, scale, x, y, enabled, stepId=now)`; a group
  is every entry sharing `stepId`. `Ctrl+Z` pops one group, `Ctrl+Y` replays, `Ctrl+X`
  disables the selection as one group. New edit clears redo. Held-arrow nudges coalesce;
  repeat accelerates after 10 frames, doubles after 20.
- **Save.** Each commit calls the mod manager's save synchronously; the file writer does a
  temp file + `Files.move(..., REPLACE_EXISTING, ATOMIC_MOVE)` with a non-atomic fallback.
- **panelIndex.** Assigned by the 3-column mod grid; `feomieedcqcsmp` de-duplicates and
  renumbers densely; only non-zero values are written (`fxusgpcgbaixqy`).
- **Editor rendering.** Elements hidden by game state are forced visible while the editor
  is open (`axqoekpmypkney(editor=true)`), except `TITLES` which honours `showInHudEditor`.
  Status-dependent panels show placeholder boxes so they remain draggable.

### 4.3 Corrections to `research/12-hud-editor-spec.md`

| # | Research 12 says | Verified now | Action |
|---|---|---|---|
| 1 | HudAnchor has **11** values (§1.1, from doc 08) | `pvwphlfjzuztll` has exactly **10** constants | Use 10; the extra name was a counting error. |
| 2 | Hit test uses reverse z-order (`panelIndex` desc) (§3 HOVER) | Hit test walks list order and keeps the **last** hit; no panelIndex sort | Match list order (or explicitly sort by panelIndex if we want z-order picking), and document the difference. |
| 3 | `panelIndex` = Z-order (capability #11, P0) | Proven only for the mod-list grid order; not read by the HUD draw loop | Keep panelIndex as list order, not draw order, until proven otherwise. |
| 4 | Scale handle is a "second 8x8 handle" (§3 SCALE_DRAG) | Gear/X are 8x8; the scale handle is drawn 5x5 in `0xFF7FFFD4` (research/27) and uses a 0.5 dead zone | Use 5x5 for the scale handle; 8x8 only for gear/X. |
| 5 | RMB = reset to closest anchor (§3) | Reset fires on RMB or on a double click within **250 ms** | Add the 250 ms rule. |
| 6 | Undo cap not stated (§3 COMMIT) | **50** groups, grouped by `stepId` | Raise our 32 to 50 and coalesce held-arrow nudges. |
| 7 | Editor fade/scale-in 1000 ms (§3 EDIT_OFF) | Not found in the editor classes; it is a doc value from 08 | Mark `[INFERRED]`, do not treat as verified. |
| 8 | Profiles capped at 8 (§1.4, DOC) | Not verifiable in this jar slice | Keep as product choice. |
| 9 | Drag threshold / snap thresholds are docs | Confirmed exactly 3 / 5 / 2 | Keep. |

---

## 5. Batching, caching, GL state

### 5.1 Lunar's HUD cache (from `research/36` §2, re-read against this jar)

[LOCAL] `zukxqbcgtkwgft` + `tzrytpbucmgzuy` + `geafdzmxnvnvhk`:

1. Eligibility: off if `-Dgnetum` is set, OSR recording, a Lunar screen, `hudCaching`
   setting off, non-legacy GL path, or night vision with the client's potion check.
2. `vrvesueytzlhqq`: blend to `(SRC_ALPHA, ONE_MINUS_SRC_ALPHA, ONE, ZERO)`; framebuffer at
   `displayWidth x displayHeight`; redraw only if `dirty || elapsed < 0 || elapsed > 50 ms`;
   bind, run the HUD runnable, unbind; blit the colour texture as one quad; restore blend.
3. Inside the cache the projection is vanilla HUD ortho
   `ortho(0, texW, texH, 0, 1000, 3000)` + `translate(0,0,-2000)`.
4. Dirty tracking: an identity set of drawn owners; if an owner's state changes between
   frames the cache is invalidated. External invalidation through a supplier.
5. `hudCaching` defaults to **true**.

No general geometry batcher exists in the jar: per-mesh VBOs for models, one stream
buffer per WebOSR quad, no multi-draw. The HUD's "batch" is the framebuffer replay, not a
vertex batcher. [LOCAL]

### 5.2 Our current HUD draw

`java/ojbs-helper/src/OjbsHelper.java`:

- `drawHud(ave)` at L1287-1386: saves ~10 GL states (matrix mode, blend/depth/lighting/
  fog/alpha/texture/cull, texture id, blend src/dst, current colour, line width), pushes
  projection/modelview, sets vanilla ortho + `translate(0,0,-2000)`, draws, then restores
  everything in a `finally`.
- `drawHudContent(avn, int, int)` at L1388+: builds the watermark string and draws two
  translucent panels as immediate `GL11.glBegin(GL_QUADS)` blocks, then calls
  `hudText(fr, ...)` per string. No batching, no caching, no per-frame reuse:
  every quad is a separate immediate draw and every string is re-measured.
- The Rust HUD (`crates/ojbs-hud`) is a software canvas: `draw_module` per module, each
  panel `fill_rounded_rect` + `stroke_rounded_rect` with radius `5.0-7.0 * s`
  (`hud.rs` L207-208, L483-484, L515-516, L552-553, L580`), text via `canvas.draw_text`.

### 5.3 What to change

1. **Add a HUD framebuffer cache** (the one breakpoint-only win, `research/36` §7 #1).
   FBO at display resolution, ortho replay, one blit, 50 ms throttle, dirty flag. In our
   Java helper: hook `avo.a(F)` entry/exit (or our own HUD pass) - bind, draw, unbind, blit.
   Blend exactly `(SRC_ALPHA, ONE_MINUS_SRC_ALPHA, ONE, ZERO)`.
2. **Batch our quads.** Replace per-panel `glBegin/glEnd` with one stream VBO of
   `(x,y,u,v,argb)` vertices and a single `glDrawArrays(GL_TRIANGLES)` per frame; text is
   already one draw per string in MC's renderer, so leave it.
3. **Cache string widths.** `fr.a(text)` is called several times per frame for the same
   strings; memoise per frame.
4. **Match the alpha/state contract.** Our save/restore is good; when the cache lands,
   restore only the blend function the cache expects, not the whole world state.
5. **Move HUD layout to the element model** (§1.4): per-element scale from the option,
   offsets divided by scale, one shared `anchorOrigin` used by renderer and editor.

---

## 6. Assets

Extracted to `%TEMP%\swarm\hud\assets\` (scratch) from
`%USERPROFILE%\.lunarclient\offline\multiver\lunar.jar`. All entries [LOCAL].

### 6.1 HUD-relevant assets

| Path | Source | Size / dims | Used by |
|---|---|---|---|
| `assets/lunar/ui/hud-layout-20x20.png` | jar | 20x20, 387 B | HUD editor button |
| `assets/lunar/icons/features/<mod>-20x20.png` | jar | 20x20 | mod list / HUD editor rows, one per HUD mod (fps, cps, keystrokes, potion_effects, armorstatus, scoreboard, bossbar, action_bar, chat, crosshair, cooldowns, coordinates, direction_hud, memory, clock, ping, server_address, team_view, titles, tab, nametag, tooltip_preview, pvp_info, weather_changer, stopwatch, reach_display, item_counter, item_tracker, inventory_mod, minimap, waila, fov, zoom, ...) |
| `assets/lunar/icons/features/<mod>-52x52.png` | jar | 52x52 | large card icon |
| `assets/lunar/shaders/font.vsh` / `font.fsh` | jar | 259 / 183 B | Lunar's chroma text shader (per-char colour path) |
| `assets/lunar/fonts/roboto-*.ttf`, `raleway-*.ttf` | jar | 14 Roboto + 2 Raleway faces | **Menu/editor chrome only** - the HUD itself uses Minecraft's font (`gfowfcpasbomxa.font()`) |
| `assets/lunar/textures/font/emoji_0..7.png` + `assets/lunar/font/emoji.json` | jar | 8 x 512x512 | chat emoji |
| `assets/lunar/icons/icons.png` | referenced (`lunar:icons/icons.png`) | not in this jar | ping bars, bossbar icons - ships in another asset bundle |
| `assets/minecraft/textures/gui/checkbox.png` | jar | - | checkbox widget |

The HUD textures that matter most are the **feature icons** (one 20x20 + one 52x52 per
mod) and the **font shader**. Everything else on the HUD is procedural: rounded rects,
Minecraft font glyphs, and the vanilla icons texture for boss/ping.

### 6.2 Already in our repo

`java/ojbs-helper/assets/lunar-gui/` already contains `ui/hud-layout-20x20.png`, the
sort/settings icons, menu widget sheets, `ui/components/{hue,alpha}_selector.png`, the
`post/menu_blur.glsl`, and several Apollo button textures. Missing from the repo: the
per-mod feature icon set, the font shader pair, the emoji sheets.

### 6.3 Copy policy

The icons/fonts are Lunar's copyrighted art. Mark them **private-use only**: mirror them
in the local/private build (as this repo already does for `lunar-gui`), never ship them in
a public artifact, and draw original replacements before any release (same rule as
`research/46` §"Needs original art"). Code facts and numbers are what we re-implement.

---

## 7. Our HUD vs Lunar - prioritised delta

References are to files on this machine. `s` = our HUD scale.

| # | Area | Lunar | Ours | Change | Priority |
|---|---|---|---|---|---|
| 1 | HUD cache | FBO + 50 ms throttle + dirty flag + blit (`research/36` §2) | none | Implement the cache around our HUD pass | P0 |
| 2 | Quad batching | per-mesh VBO / one blit; no immediate spam | `OjbsHelper.java` L1407-1419, L1444-1456: `glBegin(GL_QUADS)` per panel | One stream VBO, one draw per frame | P0 |
| 3 | Corner radius | exactly `4.0` if `roundedCorners`, else 0 (`fffhzjqphggrtu#nhqgtclquvcaud`) | `hud.rs` L207-208, L483-484, L515-516, L552-553: `5.0-7.0 * s` fixed | Add `roundedCorners` option, draw 4.0 or 0 | P0 |
| 4 | Theme defaults | panel `0x6F000000`, border `0x9F000000`, thickness 0.5 (`zrdnggrxntpeoa`) | `config.rs` L94-103: panel `[10,12,18,185]`, border `[255,255,255,30]` | Add a "Lunar look" preset with the exact defaults | P1 |
| 5 | Element scale model | `option / guiScale`, offsets `/ scale` (`fffhzjqphggrtu#getScale`, `#ojndarfwxeirsw`) | `hud.rs` L32-43 `module_scale` multiplies global scale; global clamp 0.5..4.0 at L73 | Separate per-element scale from GUI scale; apply offset at resolve | P0 |
| 6 | Text shadow | per-element option, default **true** (`zrdnggrxntpeoa`) | `hud.rs` L210 `option_bool("textShadow").unwrap_or(false)` | Default true; pass to every text draw | P1 |
| 7 | Text alpha floor | `max(alpha,4)` (`nfbzxywytdowxd#omctotdwnnhozj`) | not applied | Clamp in the text helper | P1 |
| 8 | Chroma | `tywpacxvzklnav` + WAVE/SHIFT, per char at `x+y` | none | Add chroma flag/speed/type; evaluate per char | P2 |
| 9 | Single-line baseline | `y + h/1.88 - lineH/2 + 0.5` | our text is v-centred | Match the 1.88 divisor | P2 |
| 10 | Multi-line spacing | `lineHeight + 1`, first line centred with `+1` | `hud.rs` list panels use their own pitch | Match | P2 |
| 11 | Background padding | `+8` (4 per side), text inset 4 (`zrdnggrxntpeoa#lleziywcicyqgt`, `#gduiknfezfdzci`) | variable paddings `4-6 * s` | Use 4 px inset on every side | P1 |
| 12 | Anchors | 10, PAD 2, reach 30, pivot `origin - edgeRate*scale` | `hud.rs` L381 `anchor_origin` (verify the two bottom-centre arms), `PAD` imported from editor L13 | Share one formula with the editor; add pivot math | P1 |
| 13 | Editor undo | 50 grouped by stepId | `editor.rs` L20 `UNDO_DEPTH = 32`, snapshot stack | Raise to 50, coalesce held-arrow nudges | P1 |
| 14 | Editor snapping | centre 5 px, edges 2 px, guides `0xFFD93CFF` | `editor.rs` L137 `snap_value` grid only | Add edge/centre snap + guide lines | P1 |
| 15 | Editor handles | 8x8 gear/X, 5x5 scale `0xFF7FFFD4` | `handle_padding` only, no Lunar handles | Draw the three handles with Lunar geometry/colours | P2 |
| 16 | panelIndex | 3-column grid order, dense renumber, non-zero only | `hud.rs` L419-449 sorts by it; editor does not renumber | Renumber on save | P2 |
| 17 | Scoreboard | full replacement, `0x50000000` header+body, `0x9F000000` border, 15 rows, 2 px inset | `hud.rs` L1052 `draw_scoreboard` draws a text panel | Replace the vanilla sidebar; exact row pitch/inset | P1 |
| 18 | Bossbar | replaces vanilla, 182 wide, TOP_CENTER, scale 0.5..1.5, bar colour | no bossbar module drawing | Add the vanilla-texture path | P2 |
| 19 | Action bar / titles / chat / crosshair / hurt-cam / item physics | full replacement hooks | text only / absent | One module at a time after the framework | P2 |
| 20 | Ping | bars 5x(2x7) from `icons.png`, tiers 150/300/600/1000, width 56 | `hud.rs` L720 `draw_ping` text only | Add the 5-bar icon and tiers | P2 |
| 21 | Potion effects | NORMAL/MINIMAL/VANILLA, dummy entries in editor | `hud.rs` L830 text list | Three renderers + editor dummies | P2 |
| 22 | Armor status | 2 px gap, +4 panel, 2/3 content pad, damage colours | `hud.rs` L735 text list | Icon rows with durability bars | P2 |
| 23 | Keystrokes | layout solver, animated press, compact mode | `hud.rs` L566 fixed block 24*s | Port the solver and the animation float | P2 |
| 24 | Occlusion clipping | panels clip each other (`ervtdafitiwape`) | none | Optional; only if panels overlap | P3 |
| 25 | Assets | feature icons + font shader + emoji | `lunar-gui` has hud-layout and menu icons | Mirror icons privately; recreate for release | P2 |

---

## 8. Build order (recommended)

1. Framework primitives in `ojbs-hud`: `HudSize`, anchor origin + pivot, per-element scale,
   `TextStyle` (colour, shadow, chroma, alpha floor), `RoundedRect` with a 4-segment
   quarter disc, 4 px radius option. Unit tests from the exact formulas in §1.
2. Move every existing module onto the framework; keep visual parity with the current HUD
   as a test baseline.
3. Editor: undo 50 + grouping, edge/centre snap with guides, 8x8/5x5 handles, 250 ms RMB.
4. Java side: stream-VBO quad batch + HUD framebuffer cache (50 ms, dirty flag, blend
   restore), then a `textShadow`-aware text wrapper and alpha floor.
5. Rebuild the vanilla-replacing modules in Lunar's order of visibility: scoreboard,
   ping, potion effects, armor status, keystrokes, bossbar, action bar, titles.
6. Chroma last: per-char WAVE/SHIFT with the exact period `1e10 * f`.

**Acceptance for "1:1 or better"**: for each module, the rendered box at scale 1.0 matches
Lunar's `w x h` within 1 px; the anchor pivot keeps the element pinned at all four corners
while scaling; text baseline is `h/1.88`; panel radius is 4; and a 240 fps capture shows
the HUD redrawn at most 20 times per second with one blit per frame.

---

## 9. Evidence index and limits

**Verified [LOCAL] this session:** `fffhzjqphggrtu` (all methods cited),
`zrdnggrxntpeoa#medjksdegoufvr`, `#lleziywcicyqgt`, `#byqvyzvlcujzfd`,
`#gduiknfezfdzci`, `clbimfktwznkot#czasxetncmkyzp`, `#fadmuljlnppxqy`,
`#lelzjeaxltsbhx`, `#hxujykazicdfho`, `#ialrmsnsulksru`, `#qqdoizhkoryule`,
`guqxwzteavxnzn#ltyvxytqqtzvaz`, `#xnktffnoeosaid`, `#dkqshrhgnsbxeq`,
`#sbhnshmszcvkzy`, `pvwphlfjzuztll#anchorOriginX/Y`, `#scalePivotX/Y`, `#edgeRateX/Y`,
`#fromMouse`, `pzcrjembbczauf`, `vcpaphjctnfutn` fields, the FPS/CPS/PING/REACH/
COORDINATES/POTION/ARMOR/SCOREBOARD/BOSSBAR element classes, `wopwowcpwtdbjs#ysaztgikjydwaj`
and its layout helpers, `xcdlploxmymghb` constants, `gtsytwlbifmrwl` colour defaults,
`ifirnvugklvfem` constants (8/5/2/3/50/250), and every asset in §6.1.

**Limits.**
- The jar is a slice (19,499 of ~32,174 classes): some named modules have no element body
  here (§2).
- `panelIndex` draw-order use is unresolved: no sort exists in the draw path, but the
  registry order itself was not proven to be insertion order. [INFERRED]
- Occlusion tie-breaks and the exact `ervtdafitiwape` alpha constants
  (`0x40000000`, `0x34000000`) were not fully read.
- Vanilla/Minecraft classes are not in this extraction; the vanilla HUD call sites come
  from `research/25` §2.7.
