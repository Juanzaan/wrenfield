---
name: lunar-design
description: Use when designing or reviewing any UI for Lunar One - HUD, mod menu, launcher, chat, cosmetics - to match Lunar's visual language. Covers palette tokens, typography, spacing, radii, component anatomy, motion and the HUD anchor model.
---

# Lunar design language

Lunar's look is translucent near-black glass, one accent used as a signal, small procedural
geometry and a thin light typeface on a dark ground. Density over decoration. The full
distillation with evidence tags is `research/112-lunar-design-language.md`; this skill is
the working rule set. Load 112 for the measured details, never re-derive them.

Backing dossiers: `research/112` (primary), plus `13`, `52`, `56`, `65`, `78`, `87`, `90`,
`95`, `97`, `108`, `115`, `116`, `117`, `124`, `125`, `128`, `129`. HUD numeric defaults live in `research/117` and
`research/data/lunar-hud-defaults.json` - load them, never re-derive them by eye.

The real Lunar HUD can now render in-game on Java 17 (`lunar-runtime-hud`,
`research/116`, `Boot.lunarHudFrame`). It is the reference: when judging HUD pixels,
compare against it or against a Lunar screenshot, never against our own port. Our
Java/Rust HUD is the fallback until that path is verified live. `docs/plan/HUD-1TO1-PLAN.md`
is the acceptance plan.

Reference assets (read-only, private use - never redistribute):
`crates/ojbs-launch/assets/lunar-ui/**` (launcher) and
`java/ojbs-helper/assets/lunar-gui/**` (in-game). Both carry a `MANIFEST.txt` with the
source path, byte count and SHA-1 of every file.

## 1. Palette tokens

In-game Java uses signed ARGB `0xAARRGGBB`; web uses hex or `rgba()`.

| Token | Value | Role |
|---|---|---|
| `menu.panel-outer` | `0x601E1E1E` | outer edge, drawn at `x-1`, radius 4 |
| `menu.panel` | `0x401E1E1E` | panel fill, radius 3.25 |
| `menu.outline` | `0xB21A1818` | offset outline pass, radius 5 |
| `menu.header` | `0x36000000` | header wash, top radius 5 |
| `menu.hairline` | `0x20FFFFFF` | 0.5 px divider / card edge |
| `menu.rail` / `menu.rail-footer` | `0x20000000` / `0x40000000` | rail list / footer backing |
| `menu.row-active` | `0x20FFFFFF` | active profile row |
| `menu.card` | `0x20E2E2E2` | card base |
| `menu.card-hover-a/b` | `0x20575757` -> `0x50676767` | card hover gradient |
| `menu.text` | `0xFFC1C0BE` | primary option/mod label |
| `menu.text-secondary` | `0xAFC1C0BE` | secondary value |
| `menu.text-tab-active` / `idle` | `0xFFBEC3BD` / `0x96BEC3BD` | tab labels |
| `menu.chip-on` / `off` | `0x60A2A2A2` / `0x20A2A2A2` | selected / idle chip |
| `menu.chip-blue` | `0x805788D2` | special chip, in-game accent |
| `menu.toggle-on` / `off` | `0xAF29D67A` / `0xAFDE2152` | toggle track (hover `0xFF...`) |
| `menu.slider-track` / `handle` | `0xFF1A1B1B` / `0xFF4F94FC` | slider |
| `menu.scroll-track` / `thumb` | `0x203D3D3D` / `0x20E2E2E2` | scrollbar (thumb hover `0x60...`) |
| `menu.tooltip` | `0xB4000000` | tooltip fill |
| `menu.field-text` / `placeholder` | `0x90FFFFFF` / `0x30FFFFFF` | text field |
| `menu.danger` | `0xFFD94242` | keybind clash |
| `hud.panel` / `border` / `text` | `0x6F000000` / `0x9F000000` / `0xFFFFFFFF` | HUD chrome |
| `hud.accent` / `hud.panel-solid` | `#4E96FF` / `#101216` | HUD accent / reference panel |
| `toast.fill` / `border` | `0xAF000000` / `0x40252525` | notification card |

