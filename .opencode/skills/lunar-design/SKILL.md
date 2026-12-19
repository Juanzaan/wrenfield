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
`95`.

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
| `menu.slider-track` / `handle` | `0xFF1A2323` / `0xFF4F94FC` | slider |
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

Offsets are applied at `1/scale` while the origin is in unscaled GUI space, so an element
grows away from its anchor edge. `fromMouse` picks the anchor by screen thirds (bottom
middle split at `W/3 + W/6`). Element chrome: radius 4, text inset 4, baseline
`y + h/1.88 - lineH/2 + 0.5`, alpha floor 4. HUD editor: handles 8x8, scale handle 5x5
`0xFF7FFFD4`, snap centre 5 / edges 2, guide `0xFFD93CFF`, drag threshold 3, 2 px keep-on-screen,
undo cap 50.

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
