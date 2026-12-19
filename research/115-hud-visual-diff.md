# 115 - HUD visual diff: Lunar's real HUD vs ours

Date: 2026-12-19. Audit worker in `ojbs-lunarclient making`, read-only.
One new file, this one. No `crates/`, `java/` or existing `research/*.md` was modified.
Nothing was built or launched. Scratch crops were written to `%TEMP%\swarm\huddiff\`.

Tags: `[LOCAL]` = read in this tree, in the local Lunar install, or in a local capture;
`[WEB]` = fetched page (URL + date); `[INFERRED]` = reasoned from evidence, premises stated.

The owner says the in-game HUD is not Lunar's. That is correct. The parity matrix
(`research/82`) already scored 0 elements FULL; this file turns that score into a
pixel-level diff against **Lunar's real HUD**, not against our own assumptions.

---

## 0. Verdict - why it does not look Lunar yet

Short version: the panel primitives are Lunar's, but the HUD around them is not.

1. **Everything is drawn at half of Lunar's on-screen size.** We render into a raw
   framebuffer ortho and still divide the element scale by the Minecraft GUI scale.
   Lunar renders inside the GUI-scaled overlay and divides by its HUD-scale option
   (default 2). At GUI scale 2 ours is 0.5 where Lunar is 1.0. Text cells measure
   ~4 raw px in `hud.png`; Lunar's are ~8 raw px. `[LOCAL]` screenshot, `[INFERRED]`
   from `GuiIngameForgeMixin` + `hudGetScale`.
2. **Ours is a wall of 23 simultaneous panels; Lunar's default HUD is sparse and
   mostly chromeless.** Every one of our 23 base elements is enabled, every one has
   a background and a text shadow, and they are stacked down both screen edges.
   The owner's real Lunar profile turns backgrounds off for almost everything
   (`FPS.json`, `CPS.json`, `PING.json`, `POTION_EFFECTS.json`, ...). `[LOCAL]`
3. **The anchors and offsets are invented.** FPS sits top-right in ours; Lunar's
   FPS is top-left at about (0, 28). CPS is bottom-left in ours; top-left in Lunar.
   Armor status is top-left in ours; bottom-right in Lunar. Scoreboard is top-right
   in ours; middle-right in Lunar. `[LOCAL]` defaults table vs real profile JSONs.
4. **The chip is 8 px too small in each axis.** Lunar adds 8 px to the text width
   and height when the background is on (`method14`/`method15`). Our measurement
   returns the bare text size, so text overflows the panel by 4 px on the right and
   the bottom and the panel is 9 px tall instead of 17. `[LOCAL]` code, `[INFERRED]`
   for the overflow.
5. **Text is left-aligned, auto-sized and bracket-less.** Lunar centres text in a
   fixed box (FPS 56x18, ping 56x18, CPS 56x18, reach 65x18, day 46x18), and its
   `brackets` option defaults to true. We only implement brackets for ping.

If the owner saw the **external overlay** instead of the in-game helper HUD, the
verdict is worse, not better: it draws module text with Consolas Bold from
`C:\Windows\Fonts\consolab.ttf`, not Minecraft's bitmap font, and it enables the
same 23 modules. `[LOCAL]` `ojbs-hud.exe --check`.

---

## 1. Evidence base

### 1.1 Lunar's real HUD - read from Lunar's own code and install

Framework classes, `%TEMP%\swarm\web\Lunar-Client-Reversal\src\reference\java\...` `[LOCAL]`:

| Claim | Citation |
|---|---|
| Anchor enum order and edge padding 2, bottom-centre reach 30 | `HudAnchor.java:6-19` |
| Anchor origin and growth direction per anchor | `HudAnchor.java:74-118` |
| Element scale = scale option / HUD scale | `HudElementBase.java:92-95` |
| Position resolves as `anchorOrigin(anchor, screen/scale, size) + x/scale` | `HudElementBase.java:141-149` |
| x/y saved as `x*2`, `y*2`, scale, position | `HudElementBase.java:167-176` |
| Background/brackets/static width/height toggles | `TypedHudRenderer.java:215-227` |
| Defaults: text `-1`, bracket `-1`, panel `1862270976` (0x6F000000), border `-1627389952` (0x9F000000), thickness `0.5` | `TypedHudRenderer.java:245-257` |
| Background adds 8 px to width and height | `TypedHudRenderer.java:406-414` |
| Row pitch is font height + 1 | `TypedHudRenderer.java:444` |
| Single-line baseline `h/1.88 - fontH/2 + 0.5` | `TypedHudRenderer.java:480` |
| Alignment LEFT/CENTER/RIGHT, 4 px text inset when background on | `TypedHudRenderer.java:495-500` |
| Row layout starts at 6, width = max row + 6, height = sum + 6, text at +3 | `HudRowLayout.java:50-68` |
| HUD renders inside the GUI-scaled overlay, after an extra `LcuiScreen.getScale()` push | `v1_8/mixin/GuiIngameForgeMixin.java:88-96` |
| HUD scale = HUD-scale option x UI scale | `LcuiScreen.java:325-327` |
| Text component pushes, scales, draws bitmap text, pops | `TextHudComponent.java:184-195` |

The owner's real Lunar install, `%USERPROFILE%\.lunarclient\settings\game\Default\mods\` `[LOCAL]`:

| Element | Real values |
|---|---|
| FPS | enabled, scale 1.05, textShadow false, background false, x -0.1, y 27.9, topLeft |
| CPS | enabled, scale 1.09, textShadow false, background false, x 51.68, y 27.82, topLeft |
| PING_HUD | background false |
| POTION_EFFECTS | background false, textShadow false, scale 0.78 |
| ARMORSTATUS | x 0.5, bottomRight; protection child background false |
| KEYSTROKES | W(19,0) A(0,1) S(19,1) D(38,1) SPACE(0,2) MOUSE1(0,3) MOUSE2(28.5,3), all topLeft |
| COORDINATES | disabled by the owner; every child background false |
| CLOCK, MEMORY, REACH, COMBO, DAY_COUNTER, ITEM_COUNTER, SERVER_ADDRESS, PLAYTIME, POTION_COUNTER, MOMENTUM, WAILA, SATURATION child, PVP_INFO children | background false |

Lunar text formats, `en_US.json` `[LOCAL]`:

- FPS: `"fps": "$0 FPS"`, `"reverse": "FPS: $0"` (lines 586-587).
- Keystrokes labels: `LMB`, `RMB`, `Forward`, `Left`, `Back`, `Right`, `Jump` (551-560).
- Day counter: `$0 Day` / `$0 Days` (264-265).
- Memory: `Mem: $0` (397).

Official Apollo docs `[WEB]`, fetched 2026-12-19:

- `https://lunarclient.dev/apollo/developers/mods/fps` - FPS options include
  `TEXT_SHADOW` default **true**, `BRACKETS` default **true**, `BRACKET_COLOR`
  default `#FFFFFFFF`.