Web/launcher neutral ramp: `space-1 #13141A` (canvas), `space-2 #1A1B21`, `space-3 #22232C`,
`space-5 #2F313B`, `space-7 #464752`, `space-11 #B1B3C0`, `space-12 #EDEEF3`.
Accent `#1FC7FF` (launcher), `#5788D2` (in-game blue), success `#00FF65`, danger `#FF4D4F`,
warning `#FFBD2E`, Lunar+ purple `#C345FF`.

Alpha ladder: `0x20` hairline / idle, `0x33-0x40` hover / backing / border, `0x50-0x60`
panel / active chip, `0x80` accent fills, `0x9F-0xB4` HUD border / tooltip / outline, `0xFF`
text and semantics. A state change moves one rung, never two.

### Measured from a real Lunar capture (`research/125`)

At 1920x1009 the menu panel is 988x581 px at (476,235) = 494x290 design units at 2 px/unit
(our reference is 492x303); header 63 px = 31.5 GU; rail 210 px = 105 GU; profile row 28 px
with 32 px pitch; card 227x240 px = 113.5x120 GU; gap 17 px = 8.5 GU; chip height 28 px = 14 GU.
`#4F94FC` matches our `ACCENT` exactly. Corrections to adopt:

- Panel border is a 1 px light hairline (~#8F9595 over the world), the fill is glassier than
  ours, the header is ~#333538, and Lunar does not dim the backdrop.
- Tabs are 1 px outlined rounded boxes (~154x22 px = 77x11 GU, radius ~4), transparent fill,
  uppercase tracked ~13 px - no solid pill, no underline. Lunar's root is 3 tabs
  (MODS / SETTINGS / WAYPOINTS); extra pages belong behind the rail, never truncated.
- Chips are one row of five: ALL `#4F94FC`, NEW `#476A22`, HUD `#445A7D`, SERVER `#4F678D`,
  MECHANIC `#4B648B`, uppercase tracked. Search is right-aligned in the same row.
- Card anatomy: icon area ~120 px with a white ~44 px glyph (no plate), centred name ~20 px,
  OPTIONS strip 36 px always visible with a gear right of a divider, status bar 40 px full
  width with bottom radius only, `ENABLED` `#30A86A` / `DISABLED` `#B53455`, uppercase.
- Rail profile rows are full-bleed bands with hairline separators and a neutral selected fill
  `#4F5154`, not rounded blue pills.
- The menu font is a geometric sans (Inter-like), not the Minecraft bitmap font.

### Launcher tokens (`research/124`)

Lunar's launcher (Electron 44.10.1, React 19, Panda CSS) is the source of truth for the
launcher: `midnight.1 #0C0D12` (40 px topbar) and `space.10 #797B87` extend the ramp above;
radii `3/5/10/16/20`, type sizes `4/8/10/12/14/16/20/24/40`,
fonts DM Sans (modern), Panton (secondary), Roboto Mono (mono), Minecraft. Brand: background
`linear-gradient(250deg,#202128,#07090d)`, blue `#3b96be` (hover `#42a8d3`), green `#3bbe54`,
red `#db4040`, purple `#b83de6`, orange `#e6913d`; status online/away/DND/invisible
`#07d35c / #f9b623 / #ff4d4f / #07d35c`. Card grids are 1/2/3 columns at 1024/1536 px.

## 2. Typography

| Context | Family |
|---|---|
| In-game menu | Roboto Light / Regular / Medium / Bold (`assets/lunar-gui/fonts`) |
| In-game small caps | Raleway Light / ExtraBold |
| Chat, HUD, scoreboard | Minecraft bitmap font (`avn`), height 9, line pitch 11 |
| Launcher web | DM Sans body, Panton display; owner mockup DM Sans + VT323 |

In-game scale: 18 Light option/mod labels, 16 Light colour name, 14 Bold slider value,
13 Medium enum/search, 12 Bold toggle text, 12 Light tooltips/profile rows, 10 Bold slider
min/max. Web scale 12/14/16/18/20/24/30/36/48/60/72; page title 24/700, section 18/500.

Case: tabs, detail titles, chips and profile labels are upper-case and letter-spaced; body
text is sentence case; values right-align. No text shadow in TTF UI (the +1,+1 shadow is
the bitmap font only). Minimum legible size 10 in game, 12 on web. Measure with the font's
width function, never character count.

## 3. Spacing and layout

- Base unit **4 px**; scale `0, 0.5, 1, 2, 3, 4, 6, 8, 10, 12, 14, 16, 20, 24, 30, 32`.
  8 px is the panel/grid gap, 2 px the HUD screen pad, 0.5 px the hairline.
- Host panel **492x303**, centred at `(sw/2-246, sh/2-151.5)`; clamp to
  `min(492, l-16) x min(303, m-16)`, fall back to full screen below 320x180.
- **Header 32**, divider 0.5 px at `y+32.5`; **tabs 16** high at `y+8`, width `font(text)+16`,
  8 px gaps, centred; close 16x16 at `(w-24, 8)`.
- **Rail 105** wide, list `(0, y+42, 105, h-70)` radius 8; content `(x+110, y+42.5, w-115, h-48)`.
- **Card 115x112** (compact 115x22); 3 columns, **gap 8** both axes:
  `x = panelX + 123*col`, `y = panelY + 22 + 120*row`.
- Profile rows 14 high, pitch 16, from `y+43`; pencil at `x+95`.
- Option rows 24 (14 compact), 15 px indent, half rows `w/2`; scrollbar 4 px at `x+w-6`.
- Chips 14 high, width `text+16`, 4 px gaps; search 100x14 in settings, 14 high in the mods row.
- Popup card 200 wide; tooltip wraps at 150; toast max 200.

## 4. Radii

| Element | Radius |
|---|---|
| Panel | 4 outer, 3.25 fill, 5 outline; header 5 |
| Rail | 8 (footer 7) |
| Card | 6 (compact 3) |
| Row / tab | 5 row; tab 4-5 |
| Chip | 4 |
| Toggle | 5 track, 2.5 knob |
| Tooltip / popup | 4 |
| Detail header / body | 8 top / 12 bottom |
| Button (chat popup) | 3 |

Keep the ladder 3/4/5/6/8/12; an outer radius is 0.75-1 px larger than its inner fill.

## 5. Borders, shadows, gradients

- No drop shadows in game. Depth comes from the three-pass stack (outer -> fill -> outline)
  and from text shadow only.
- Hairlines 0.5 px `0x20FFFFFF`; borders 1 px. Popup stack: outer `radius+1` `0xAF000000`,
  border `radius` `0x40252525`, inner `(x+1,y+1,w-2,h-2)` radius `-2.25` `0x20FFFFFF`.
- Gradients are rare: card hover `0x20575757 -> 0x50676767`; launcher background
  `250deg #202128 -> #07090D`; launch button `180deg #4ad6ff -> #1FC7FF`. No gradient on
  in-game panel fills.
- Hover = +1 alpha rung or a brighter tint, never a hue shift. Disabled = `0xFF606870`, no
  hover, no ring. Accent is reserved for active/selected/enabled/focus.
- Web may use real shadows (`0 40px 120px -40px #000`); in-game never.

## 6. Component anatomy

| Component | Anatomy / key metrics |
|---|---|
| Panel | three rounded passes; header 32 + divider; optional rail 105; content inset 110/42.5; never opaque |
| Tab | label centred, 16 high, `font+16` wide, 8 gap; active text `0xFFBEC3BD`, idle `0x96BEC3BD`; no underline in Lunar (ours may add 2 px accent) |
| Chip | 14 high, `text+16`, radius 4, letter-spaced; selected `0x60A2A2A2`, idle `0x20A2A2A2`; hover brightens text only |
| Card | 115x112, radius 6; star 11x11 at 3,3; icon 26x26 at `h/2-40`; name centred `h/2-3`; gear row 20 at `h-40`; enable pill 20 at `h-20` |
| Option row | label at `x+8` (max `min(160, 55%)`), widget right at `x+w-8`, reset 8x8 on hover; fixed height, description in tooltip |
| Toggle | 30x10 track radius 5, 20x10 knob, 100 ms slide; on green `0xAF29D67A`, off red `0xAFDE2152`, inner `0x36000000`; click anywhere on row |
| Slider | 14 high, inset 4; track `h/4`, handle `h/3`; edge snap at t<=0.01 / >=0.99; Shift = `10^floor(log10(range))/10`; display interpolates 500 then 250 ms; integer notches capped 20 |
| Dropdown | 14 high trigger, chevron 8x8; popover max 8 rows x 14, 4 px scrollbar |
| Field | 14 high; text `0x90FFFFFF`, placeholder `0x30FFFFFF`; caret 1 px, 500 ms blink; no focus ring in Lunar, ours adds a 1 px accent inset |
| Colour picker | collapsed 14, expanded 80; header name + `#AARRGGBB` + swatch 10x10 + favourite/reset 6x6; SV square `114 x (h-20)`, hue/alpha columns 9 wide; 12 default + 6 recent + 12 saved 8x8 swatches |
| Keybind | chip `textWidth x 12` right-aligned; capture shows `?`; Esc clears; mouse 2..5 -> `KEY_MOUSE(n+1)`; clash `0xFFD94242` + tooltip; reset 8x8 |
| Profile row | 14 high, pitch 16, radius 5; icon 8x8, label letter-spaced, pencil 8x8 at `x+95`; active `0x20FFFFFF`; cap 8 |
| Toast | max 200 wide, TOP_RIGHT default, 2,500 ms; fill `0xAF000000`, border `0x40252525`; icon 24x24, bold title, 12 Light body; fade + 8 px slide (top) or 205 px (side), `k = 1-exp(-dt*15)`; `+N more` |
| Tooltip | fill `0xB4000000`, white 12 Light, wrap 150, line pitch 8, radius 4; hover only, drawn last, clamped on screen |
| Popup | 200 wide, radius 4; title at 6,6, countdown right, close at `195-w("x"),5`; description lines `6,16+10i` (max 5); progress 1 px at bottom; option buttons 12 high, radius 3 |
| Scrollbar | 4 wide at `x+w-6`; track `0x203D3D3D`, thumb `0x20E2E2E2` (hover `0x60`); thumb `max(min(h*h/content, h), min(16, h/2))`; wheel rounds in steps of 5 |
| Icon button | glyph box 8/14/16/17/18/20/24; white mask tinted at draw time; hit box icon + 2 px; hover +1 tint step, press +2 or accent |

### Control surface (`research/139`)

Lunar's mod menu and HUD editor expose: button, range, slider, checkbox, toggle, date,
password, radio, text, text area, players, colour picker, dropdown, keybind, multi-number,
modifiable list, packs, inventory slots, category and crosshair editors, plus HUD editor
integration (`adoringlol/Lunar-tiles-lib`; the widget-to-option mapping is `research/108`).
That repo is third-party and unlicensed - read it as a reference, never copy it.

### Corrections from `research/108` (read before re-deriving a widget)

- 42 `OptionFactory` methods are not 42 widgets: they collapse into 21 wired widget classes plus
  four no-widget families (#33-42). Five "dropdown" factories are arrow cyclers;
  `multiNumber` is a row of 16x12 text fields, not a multi-slider.
- Slider track is `0xFF1A1B1B` (`-15066341`), not `0xFF1A2323`.
- Main toggle animation is 100 ms; the reset-icon toggle is 125 ms.
- The favourite swatch is always drawn; the reset icon at `x+w-8` only when non-default.
- No min/max slider label text draw exists in the Reversal tree - do not invent one.
- Lunar's `HudSize.method1(a,b,c,d,e,f)` is `minHeight, height, maxHeight, minWidth, width, maxWidth`.

### Option widget geometry (`research/108`)

The 42 `OptionFactory` entry points build **21 wired widget classes** plus four no-widget
families (Set, Map, unit, simple); they are not 42 widgets. Leaf option rows are **14 high**
(`OptionWidget.getHeight()`), expandable ones own their height: colour 80, sound 105,
multi-select/list up to 140. `ListOptionWidget` pairs rows into two columns only when
`OptionWidget.method3()` is true (Toggle overrides true; ToggleGroup returns its tri-state
flag); row pitch is the child's own 14. The base hit test is a strict `>`/`<` against
`x+field1, y+field2, width, height`. `multiNumber` is N `CommandFieldWidget` text fields
(16x12), `dynamicDropdown` is `SliderOptionWidget` (an arrow cycler), the favourite swatch is
always drawn and the reset icon is 8x8 at `x+w-8` only when non-default.

### Menu input model (`research/97`)

Lunar has **no drag event and no focus manager**. Input is a small event surface (press, click,
release, wheel, keyTyped) fanned over a flat widget list, plus **frame-polled button state** for
every drag (sliders, colour picker, scrollbar thumbs, card reorder, HUD editor, panel moves).
One class owns text editing (cursor, selection, scroll, focus, blink). ESC is cancellable: it
closes the screen only when no widget reports `isEditing()`. Our `OjbsScreen` is event-driven
(`mouseClickMove` for drags, append-only text) - structurally different even where pixels match.

### Chat geometry (`research/95`)

Tab row is `[H-27, H-15)`, 12 px high; tab width `round(w)+7`, gap 2, player tabs +9 for the
close `x`; overflow arrows are 11 px and drawn outside the scissor; unread dot r=2 at
`(tab.right-1, rowY+1)` `0xFFED4245`. Apollo buttons sit in one 320x20 container at `(2, y)`
with `y = H - (tabsActive ? 28 : 16) - 20`; popup card is 200 px wide with title, wrapped
description (max 5 lines), countdown, progress bar, equal-width option buttons, close and a
`+N more` pill. Read 95 before moving any chat pixel.

## 7. Icon sizes

Working set 8, 12, 14, 16, 17, 18, 20, 24, 32, 40, 52, 64. 8x8 inline actions (pencil,
reset), 10x10 compact card, 11x11 star, 14x14 sort/layout/card options, 16x16 close/checked,
17x17 eye/exit, 18x18 arrows, 20x20 feature rows / HUD layout / profiles, 24x24 keybind/info/
warning, 40x40 cosmetic categories, 52x52 feature detail and settings categories, 64x64
menu entry. Feature icons ship in 20/52 pairs. Icons are white masks tinted at draw time -
never bake a colour into an asset; never scale a pixel icon non-integer.

## 8. Motion

| Token | Duration | Use |
|---|---|---|
| micro | 100 ms | toggle knob, hover wash, fill tint |
| fast | 120 ms | fastest UI transition |
| base | 150 ms | standard hover/transition |
| standard | 200 ms | editor fade, modal backdrop, panel default |
| emphatic | 250 ms | double-click reset, slider display second phase |
| slow | 350 ms | card drag pickup, long fade |
| long | 500 ms | slider value interpolation |

Easing: cubic ease-out `1-(1-t)^3` for entrances/fades (default); ease-out-quart
`1-(1-t)^4` for large surfaces; exponential smoothing `k = 1-exp(-dt*15)` for toasts and
popups. Animate opacity, offset, scale, colour/alpha, knob position and value text only.
Never animate layout size, list reflow, scroll position or snap guides. Respect a
reduced-motion flag.

## 9. HUD anchors

Ten anchors: `TOP_LEFT, TOP_CENTER, TOP_RIGHT, MIDDLE_LEFT, MIDDLE_CENTER, MIDDLE_RIGHT,
BOTTOM_LEFT, BOTTOM_CENTER_L, BOTTOM_CENTER_R, BOTTOM_RIGHT`. `PAD = 2`,
`BOTTOM_CENTER_REACH = 30`.

```
originX: LEFT -> 2 | CENTER -> W/2-w/2 | RIGHT -> W-w-2
         BOTTOM_CENTER_L -> W/2-w+30 | BOTTOM_CENTER_R -> W/2-30
originY: TOP -> 2 | MIDDLE -> H/2-h/2 | BOTTOM -> H-h-2
scalePivot = origin - edgeRate * scale
```

The two bottom-centre anchors are **not mirrors**: `bottomCenterLeft` is right-aligned at
`W/2 - w + 30`, `bottomCenterRight` is left-aligned at `W/2 - 30`. Offsets are applied at
`1/scale` while the origin is in unscaled GUI space, so an element grows away from its
anchor edge. `fromMouse` picks the anchor by screen thirds (bottom middle split at
`W/3 + W/6`). Element chrome: radius 4, text inset 4, baseline
`y + h/1.88 - lineH/2 + 0.5`, alpha floor 4. HUD editor: handles 8x8, scale handle 5x5
`0xFF7FFFD4`, snap centre 5 / edges 2, guide `0xFFD93CFF`, drag threshold 3, 2 px keep-on-screen,
undo cap 50.

### HUD scale path - the P0 correction

Lunar renders HUD elements **inside the GUI-scaled overlay**, then an extra
`LcuiScreen.getScale()` push, and divides by its **HUD-scale option** (default 2):
`element scale = scale option / HUD scale`. Our helper renders into a raw framebuffer ortho
and divides by the **Minecraft GUI scale**, so at GUI scale 2 ours is 0.5 where Lunar is 1.0 -
text cells ~4 raw px vs Lunar's ~8. Do not copy our divisor into new code; see
`research/115-hud-visual-diff.md` §4.

### Framework defaults (`research/117`)

| Fact | Value |
|---|---|
| Scale default | 1.0 (no element overrides it; editor range 0.25..5.0) |
| Background default | on; border default **off**, thickness 0.5 (range 0.5..3.0) |
| Text shadow / text colour | on / `-1` (white) |
| Panel / border colour | `0x6F000000` / `0x9F000000` |
| Chroma | off by default; speed 40 (1..100); types `wave`, `shift` |
| Background adds | 8 px to width **and** height |
| Row pitch | font height + 1 |

Lunar text formats (`en_US.json`): FPS `$0 FPS` / reverse `FPS: $0`; memory `Mem: $0`;
day counter `$0 Day` / `$0 Days`; keystrokes labels `LMB`, `RMB`, `Forward`, `Left`,
`Back`, `Right`, `Jump`. The typed content model (`crates/ojbs-core/src/hud_content`,
commit `09e3426`) pins the literal pieces to the language values themselves - `" FPS"`,
`"FPS: "`, `"CPS"`, `" ms"` (the leading space is in `shared_info.ms`), `" blocks"`,
`"Blocks: "`, `"Mem: "`, `"Biome"`, `"Ping: "` - never retype them without the lang file.
Ping colour tiers are `<65`, `<120`, `<250`, else extreme, with a negative ping on the
plain text colour; ping bars are `<150 -> 5`, `<300 -> 4`, `<600 -> 3`, `<1000 -> 2`,
else 1 (negative -> 0). Content caps: scoreboard 15 rows (`> 15` is skipped), potion rows
32, armour entries 8, team markers 128, keystroke boxes 16. `chat` and `fov` are
Unreachable and render nothing - never substitute a plausible format.
Fixed element boxes: FPS/CPS 56x18, ping 56 wide x
10/18/28 high by row count, reach 65x18, day counter 46x18, potion counter 56x18 - text
is centred in the box, not left-aligned in a ragged chip. `brackets` defaults true; our
port implements it only for ping today.

Most HUDs sit at `0,0`; only BOSSBAR (0,1), POTION_COUNTER (0,62), ACTION_BAR (0,-61) and the
knockback graphs have non-zero defaults. FPS, CPS, MEMORY, CLOCK, KEYSTROKES and most SkyBlock
HUDs ship **off**; COORDINATES, PING, SCOREBOARD, DIRECTION_HUD, COOLDOWNS, BOSSBAR, TITLES and
RADIO ship on. The owner's real profile turns backgrounds off for almost everything - the
shipped look is sparse and mostly chromeless, not 23 stacked panels.
`HudElementBase.method4()` saves `x*2`/`y*2` but `load()` reads raw values; store Lunar's raw
offsets and never convert to inward-positive.

### HUD texture sources (`research/129`)

`lunar:icons/icons.png` is 512x512 bytes but **256x256 logical UV space** (an exact 2x nearest
upscale; the draw helper hard-codes 256). Rect values below are logical pixels:

- BOSSBAR bar background `(0,74,182,5)`, progress `(0,79,183,5)` - the only HUD consumer of
  this atlas; default tint `0xFFF249F2` (`-898574`).
- `lunar:icons/compass.png` 256x256: four 65x12 strips at v=0/12/24/36 (tape, tape, colour
  overlay, colour overlay); `u = yaw*256/360`, split at 128.
- `lunar:icons/compass-modern.png` 1186x122: 23 px strips at v=0/23/46/69/92/116.
- `lunar:misc/potions_inventory_legacy.png` 256x256: effect row background `(141,166,24,24)`,
  ambient `(165,166,24,24)`; effect icon from vanilla `inventory.png` at
  `(idx%8*18, 198 + idx/8*18, 18, 18)`.
- Sprint/sneak sheets `sprinting.png`/`sneaking.png` are 144x144 drawn whole into 24x24.

The helper already ships the real vanilla `icons.png` at
`java/ojbs-helper/assets/lunar-gui/hud/vanilla/icons.png` (SHA-256 identical to 1.8.9), so
bossbar, attack indicator, armour and food can switch to real textures without a new asset.
`saturation_outline*` has no file in the jar (runtime-generated) and `hud-layout-20x20.png`
has no located consumer - treat both as INERT.

### HUD editor model (`research/auto-intel-20261219-2112-hud-menu-design-patterns`)

- **Re-verify a parity matrix row at HEAD before working from it.** `research/82` recorded
  `HUD_ELEMENT_COUNT = 23`, `MAX_MODS = 64` and undo depth 32; HEAD has 70
  (`OjbsHelper.java:243`), 96 (`:1485`) and 50 (`editor.rs:27`). The P0 list D1-D6 needs a fresh
  read; some may already be fixed.
- **The element record is the unit of truth** (`enabled, position, x, y, scale, textShadow,
  background, colours, panelIndex, seen, lastModified, options`). Persist per element, as Lunar
  does; our `ModuleConfig` already matches the shape.
- **One component tree, two visibility predicates** - click-GUI vs HUD editor
  (`HUDGUI.guiVisibility` vs `hudVisibility` in PanelStudio, MIT). Do not seed editor entries at
  `topRight, 0, 0`; render the live HUD under a second predicate.
- **Every element reports its own size.** An empty-data element needs a placeholder size or it
  becomes unselectable.
- **Anchor edge is a constraint, not an origin.** Offsets apply at `1/scale` around an unscaled
  origin, so an element grows away from its edge.
- **Global style + per-element override.** EvergreenHUD's single style page (font, colours,
  background, radius, shadow, padding) is the pattern behind Lunar's "Apply To All" rounded
  backgrounds; our fixed radii 5/6/7 and unread `roundedCorners`/`border` are the gap.
- **Elementize vanilla HUD** (hotbar children, bossbar, action bar, tab) and treat the tab list
  as a feature (500-player cap, ping modes, filters, groups, sorting), not a widget.
- **State machines for dynamic elements** - crosshair preset plus in-range / crit / interactable
  states, like Lunar's dynamic bow crosshair.
- Editor metrics at HEAD: `PANEL_WIDTH 272`, `ROW_H 26`, `PANEL_TOP 74`, `SAVE_DEBOUNCE 250 ms`,
  `POSITION_LIMIT 1_000_000`, scale `0.25..5.0`.
- Licences: PanelStudio (MIT) can be reused with attribution; OneConfig (LGPL + terms),
  EvergreenHUD / VanillaHUD / OpenUtils (GPL) and Stein HUD (MPL) are read as specifications
  only - reimplement the behaviour in our own code.

## Reference images and measurement (`research/128`)

Trust ranking for visual comparison: official (lunarclient.com and its CDN) > recent community
> old community. Reference images are scratch only (`%TEMP%\swarm\lunar-ui-ref\`), never repo
assets; the local asset trees are the byte-for-byte extracts.

- Magic bytes first. Lunar's CDN honours `Accept: image/avif` and silently returns AVIF for
  `.png` URLs (`ftypavif`); re-request without that header.
- `System.Drawing` reads PNG/JPEG/BMP/GIF only - WebP throws. Parse WebP dimensions from the
  container header (VP8X canvas, `VP8 ` start code, `VP8L` bitfield) and cast to `[int]` before
  `-shl`: PowerShell 5.1 truncates a shifted `[byte]` back to byte width.
- The Fandom wiki CDN needs `Referer: https://lunarclient.fandom.com/` and returns WebP.
- YouTube thumbnails are pointers to a video, not pixel references (overlay text, 480x360).

## 10. Do / Don't

Do: translucent surfaces; one accent for state; three-pass rounded panels; keep the
492x303 region map; Roboto Light labels with spaced uppercase small labels; radii 3-6 for
controls and 8 for containers; integer coordinates; fixed row heights; tooltips for long
text; animate opacity/offset/scale; preserve the icon mask+tint model.

Don't: opaque black panels or pure-white borders; a second accent or rainbow categories;
in-game drop shadows; rows that grow; fractional scaling of text/icons; animating layout;
mixing HUD chrome (`0x6F`) with menu chrome; calling a 12x6 toggle "Lunar's" (it is 30x10);
baking colour into a logo; decorative elements with no state.

## 11. Review checklist

1. Surfaces translucent, background perceptible.
2. Exactly one accent hue for state; red/green/gold only for semantics.
3. Panel is the three-pass draw at 4/3.25/5.
4. Header 32, 0.5 px divider at `y+32.5`.
5. Host 492x303 or a documented deliberate deviation.
6. Rail 105, content at `x+110`.
7. Tabs 16 high, `font+16`, 8 gap, centred at `y+8`.
8. Cards 115x112 (or 115x22), 3 columns, gap 8.
9. Every radius from the ladder 3/4/5/6/8/12.
10. Type family, size, weight and case match a token.
11. Every colour traceable to a palette token; alpha from the ladder.
12. Icons are masks at a standard size, tinted.
13. Hairlines 0.5 px, borders 1 px.
14. HUD radius 4, inset 4, baseline `h/1.88`, anchor math exact.
15. Motion uses token durations and only opacity/offset/scale.
16. Scrollbars 4 px with the documented thumb formula.
17. Hover, selected, disabled and focus states all distinct.
18. In-game text integer-aligned, no anti-aliasing.
19. No opaque overlap without an occlusion strategy.
20. Lunar assets are used read-only and never redistributed.
21. HUD defaults come from `research/117` / `lunar-hud-defaults.json`, not from hand-copied numbers.
22. HUD text is centred in a fixed box sized `text + 8` when the background is on; brackets default true.