- `https://lunarclient.dev/apollo/developers/mods/coordinates` - `BACKGROUND`
  default true, `BORDER` default false, `BORDER_THICKNESS` 0.5,
  `BACKGROUND_COLOR` `#6F000000`, `BORDER_COLOR` `#9F000000`.
- `https://www.lunarclient.com/news/the-best-hud-setup-for-lunar-client` - the
  HUD editor is where elements are dragged/scaled; the shipped look is the point.

Design tokens, `research/112-lunar-design-language.md:93-114` `[LOCAL]`:
`hud.panel 0x6F000000`, `hud.border 0x9F000000`, `hud.text 0xFFFFFFFF`,
`hud.scoreboard 0x50000000`, `hud.key-cap 0x6F000000`, `hud.key-pressed 0x6FFFFFFF`,
`hud.key-text-pressed 0xFF000000`, `hud.ping-icon 0xFF00FF1B`; "Minecraft's bitmap
font inside the game HUD".

### 1.2 Our HUD

Code, `java/ojbs-helper/src/OjbsHelper.java` `[LOCAL]` (method names are stable;
line numbers drifted while this audit ran - another worker is editing the file):

| Claim | Location |
|---|---|
| 70 elements, 23 base elements all enabled | `HUD_ELEMENT_COUNT`, static init block |
| Every element: align LEFT, background true, shadow true, rounded true | static init |
| Anchors/offsets 14,14 / 14,50 / ... down each edge | `hudApplyDefaults` table |
| Scale divides by the GUI scale | `hudGetScale(int)` |
| Element rect = position x scale | `hudLayoutElement` |
| 4 px text inset with background; h/1.88 single line; +1 row pitch | `hudDrawLines` |
| Panel width/height = text width/height, no +8 | `hudMeasureFinish` |
| Panel + border + per-element body | `hudDrawElementBody` |
| Ping is the only element with a bracket option | `hudMeasureElement` case 7 / `hudDrawPing` |

Live capture, `%TEMP%\ojbs-live-test\` `[LOCAL]`:

- `hud.png`, 854x480, captured 2026-12-19 00:28 through PrintWindow (window title bar
  included in the image), GUI scale 2 (854 -> 427 scaled).
- `state-1224.json`: fps 25, ping -1, server AstralMC, sidebar `AstralMC | Hub`.
- `summary.txt`: 7 of 8 assertions pass; the failing one is exactly the HUD look:
  `[FAIL] hud palette pixels - accent 8 px (need >= 80), family 2722 px (need > 200)`.
- Crops at 4x/8x in `%TEMP%\swarm\huddiff\`: `tl.png`, `tr.png`, `br.png`, `bl.png`,
  `tl8.png`, `tr8.png`, `br8.png`.

---

## 2. Reference: Lunar's real HUD per element

Sizes and defaults are Lunar's own; the anchor column is the constructor default
(`research/56` §2 table, cross-checked against the element classes and the real
profile where the owner has saved a position).

| Element | Anchor (Lunar) | Default size | Panel / border / shadow | Text |
|---|---|---|---|---|
| FPS | TOP_LEFT | 56x18 (50..62 x 10..22) | bg true in code; **false in owner profile**; border off; shadow true in code, **false in profile**; brackets true | `120 FPS` or `FPS: 120`; centred |
| CPS | TOP_LEFT | 56x18 | bg false in profile, shadow false | `12 CPS`; separator line 1x9 between L/R |
| PING | TOP_LEFT | 56 x 10/18/28 | bg false in profile; brackets true | 5 bars, then `[17 ms]` |
| COORDINATES | TOP_LEFT | text | bg false in profile; border false; 0.5; shadow true | `X: .., Y: .., Z: ..` + biome/direction/chunks children |
| POTION_EFFECTS | MIDDLE_LEFT | scale 0.78 | bg false, shadow false | icon + name + amplifier + duration per row |
| ARMORSTATUS | BOTTOM_RIGHT | items | bg false; border false | item icons, count, durability bars |
| KEYSTROKES | TOP_LEFT | 18x18 keys | key cap `0x6F000000`, pressed `0x6FFFFFFF`; border 1; radius 4 | white glyph, black when pressed, no shadow |
| SCOREBOARD | MIDDLE_RIGHT | rows | header+body `0x50000000`; border off; shadow false | rows from bottom, 2 px inset |
| CLOCK | (unset -> 0,0) | text | per profile | 12-hour + AM/PM |
| DIRECTION_HUD | TOP_CENTER | 280 wide | bg/border `0x6F000000`/`0x9F000000` | compass strip, marker, marker value |
| POTION_COUNTER | TOP_CENTER (0,62) | 56x18 | bg false | potion count |
| DAY_COUNTER | TOP_CENTER | 46x18 | bg false | `N Day`/`N Days` |
| ITEM_COUNTER | TOP_LEFT | icon+text | bg false | held item icon + count |
| MEMORY | TOP_RIGHT | text | bg false | `Mem: 512/2731 MB` |
| REACH_DISPLAY | TOP_LEFT | 65x18 | bg false | reach value |
| COMBO | text | text | bg false | combo count |
| SERVER_ADDRESS | TOP_LEFT | 56x18 | bg false | server icon + address |
| BOSSBAR | TOP_CENTER (0,1) | 182 wide | bar colour | boss text |
| SATURATION | vanilla hunger child | - | - | overlay tint `0xFFFFC600` |
| ACTION_BAR / TITLES | vanilla slots | - | - | moved/scaled, not panels |

Framework numbers: pad 2 from the screen edge; rows +1; text inset 4 with a
background; panel +8 in both axes.

---

## 3. Our HUD as captured - element by element

What `hud.png` actually shows (854x480, GUI scale 2). All of it is drawn at roughly
half the size of Lunar's equivalent because of the scale path in §4 P0-1.

| Our element | Anchor/offset in our defaults | What is on screen | Lunar counterpart |
|---|---|---|---|
| watermark (0) | TOP_LEFT 14,14 | blue `ojbs` text, accent `0xFF4E96FF` | **none - Lunar has no watermark** |
| clock (1) | TOP_LEFT 14,50 | 12-hour time, tiny chip | CLOCK, no anchor default |
| cps (2) | BOTTOM_LEFT 20,20 | `N CPS` chip over chat | CPS, top-left in Lunar |
| keystrokes (3) | BOTTOM_RIGHT 24,24 | 18 px key boxes at 0.5 -> 9 px, pressed white | KEYSTROKES, top-left, per-key positions |
| coordinates (4) | TOP_LEFT 14,86 | one long clipped line incl. `C:` chunks and signed pitch | COORDINATES, top-left, children |
| direction (5) | TOP_LEFT 14,122 | compass strip squeezed to auto width | DIRECTION_HUD, top-center 280 px |
| fps (6) | TOP_RIGHT 14,14 | `N FPS` chip | FPS, top-left ~ (0,28) |
| ping (7) | TOP_RIGHT 14,50 | green bars + `N ms` chip | PING, top-left, bracketed |
| armor-status (8) | TOP_LEFT 14,158 | icons/list at top-left | ARMORSTATUS, bottom-right |
| potion-effects (9) | TOP_LEFT 14,194 | `Potions: N` | POTION_EFFECTS, middle-left, effect rows |
| saturation (10) | TOP_LEFT 14,250 | `Sat: .. Food: ..` chip | child of the hunger bar |
| potion-counter (11) | TOP_LEFT 14,286 | duplicate potion count | POTION_COUNTER, top-center 0,62 |
| day-counter (12) | TOP_LEFT 14,322 | `Day: N` | DAY_COUNTER, top-center 46x18 |
| server-address (13) | TOP_RIGHT 14,86 | address text | SERVER_ADDRESS, top-left |
| memory (14) | TOP_RIGHT 14,122 | `Mem: ..` | MEMORY, top-right |
| playtime (15) | TOP_RIGHT 14,158 | session timer | PLAYTIME |
| velocity (16) | BOTTOM_LEFT 20,56 | `Vel: ..` | MOMENTUM |
| reach (17) | BOTTOM_LEFT 20,88 | reach text | REACH_DISPLAY, top-left |
| scoreboard (18) | TOP_RIGHT 14,194 | second scoreboard panel; vanilla sidebar already at right | SCOREBOARD, middle-right, replaces vanilla |
| staff_list (19) | BOTTOM_RIGHT 24,160 | tab-list names as a panel over the held item | **none - TAB is a vanilla overlay** |
| item-counter (20) | BOTTOM_LEFT 20,120 | held item chip | ITEM_COUNTER, top-left |
| xp_bar (21) | BOTTOM_LEFT 20,152 | 80 px bar + level over chat | **none - vanilla XP bar** |
| food_bar (22) | BOTTOM_LEFT 20,184 | 80 px bar + food over chat | **none - vanilla hunger bar** |

Measured from the crops `[LOCAL]`:

- Glyph cap height ~3.5-4 raw px (8x crop: ~28-32 px tall glyphs). Lunar at the same
  GUI scale: ~8 raw px. Vanilla chat in the same screenshot: ~16 raw px.
- Chips are ~9 raw px tall before scaling, ~4.5 px after. Lunar's background is
  font height + 8 = 17 units, ~17 raw px at net scale 1.
- Text starts 4 px into the panel and runs past the right edge by about the same
  amount; the coordinate line visibly clips (`Z: -1?1.4?`).
- Every element has a panel; in the real Lunar profile almost none do.
- No brackets on FPS/CPS/coordinates; Lunar's default is brackets on when the
  background is off.
- Left-aligned text in ragged-width chips; Lunar centres in fixed boxes.

---

## 4. Ranked differences with exact fixes

Priority: P0 = the owner looks at it and says "that is not Lunar"; P1 = same
element, wrong look; P2 = polish; P3 = editor/menu chrome.
Fixes are in `java/ojbs-helper/src/OjbsHelper.java` unless named otherwise.
Line numbers are from this checkout at read time and may have moved; the method
name is the stable address.

### P0

**P0-1 - HUD drawn at half Lunar's size.**
Evidence: `hudGetScale(int)` returns `hudElementScale[i] / mcScale` (0.5 at GUI
scale 2) while the HUD is drawn in a raw framebuffer ortho (`drawHudFrame`: 
`glOrtho(0, sw, sh, 0, ...)`). Lunar draws inside the scaled overlay
(`GuiIngameForgeMixin.java:88-96`) and divides by the HUD scale only
(`HudElementBase.java:92-95`, `LcuiScreen.java:325-327`), so its net on-screen
scale is `1.0` at GUI scale 2. `[LOCAL]` code + capture, `[INFERRED]` net scale.
Fix: in `hudGetScale(int)`, convert to raw space explicitly:
`float lunarHudScale = 2.0f;` then
`s = hudElementScale[i] * gui / lunarHudScale;` and for the Minecraft-scale
branch `s = gui / lunarHudScale;` (`gui` already resolves to the MC scale when
unset). Do not change the anchor math: origin is already in raw px.
Lunar ref: `HudElementBase.java:92-95`, `TypedHudRenderer.java:307-308`.

**P0-2 - 23 elements enabled by default.**
Evidence: `hudElementEnabled[i] = true` for every i in the static init, then only
23..69 are disabled. Lunar enables a sparse set; per Apollo docs FPS and CPS are
`ENABLED` default false, coordinates true; the owner's profile has FPS/CPS
explicitly on and backgrounds off everywhere else. `[LOCAL]`
Fix: replace the blanket true in the static init with a per-id default table
matching Lunar's defaults (at minimum: `fps`, `cps`, `ping`, `keystrokes`,
`coordinates`, `armor-status`, `potion-effects`, `scoreboard`, `clock` on;
`watermark`, `staff_list`, `xp_bar`, `food_bar`, `saturation`, `potion-counter`,
`day-counter`, `memory`, `playtime`, `server-address`, `direction`, `velocity`,
`reach`, `item-counter` off until the user enables them). Mirror the same table
in `crates/ojbs-core/src/modules.rs` (`default_enabled`), which the Java defaults
claim to mirror.
Lunar ref: real `Default/mods/*.json`, `research/56` §2.

**P0-3 - Anchors and offsets are invented.**
Evidence: `hudApplyDefaults` puts FPS top-right (14,14), CPS bottom-left (20,20),
armor top-left (14,158), scoreboard top-right (14,194), potion effects top-left,
potion counter top-left, day counter top-left ... Lunar's real anchors are in §2.
The overlay's own Lunar importer agrees and prints the correct mapping:
`fps: TopRight (14, 14) -> TopLeft (0, 28) x1.05`,
`cps: BottomLeft (20, 20) -> TopLeft (52, 28) x1.09`,
`armor-status: TopLeft (14, 158) -> BottomRight (1, 0)`,
`potion-effects: TopLeft (14, 194) -> TopLeft (0, 0) x0.78`.
`[LOCAL]` `ojbs-hud.exe --import-lunar --dry-run`.
Fix: rewrite the `hudApplyDefaults` table so each id takes Lunar's real anchor
and the owner-profile offset where one exists (FPS -0.1,27.9; CPS 51.68,27.82;
armor 0.5,bottomRight; keystrokes per-key; potion effects middleLeft; scoreboard
middleRight; direction topCenter; potion counter topCenter 0,62; day counter
topCenter; ping topLeft). Same change in `modules.rs` `default_anchor`/`dx`/`dy`.
Lunar ref: §2 table, `HudAnchor.java:6-19`.

**P0-4 - Watermark is not a Lunar element.**
Evidence: element 0 is `watermark`, drawn as `ojbs` in `ACCENT 0xFF4E96FF`
(`hudMeasureElement` case 0, `hudDrawLines`). Lunar has no watermark module in
`en_US.json`, `Default/mods.json` or the element inventory. `[LOCAL]`
Fix: disable element 0 by default in the static init (part of P0-2) or delete it
from `hudElementIds`; never draw it in the Lunar layout. If a client badge is
wanted, it must be an opt-in module, not part of the default HUD.

**P0-5 - Panel is 8 px too small in each axis.**
Evidence: `hudMeasureFinish` sets `hudElementContentWidth = maxLineWidth` and
`hudElementContentHeight = n * fr.a + n`; `hudDrawElementBody` draws the panel at
that width/height; `hudDrawLines` starts text at `x + 4`. Lunar adds 8 to width
and height whenever the background is on (`TypedHudRenderer.java:406-414`).
`[LOCAL]` code, `[INFERRED]` overflow from the 4 px inset.
Fix: in `hudMeasureFinish(avn, int)`, after the line widths are known, add
`if (hudElementBackground[i]) { hudElementContentWidth += 8; hudElementContentHeight += 8; }`
(or add the padding in `hudLayoutElement` before storing the rect). Keep the
4 px text inset in `hudDrawLines`.
Lunar ref: `TypedHudRenderer.java:406-414`, `HudRowLayout.java:50-68`.

**P0-6 - Alignment and box sizing.**
Evidence: `hudElementAlign[i] = HUD_ALIGN_LEFT` for all; widths are auto. Lunar's
alignment default is CENTER in a fixed element box (56x18 for FPS/CPS/PING,
65x18 reach, 46x18 day, etc.), and `backgroundWidth`/`backgroundHeight` are
explicit options. `[LOCAL]` `TypedHudRenderer.java:228-239, 382-384, 495-500`.
Fix: default `hudElementAlign` to `HUD_ALIGN_CENTER` in the static init and give
each element its Lunar default size in the measure switch (FPS/CPS/PING 56x18,
reach 65x18, day 46x18, potion counter 56x18, ...). Honour
`staticBackgroundWidth/Height` as `backgroundWidth/Height` options.
Lunar ref: `TypedHudRenderer.java:228-239`.

### P1

**P1-7 - Background on every element.** Static init sets `hudElementBackground[i] = true`
for all 70. The owner's Lunar profile sets background false for nearly every element.
Fix: seed per-element background defaults from Lunar's mod JSON/`research/56` §2;
keep `background` an option, default false where Lunar is false. Lunar ref:
`TypedHudRenderer.java:215-218`.

**P1-8 - Text shadow on every element.** Static init sets `hudElementShadow[i] = true`.
Lunar's profile has textShadow false for FPS, CPS, POTION_EFFECTS and SCOREBOARD.
Fix: per-element defaults from the profile; keep the option. Lunar ref:
`TypedHudRenderer.java:241-244`.

**P1-9 - Brackets missing outside ping.** `hudMeasureElement` case 7 is the only
bracket implementation (`brackets && !background`). Lunar's `brackets` option is
part of the typed renderer and defaults true (Apollo FPS/CPS docs). Fix: add a
shared bracket wrapper in `hudMeasureElement` (or `hudAddLine`) for the typed text
elements, honouring the bracket colour option, drawn only when the background is
off. Lunar ref: `TypedHudRenderer.java:219-221, 426-435`; `[WEB]` FPS docs.

**P1-10 - Non-Lunar elements are enabled and visible.** `staff_list`, `xp_bar`,
`food_bar`, `saturation`, `potion-counter`, `day-counter`, `memory`, `playtime`,
`server-address`, `velocity`, `reach`, `item-counter`, `direction`, `clock` are
all on in the capture. Several duplicate vanilla HUD or Lunar elements. Fix:
P0-2 table; keep the ones Lunar enables by default and hide the rest.

**P1-11 - Element anchors wrong individually.** Even with P0-3, these need
explicit attention because the body draws at the anchor: armor-status
(`hudDrawArmorStatus`) must be BOTTOM_RIGHT, scoreboard (`hudDrawScoreboard`)
MIDDLE_RIGHT, potion effects MIDDLE_LEFT, direction TOP_CENTER, potion/day
counters TOP_CENTER. Lunar ref: §2.

**P1-12 - Ping geometry and text.** `hudDrawPing` draws 2x14 bars at 4 px pitch;
Lunar draws five bars 2x7 on a 2 px pitch inside a 2x group, then the text. Our
text is `Nms`; Lunar is bracketed with a space. Fix `hudDrawPing` bar height/pitch
and the text format. Lunar ref: `research/56` §2 row PING; `HUD_PING_BARS_*`.

**P1-13 - Keystrokes not option-driven.** `hudDrawKeystrokes` hard-codes
`HUD_PANEL_COLOR`/`HUD_BORDER_COLOR` and only supports COMPACT/FULL. Lunar has
per-key options: box size, border thickness, background, pressed background,
pressed text colour, fade delay, arrows, show/hide each group, mouse tracker. Fix:
read the element options in `hudDrawKeystrokes`/`hudKeyBox` (background,
pressedBackground, pressedText, borderThickness, boxSize, fadeDelay) and add the
mouse tracker row. Lunar ref: `KeyWidget` defaults in `research/56` §3.3.

**P1-14 - Potion effects content.** Ours is `Potions: N`; Lunar lists each effect
with icon, name, amplifier and duration (blinking under 10 s). Fix
`hudPotionLines` to emit one row per effect with the icon and `m:ss`, and make
`potion-counter` count healing potions in the inventory, not active effects.
Lunar ref: `en_US.json` POTION_EFFECTS, `research/56` §2 row 5.

**P1-15 - Armor status shape.** Ours is a text/icon list anchored top-left; Lunar
is bottom-right with protection + bars children, item count, damage overlay,
hotbar anchor. Fix `hudDrawArmorStatus` and its defaults. Lunar ref:
`research/56` §2 row ARMORSTATUS.

**P1-16 - Coordinates format.** Ours always appends chunk coords and a signed
pitch; Lunar has separate children (X/Y/Z/C/direction/biome) with per-segment
colours and defaults that differ (owner disables Z/C/direction/biome). Fix
`hudMeasureElement` case 4 to follow the child options and Lunar's string order.
Lunar ref: `research/56` §3.4.

**P1-17 - Scoreboard duplication.** Our scoreboard element draws at top-right
while the vanilla sidebar is already drawn at the right; Lunar's SCOREBOARD
modifies the vanilla sidebar in place (middle-right, 0x50000000, shadow off,
`lockToVanillaPosition`). Fix `hudDrawScoreboard` to take over/merge the vanilla
position instead of drawing a second copy, or disable it by default until it
does. Lunar ref: `TypedHudRenderer`/`research/56` §2 row 7.

**P1-18 - Tab/staff list drawn as a HUD panel.** `staff_list` renders tab names
at bottom-right over the held item. Lunar's TAB is a vanilla overlay, not a HUD
element. Fix: disable `staff_list` by default; if kept, anchor it where the
vanilla tab list is and draw only when TAB is open. Lunar ref: `en_US.json` TAB.

**P1-19 - Chat element overlaps chat.** `chat` defaults to BOTTOM_LEFT 20,200
which lands in the vanilla chat area. Lunar's CHAT replaces vanilla chat, it is
not a second panel. Fix: either port the chat replacement or disable the element
by default. Lunar ref: `research/29`, `research/56` §2 CHAT row.

### P2

**P2-20 - Per-element scale profile not applied.** Even after P0-1, Lunar's owner
profile uses FPS 1.05, CPS 1.09, POTION_EFFECTS 0.78. Seed `hudElementScale` from
the profile.
**P2-21 - Border default/thickness per element.** Global border is off (matches
Lunar's default), thickness 0.5 and colour 0x9F000000 match; keep. Ping and
direction expect a border option.
**P2-22 - Row spacing and baseline.** Ours uses `n * lineH + n` and `h/1.88`;
Lunar uses +1 per row and the same single-line baseline, so this is already
right - keep it and do not "fix" it into a different formula.
**P2-23 - Direction HUD is text-only.** Lunar draws a marker triangle, a marker
value and teammate/waypoint markers. Add the marker texture from
`assets/lunar-gui/markers/`.
**P2-24 - Ping colours.** Our tier/dynamic colours exist but text colour is the
element colour; apply `hudPingNumberColor` to the ping text.
**P2-25 - Chroma path.** Implemented (alpha floor, wave/shift), but only exercised
when an element enables it; no default element does.

### P3

**P3-26 - Menu chrome.** `menu.png` shows Lunar-ish tabs and cards, but the card
fills are large flat slate-blue/grey areas; Lunar's glass language is
`#E2E2E2` at 12.5% over the world with a Raleway face and a blue underline for
the active tab (`research/112` §1.1). Fix in `java/ojbs-helper/src/OjbsScreen.java`
(the HUD tab) and the Rust editor if the overlay menu is meant to match.
**P3-27 - HUD editor handles.** No scale handle in either editor
(`research/82` §0). Lunar's handle is 5x5 at `0xFF7FFFD4` with a 0.5 dead zone.

---

## 5. External overlay - if that is what the owner saw

The external `ojbs-hud` overlay is a separate process drawing into its own
window, so it does not appear in `hud.png` (a PrintWindow capture of the game
only). If the owner looked at it, the style is further from Lunar than the helper:

- `ojbs-hud.exe --check` reports `font: C:\Windows\Fonts\consolab.ttf` and 23
  modules on (`watermark`, `clock`, `cps`, `keystrokes`, ... `food_bar`). `[LOCAL]`
- Module text goes through `canvas.draw_text` (`hud.rs:1112-1114`), i.e. the
  primary system TTF, not Minecraft's bitmap font. Lunar's in-game HUD uses the
  bitmap font (`lunar_fonts.rs:3-8`, `research/112`).
- The editor/chrome does use the extracted Lunar faces, Raleway ExtraBold and
  Roboto Regular (`lunar_fonts.rs:14-30`), at 13 px (`LABEL_PX`/`VALUE_PX`).
- Panel defaults are Lunar's (`hud_style.rs:13-26`: 0x6F000000, 0x9F000000,
  radius 4, pad 4, shadow on, border off), so the overlay's *panel* is closer
  than its *font*.
- The overlay's Lunar importer knows the correct anchors (§4 P0-3), so the data
  model is ahead of the defaults.

If the owner's screenshot is the overlay, P0-1/P0-5/P0-6 do not apply; instead the
P0 is "TTF instead of bitmap font" and the same default-wall P0-2/P0-3. We cannot
tell from the artifacts which HUD was seen: no overlay capture exists in
`%TEMP%`. `[LOCAL]` negative finding.

---

## 6. Top-20 fix list

1. `hudGetScale(int)` - multiply by the MC GUI scale and divide by Lunar's HUD scale 2 (P0-1).
2. Static init - enable only Lunar's default elements; disable `watermark`, `staff_list`, `xp_bar`, `food_bar` (P0-2, P0-4).
3. `hudApplyDefaults` - Lunar anchors and owner-profile offsets for all 23 base ids (P0-3).
4. `hudMeasureFinish` - add 8 px to width/height when the background is on (P0-5).
5. Static init - alignment CENTER, not LEFT (P0-6).
6. `hudMeasureElement` - Lunar fixed element sizes (56x18 FPS/CPS/PING, 65x18 reach, 46x18 day, ...) (P0-6).
7. Static init - background false per Lunar profile, not true for all (P1-7).
8. Static init - shadow false for FPS/CPS/POTION_EFFECTS/SCOREBOARD (P1-8).
9. `hudMeasureElement` - shared bracket option/rendering, default true, bracket colour (P1-9).
10. `hudDrawPing` - 2x7 bars on a 2 px pitch, bracketed `[N ms]` text (P1-12).
11. `hudDrawKeystrokes`/`hudKeyBox` - read per-key options; add mouse tracker (P1-13).
12. `hudPotionLines` - effect rows with icon, name, amplifier, duration (P1-14).
13. `hudDrawArmorStatus` - bottom-right, protection + bars children, counts (P1-15).
14. `hudMeasureElement` case 4 - coordinates children and Lunar string order (P1-16).
15. `hudDrawScoreboard` - merge into the vanilla sidebar at middle-right, shadow off (P1-17).
16. `staff_list` - disable or move to the vanilla tab-list slot (P1-18).
17. `chat` element - disable until it replaces vanilla chat (P1-19).
18. `hudElementScale` - seed FPS 1.05, CPS 1.09, POTION_EFFECTS 0.78 (P2-20).
19. `hudDrawDirection` - marker triangle/value and teammate markers (P2-23).
20. `OjbsScreen` HUD tab - Lunar glass palette, not flat slate cards (P3-26).

Plus the mirror change in `crates/ojbs-core/src/modules.rs` for every default
(enabled, anchor, dx/dy, background, shadow) so the Java helper and the Rust
overlay cannot drift back apart.

---

## 7. Claims ledger (machine-checkable subset)

Every row is either directly read or explicitly inferred.

| id | claim | tag | evidence |
|---|---|---|---|
| k1 | Lunar panel `0x6F000000`, border `0x9F000000`, thickness 0.5 | LOCAL | `TypedHudRenderer.java:252-262` |
| k2 | Lunar background adds 8 px width and height | LOCAL | `TypedHudRenderer.java:406-414` |
| k3 | Lunar row pitch is font height + 1 | LOCAL | `TypedHudRenderer.java:444` |
| k4 | Lunar alignment default CENTER | LOCAL | `TypedHudRenderer.java:382-384, 495-500` |
| k5 | Lunar keystrokes pressed `0x6FFFFFFF`, black text | LOCAL | `research/56` §3.3; `research/112:105-107` |
| k6 | Lunar FPS profile scale 1.05, bg false, shadow false | LOCAL | `%USERPROFILE%\.lunarclient\settings\game\Default\mods\FPS.json` |
| k7 | Lunar CPS profile scale 1.09, bg false, shadow false | LOCAL | `...\mods\CPS.json` |
| k8 | Lunar potion effects scale 0.78, bg false, shadow false | LOCAL | `...\mods\POTION_EFFECTS.json` |
| k9 | Lunar armor status bottomRight | LOCAL | `...\mods\ARMORSTATUS.json` |
| k10 | Lunar keystroke key positions W(19,0) A(0,19) S(19,19) D(38,19) | LOCAL | `...\mods\KEYSTROKES.json` |
| k11 | Lunar FPS text `$0 FPS` / `FPS: $0` | LOCAL | `en_US.json:586-587` |
| k12 | Apollo brackets default true | WEB | `lunarclient.dev/apollo/developers/mods/fps`, 2026-12-19 |
| k13 | Our scale is `elementScale / mcGuiScale` | LOCAL | `OjbsHelper.hudGetScale(int)` |
| k14 | Our panel size has no +8 padding | LOCAL | `OjbsHelper.hudMeasureFinish(avn,int)` |
| k15 | Our text is left-aligned and backgrounded by default | LOCAL | `OjbsHelper` static init |
| k16 | Our HUD text is ~4 raw px at GUI scale 2 | LOCAL | `hud.png` + 8x crops |
| k17 | Lunar net HUD scale at GUI scale 2 is 1.0 | INFERRED | from k13 premises: Lunar scale 0.5 in GUI space x gui 2; `GuiIngameForgeMixin.java:88-96`, `HudElementBase.java:92-95` |
| k18 | Overlay module text uses Consolas Bold TTF | LOCAL | `ojbs-hud.exe --check`; `hud.rs:1112-1114` |
| k19 | Overlay importer maps fps to TopLeft(0,28)x1.05 | LOCAL | `ojbs-hud.exe --import-lunar --dry-run` |
| k20 | No overlay screenshot exists in the temp artifacts | LOCAL | directory scan of `%TEMP%\ojbs*` / `%TEMP%\swarm\hud*` |

Disagreement found and recorded: `research/56:395` quotes the FPS profile as
`x -0.1, y 27.9`; the overlay importer prints `TopLeft (0, 28)`. Both are the same
value rounded differently by the importer; the JSON is authoritative.
