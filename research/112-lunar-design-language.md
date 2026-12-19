# 112 - Lunar design language (complete distillation)

Scope: one reference for the whole Lunar visual language as it appears in this repo's artifacts, so a
design skill can teach an agent to produce Lunar-designer-style UI on demand. This covers the in-game
native menu, the HUD, chat and popups, the web/launcher surfaces, and the owner's ojbs mockup direction.
No repo code, crate, Java tree or existing research file was modified; this is the one new file.

Tags: **[LOCAL]** = read from an artifact or source on this machine (decompiled constants, CSS tokens,
SAMPLED pixels, repo file). **[INFERRED]** = deduced or a design decision of ours, not observed.
"Sampled" means the PNG was decoded and averaged / histogrammed over opaque pixels in this session.

Sources: `crates/ojbs-launch/assets/lunar-ui/**` (622 PNG, 18 TTF, 15 SVG),
`java/ojbs-helper/assets/lunar-gui/**`, `design-mockups/ojbs-ui-demo.html`,
`crates/ojbs-launch/src/gui/theme.rs`, and research files 12, 13, 16, 42, 52, 56, 64, 65, 69, 78, 87,
90, 95. Doc 108 does not exist in this tree, so it contributes nothing.

---

## 0. The five principles that make it read as Lunar

1. **Translucent near-black glass, not flat black.** Surfaces are `#1E1E1E` at 25-38% over the world, or
   black at 21-69%. The world stays visible through every panel. [LOCAL 16/42/52]
2. **One accent, used as a signal.** In-game selection is `#4E96FF`-family blue (`0x805788D2`,
   `0x5788D2` sampled from the widget sheets); launcher is `#1FC7FF`. Accent marks *active, selected,
   enabled, live* - nothing decorative. [LOCAL 16/42]
3. **Geometry is procedural and small.** Radii 3-5 on panels, 4 on chips, 6 on cards, 8 on the rail.
   Rounded rects are drawn from quarter-discs, not textures. [LOCAL 56/87]
4. **Type is a thin light face on a dark ground.** Roboto Light 18 for labels, Roboto 12-14 for values,
   Raleway for the small-caps face, Minecraft's bitmap font inside the game HUD. [LOCAL 16/42/52]
5. **Density over decoration.** 492x303 holds a header, a tab strip, a profile rail, a 3-column card
   grid and a detail pane. Every pixel is accounted for; there is no ornamental padding. [LOCAL 52/87]

A new UI that satisfies these five but breaks a specific number still reads Lunar. One that copies the
numbers but uses opaque surfaces or two accents does not.

---

## 1. Colour system

### 1.1 How colours are encoded

- In-game Java: signed 32-bit **ARGB** int `0xAARRGGBB`; JSON accepts `#RRGGBB`, `#AARRGGBB`, `0x...`,
  `{"value":int}`, `{"hex":"..."}`, `{"hue","saturation","brightness","opacity"}`. [LOCAL 56 §1.7]
- Option values can carry `chroma` (animated hue), `chromaSpeed` (40 default, 1..100), `chromaType`
  (`WAVE` default / `SHIFT`). Chroma is a sibling flag, never packed into the int. [LOCAL 56/12]
- Config files store colour objects as JSON strings, e.g. `{"value":1543767044,"chroma":true}`. [LOCAL 12]
- Web: 8-digit hex or `rgba()`. Token names use a numeric scale (`space-1` .. `space-12`). [LOCAL 87]

### 1.2 Canonical in-game menu palette

All values [LOCAL 42 §2.4 / 52 §3.7 / 87 §5.3], confirmed twice where noted. "Alpha" is the AA byte.

| Token | ARGB | Reads as | Role |
|---|---|---|---|
| `menu.panel-outer` | `0x601E1E1E` | #1E1E1E 38% | Outer panel edge, drawn at `x-1` |
| `menu.panel` | `0x401E1E1E` | #1E1E1E 25% | Main panel fill |
| `menu.outline` | `0xB21A1818` | #1A1818 70% | Offset outline pass (radius 5) |
| `menu.header` | `0x36000000` | #000 21% | Header wash, radius 5 top |
| `menu.hairline` | `0x20FFFFFF` | #FFF 12.5% | 0.5 px divider, card edge |
| `menu.rail` | `0x20000000` | #000 12.5% | Profile list backing |
| `menu.rail-footer` | `0x40000000` | #000 25% | Rail footer backing |
| `menu.row-active` | `0x20FFFFFF` | #FFF 12.5% | Active profile row |
| `menu.icon` | `0xA6FFFFFF` | #FFF 65% | Profile icon |
| `menu.label` | `0xAFFFFFFF` | #FFF 69% | Profile label |
| `menu.pencil` | `0x33FFFFFF` | #FFF 20% | Edit pencil, rail |
| `menu.card` | `0x20E2E2E2` | #E2E2E2 12.5% | Mod card base |
| `menu.card-hover-a` | `0x20575757` | #575757 12.5% | Card hover gradient start |
| `menu.card-hover-b` | `0x50676767` | #676767 31% | Card hover gradient end |
| `menu.label-option` | `0xFFC1C0BE` | warm light grey | Option label, primary menu text |
| `menu.label-secondary` | `0xAFC1C0BE` | same at 69% | Secondary value |
| `menu.label-compact` | `0xFFB5B5B5` | neutral light grey | Compact card name |
| `menu.text-tab-active` | `0xFFBEC3BD` | warm white | Active tab label |
| `menu.text-tab-idle` | `0x96BEC3BD` | same at 59% | Idle tab label |
| `menu.chip-on` | `0x60A2A2A2` | #A2A2A2 38% | Selected category chip |
| `menu.chip-off` | `0x20A2A2A2` | #A2A2A2 12.5% | Idle category chip |
| `menu.chip-blue` | `0x805788D2` | #5788D2 50% | Special chip (in-game accent) |
| `menu.toggle-on` | `0xAF29D67A` | green 69% | Enabled toggle track (hover `0xFF29D67A`) |
| `menu.toggle-off` | `0xAFDE2152` | red 69% | Disabled toggle track (hover `0xFFDE2152`) |
| `menu.toggle-inner` | `0x36000000` | black 21% | Toggle inner shadow |
| `menu.toggle-hover-track` | `0x40E2E2E2` | #E2E2E2 25% | Toggle hover wash |
| `menu.slider-track` | `0xFF1A2323` | near-black teal | Slider track [INFERRED name] |
| `menu.slider-handle` | `0xFF4F94FC` | #4F94FC | Slider knob |
| `menu.scroll-track` | `0x203D3D3D` | #3D3D3D 12.5% | Scrollbar trough |
| `menu.scroll-thumb` | `0x20E2E2E2` | #E2E2E2 12.5% | Thumb (hover `0x60E2E2E2`) |
| `menu.tooltip` | `0xB4000000` | black 70% | Tooltip fill |
| `menu.field-text` | `0x90FFFFFF` | #FFF 56% | Text field text |
| `menu.field-placeholder` | `0x30FFFFFF` | #FFF 19% | Placeholder |
| `menu.selection` | `0x2AFFFFFF` | #FFF 16% | Drag / selection highlight |
| `menu.danger` | `0xFFD94242` | red | Keybind clash text and border |
| `menu.guide` | `0xFFD93CFF` | magenta | Snap guide in the HUD editor |
| `menu.scale-handle` | `0xFF7FFFD4` | aquamarine | Scale drag handle (5x5) |

### 1.3 HUD palette (in-game chrome)

[LOCAL 56/42] The HUD is the same glass language at a different opacity, and it is deliberately
separate from the menu chrome: one is over the world, the other is a screen.

| Token | ARGB | Role |
|---|---|---|
| `hud.panel` | `0x6F000000` | Default element background (44% black) |
| `hud.border` | `0x9F000000` | Default element border (62% black), 0.5 px |
| `hud.text` | `0xFFFFFFFF` | Primary HUD text |
| `hud.scoreboard` | `0x50000000` | Scoreboard header and body |
| `hud.tab` | `0x80000000` | Tab list header/footer/background |
| `hud.key-cap` | `0x6F000000` | Keystroke box background |
| `hud.key-pressed` | `0x6FFFFFFF` | Pressed key background |
| `hud.key-text-pressed` | `0xFF000000` | Pressed key glyph |
| `hud.cooldown-start` | `0x99595959` | Cooldown circle start |
| `hud.cooldown-end` | `0xFFE5E5E5` | Cooldown circle end |
| `hud.cooldown-edge` | `0xFF404040` | Cooldown edge |
| `hud.saturation` | `0xFFFFC600` | Saturation overlay tint |
| `hud.ping-icon` | `0xFF00FF1B` | Ping icon (green) |

Rule: HUD panels use alpha, not a lighter grey, to separate from the world. A HUD panel that is opaque
black is wrong even if the shape is right. [INFERRED from 90 §4.3]

### 1.4 Chat, popup and notification palette

[LOCAL 95/65/16]

| Token | ARGB | Role |
|---|---|---|
| `chat.input-backing` | `0x80000000` | Input field backing, 12 px tall |
| `chat.input-text` | `0xFFE0E0E0` | Typed text |
| `chat.input-placeholder` | `0x80808080` | Placeholder |
| `chat.cursor` | `0xFFD0D0D0` | 1x10 caret |
| `chat.selection` | `0xFF0000FF` | Text selection |
| `chat.unread` | `0xFFED4245` | Unread dot (r = 2) |
| `chat.hover` | `0x33FFFFFF` | Tab hover overlay |
| `chat.tab-idle` | `0xFFA0A0A0` | Idle tab / arrow |
| `chat.tab-hover` | `0xFFFFFFA0` | Hover tab / arrow |
| `chat.close-idle` | `0xFF808080` | Tab close x |
| `chat.close-hover` | `0xFFFF5555` | Tab close hover |
| `popup.card-border` | `0x40252525` | Card border |
| `popup.card-fill` | `0x20FFFFFF` | Card fill |
| `popup.card-shadow` | `0xAF000000` | Outer pass |
| `popup.title` | `0xFFFFFFFF` | Title |
| `popup.countdown` | `0xFF9A9A9A` | Countdown |
| `popup.close` | `0xFF8C8C8C` | Close glyph (hover white) |
| `popup.body` | `0xFFE0E0E0` | Description lines |
| `popup.progress` | `0x80FFFFFF` | Progress bar |
| `popup.button-border` | `0x40252525` | Option button border |
| `popup.button-fill` | `0x20FFFFFF` | Option button fill |
| `popup.button-outer-hover` | `0x50FFFFFF` | Hover outer pass |
| `popup.button-outer-idle` | `0x25FFFFFF` | Idle outer pass |
| `popup.more-text` | `0xFFB0B0B0` | `+N more` label |
| `apollo.button-fill` | `0x28FFFFFF` | Chat server button |
| `apollo.button-border` | `0x80252525` | Chat server button border |
| `toast.fill` | `0xAF000000` | Notification card |
| `toast.border` | `0x40252525` | Notification accent border |

### 1.5 Launcher / web palette

[LOCAL 87 §5.2, 16 §4.2] The Lunar web design system is tokenised; the neutral ramp is the backbone.

| Token | Value | Role |
|---|---|---|
| `space-1` | `#13141A` | App canvas |
| `space-2` | `#1A1B21` | Surface |
| `space-3` | `#22232C` | Raised surface |
| `space-4` | `#282A34` | Input / hover surface |
| `space-5` | `#2F313B` | Border-adjacent surface |
| `space-6` | `#383A44` | High surface |
| `space-7` | `#464752` | Strong border |
| `space-8` | `#5E606C` | Disabled text / heavy border |
| `space-9` | `#6C6E7A` | Muted text |
| `space-10` | `#797B87` | Muted text |
| `space-11` | `#B1B3C0` | Secondary text |
| `space-12` | `#EDEEF3` | Primary text |
| `sky-blue-9` | `#1FC7FF` | Primary accent |
| `sky-blue-11` | `#27CBFF` | Accent hover |
| `enchanted-purple-9` | `#C345FF` | Secondary accent (Lunar+ / enchanted) |
| `emerald-green-9` | `#00FF65` | Success / online |
| `launcher-green` | `#3BBE54` / hover `#47D060` | Launcher success |
| `shinny-gold-9` | `#FFBD2E` | Warning |
| `launcher-orange` | `#E6913D` | Warning alt |
| `gold-10` | `#F4B31A` | Gold accent |
| `redstone-red-9` | `#FF4D4F` | Danger |
| `launcher-red` | `#DB4040` / hover `#E65151` | Launcher danger |
| `system` | `#47E9FF` | System blue |
| `lunar-pink` | `#FF45D6` | Lunar brand pink |
| `launcher-bg-gradient` | `250deg #202128 -> #07090D` | App background |
| `navbar-solid` | `#090400` | Navbar |
| `footer` | `#080808` | Footer |

Rank colours (staff / badges): owner `#AA0000`, developer `#55FFFF`, admin `#FF5555`,
agent `#AA00AA`, staff `#00AAAA`, artist `#00A814`. [LOCAL 16 §4.2]

### 1.6 Brand colours and sampled art

| Token | Value | Evidence |
|---|---|---|
| `brand.teal` | `#13232D` | Launcher constant, sampled from `panorama_0.png` [LOCAL] |
| `brand.gold` | `#B18352` | Sampled from `splash.png` [LOCAL] |
| `brand.cream` | `#EFEBD5` | Splash highlight [LOCAL] |
| `brand.ink` | `#1C292E` | Splash average, SAMPLED this session |
| `brand.mark-teal` | `#5BBBAE` avg (dominant ~`#156`) | `lunar_32x32_orig.png`, SAMPLED |
| `brand.mark-blue` | `#5C9EB9` avg | `lunar_32x32_blue.png`, SAMPLED |
| `brand.mark-green` | `#5ABB5C` avg | `lunar_32x32_green.png`, SAMPLED |
| `brand.mark-pink` | `#CD50BB` avg | `lunar_32x32_pink.png`, SAMPLED |
| `brand.accent-blue` | `#5788D2` | Dominant in `widgets-188x*`, SAMPLED; equals `menu.chip-blue` base |
| `brand.mojang-red` | `#EF323D` | Mojang icon, the one saturated GUI icon [LOCAL 16] |
| `brand.space` | `#0B0C10` | Owner mockup void [LOCAL mockup] |

The mark itself is a **white mask** (`logo-256x256.png` averages `#FFFFFF`, alpha ~246). It is tinted at
draw time; never bake a colour into a logo asset. [LOCAL SAMPLED]

### 1.7 ojbs product direction (owner mockup)

[LOCAL `design-mockups/ojbs-ui-demo.html`] This is the owner's stated direction for the product shell.
It does not override Lunar's grammar; it is the same language with a fresh accent.

| Token | Value | Role |
|---|---|---|
| `ojbs.void` | `#0B0C10` | Page |
| `ojbs.base` | `#13141A` | Window |
| `ojbs.surface` | `#1A1C24` | Panel |
| `ojbs.raised` | `#22242E` | Raised / hover |
| `ojbs.stroke` | `#2E313C` | Border |
| `ojbs.stroke-soft` | `#23252F` | Divider |
| `ojbs.dim` | `#8A90A2` | Secondary text |
| `ojbs.dim-2` | `#6B7080` | Muted text |
| `ojbs.text` | `#EDEEF3` | Primary text |
| `ojbs.accent` | `#1FC7FF` | Launcher accent |
| `ojbs.accent-game` | `#5788D2` | In-game accent |
| `ojbs.ok` / `danger` / `warn` | `#00FF65` / `#FF4D4F` / `#FFBD2E` | Semantics |

Native launcher theme in `crates/ojbs-launch/src/gui/theme.rs` uses the same family
(`BG #14151C`, `PANEL #0E0F15`, `RAISED #1C1D25`, `HOVER #262833`, `BORDER #2C2E3A`,
`BORDER_SOFT #1F2029`, `ACCENT #1FC7FF`, `ACCENT_SOFT #12303D`, `TEXT #EDEEF3`, `TEXT_DIM #B1B3C0`,
`TEXT_MUTED #6C6E7A`). [LOCAL]

### 1.8 Overlays and scrims

| Overlay | Value | Where |
|---|---|---|
| Menu scrim over world | the panel itself at 25-38% | [LOCAL 42] |
| Chat input backing | `0x80000000` | [LOCAL 95] |
| HUD editor scrim (third-party reference) | gradient `0x38000000 -> 0x58000000`; peek `0x18000000 -> 0x28000000` | [LOCAL 90 §3.3] |
| Modal backdrop (web) | `rgba(0,0,0,0) -> rgba(0,0,0,0.5)` over 200 ms | [LOCAL 78] |
| Tooltip | `0xB4000000` | [LOCAL 42] |
| Card shadow pass | `0xAF000000` | [LOCAL 95] |

### 1.9 Alpha ladder (the rule that keeps it coherent)

[INFERRED from the measured values above]

- **12.5% (`0x20`)** - hairlines, idle chips, card base, scroll thumb.
- **20-25% (`0x33`-`0x40`)** - hover washes, rail/footer backing, borders.
- **31-38% (`0x50`-`0x60`)** - panel fill, active chip, card hover end.
- **50% (`0x80`)** - in-game accent fills, chat input backing.
- **62-70% (`0x9F`-`0xB4`)** - HUD borders, tooltip, outer outline, toggles.
- **100%** - text, icons, semantic colour.

Never jump two rungs for a state change. Hover is +1 rung, selected is +2, enabled is semantic.

---

## 2. Typography

### 2.1 Families

| Context | Family | Evidence |
|---|---|---|
| In-game menu body | **Roboto** (Light / Regular / Medium / Bold) | 12 Roboto TTFs shipped [LOCAL 16] |
| In-game small-caps face | **Raleway** (Light / ExtraBold) | 2 Raleway TTFs [LOCAL 16] |
| In-game chat / HUD / scoreboard | Minecraft bitmap font (`avn`), height 9, line pitch 11 | [LOCAL 13/65] |
| In-game emoji | Lunar bitmap emoji provider, 8 px logical height, 1,869 glyphs | [LOCAL 16] |
| Launcher web | **DM Sans** (body), **Panton** (display), **Minecraft**, **Roboto Mono** | [LOCAL 16 §2.3] |
| Owner mockup | **DM Sans** + **VT323** (pixel/mono) | [LOCAL mockup] |

Rule: Roboto for UI text, Raleway for the spaced small-caps label, Minecraft only for world-space / chat
/ HUD text. Do not set a button in the Minecraft font and do not set chat in Roboto. [INFERRED]

### 2.2 In-game type scale

[LOCAL 42/52 §3.7] Font registry ids are literal in the bytecode.

| Token | Size / weight | Use |
|---|---|---|
| `type.18-light` | 18 Light | Option labels, mod labels, detail titles |
| `type.16-light` | 16 Light | Colour picker name |
| `type.14-bold` | 14 Bold | Slider value, hue hex |
| `type.13-med` | 13 Medium | Enum values, search field |
| `type.12-bold` | 12 Bold | Toggle ON/OFF |
| `type.12-light` | 12 Light | Tooltips, profile rows, compact card names |
| `type.10-bold` | 10 Bold | Slider min/max |
| `type.minecraft` | 9 height, pitch 11 | Chat, HUD text, scoreboard |

### 2.3 Web type scale

[LOCAL 16 §3.3] General scale 12/14/16/18/20/24/30/36/48/60/72; launcher scale 4/8/10/12/14/16/20/24/40.
Weights 300 light, 400 regular, 500 medium, 600 semibold, 700 bold. Line heights 1 / 1.25 / 1.5 / 1.75 / 2.
Settings page title 24/700, section 18/500. [LOCAL 87 §5.2]

### 2.4 Rules

- **Uppercase + letter-spacing** for small labels, tabs in the detail pane and card tooltips. Profile
  labels are letter-spaced ("A B C"). Chips are letter-spaced too. [LOCAL 52/42]
- **No text shadow in TTF-rendered UI**; the 1 px shadow belongs to the Minecraft bitmap font
  (`+1,+1`, colour `0x33000000` when enabled). [LOCAL 65/13]
- **No anti-aliasing in game**: integer coordinates only, measure with the font's own width function,
  never count characters. Ellipsis by fitting the longest prefix + `...`. [LOCAL 13]
- **Minimum legible size 10 px** in game, 12 px on web. [INFERRED]
- Text colour is the palette's text token, never pure white on the menu (menu text is
  `#C1C0BE` warm, HUD text is pure white). [LOCAL 42/56]

---

## 3. Spacing and layout

### 3.1 The unit

- **4 px is the base unit** for control spacing, chip gaps, rail gaps, insets and radii steps.
  Launcher CSS uses a 4 px step scale (`--spacing-4` = 1 rem). [LOCAL 16/52]
- 8 px is the panel gap (grid gap, tab gap, rail padding).
- 2 px is the screen-edge pad (HUD anchors, keep-on-screen).
- 0.5 px is the hairline.

### 3.1.1 Spacing scale

`0, 0.5, 1, 2, 3, 4, 6, 8, 10, 12, 14, 16, 20, 24, 30, 32`.

### 3.2 The 492x303 host

The same host is the mod menu, the settings screen and the native cosmetics fallback. It is the
single most recognisable Lunar metric. [LOCAL 52/87/78]

| Region | Value |
|---|---|
| Panel | `492 x 303`, centred at `(sw/2 - 246, sh/2 - 151.5)` |
| Header | `32` high, divider `0.5` at `y+32.5` |
| Tab strip | centred, `y+8`, tabs `16` high, width `font(text)+16`, `8` gaps |
| Close button | `16x16` at `(w-24, 8)` |
| Profile rail | `(0, y+42, 105, h-70)`, radius 8 |
| Rail footer | `(0, y+h-20, 105, 19)`, radius 7 (or `y+h-66, 105, 38`) |
| Content | `(x+110, y+42.5, w-115, h-48)` |
| Footer | `18` high (doc 13's adaptation) |
| Panel radius | outer `4`, inner `3.25`, outline `5`, header `5` |
| Minimum | `320x180`; below `80` fall back to full screen [LOCAL 13] |

Doc 13's derived regions (body `0,33,W,H-51`, content `110,42,W-115,H-64`) reconcile with the verified
constants above once the footer is added; treat 52/87 as canonical and 13 as the derived layout. [INFERRED]

### 3.3 Content insets

- Panel inner text inset: **4 px** (Lunar HUD text inset is also 4). [LOCAL 56/90]
- Detail pane: header 25 high; description wrap at `width-12`, 8 px line pitch from `y+28.5`;
  option list starts `y+27 + description height`. [LOCAL 52]
- Option rows are full width; "half" options split into two columns of `w/2`; non-list options are
  indented **15 px**; group headers are not indented. [LOCAL 52/87]
- Rail rows: pitch 16, row 14, icon at `x+2`, label at `x+12`, pencil at `x+95`. [LOCAL 52]

### 3.4 Card grid

[LOCAL 52 §3.3]

```
card 115 x 112 (compact 115 x 22)
gap 8 both axes
x = panelX + (115 + 8) * col
y = panelY + 22 + (112 + 8) * row
col = index % 3, row = index / 3
```

Top row of the tab: category chips at `y+1` (14 high), sort icon 14x14, layout icon 14x14, then the
search field at 14 high to the right edge.

### 3.5 Locker (cosmetics web) grid

[LOCAL 78 §3.4] Cell `185 x 225`, gap `10`, scrollbar reserve `16`, overscan 2 rows, 8 items flushed
per frame.

```js
cols = max(1, floor((width - (hasScrollbar ? 16 : 0) + gap) / (minItemWidth + gap)))
rows = ceil(totalItems / cols)
needsScrollbar = rows*itemHeight + max(0, rows-1)*gap > height
visibleRows = ceil((height + gap) / (itemHeight + gap)) + 1
```

Outfit rows are single-column: `minItemWidth: 9999`, `itemHeight: 198`.

### 3.6 Launcher layout

Window default `1400x800`, minimum `1120x800`; settings window `900x700` (small `475x700`, min
`375x300`), sidebar `300` (300..350), content padding 24, gap 24/16/12. Owner mockup stage
`1120x720`, titlebar 40, rail 64 with 40x40 icons at radius 10, main split `1fr 348px`, gap 20,
hero min-height 260. [LOCAL 16/87/mockup]

---

## 4. Shape and elevation

### 4.1 Radii

| Element | Radius | Evidence |
|---|---|---|
| Panel outer | 4 | [LOCAL 52/87] |
| Panel inner fill | 3.25 | [LOCAL 87] |
| Panel outline pass | 5 | [LOCAL 87] |
| Header (top corners) | 5 | [LOCAL 87] |
| Detail pane header / body | 8 top / 12 bottom | [LOCAL 52] |
| Rail list / rail footer | 8 / 7 | [LOCAL 87] |
| Profile row | 5 | [LOCAL 52] |
| Tab / chip | 4 | [LOCAL 52/42] |
| Card (full) | 6 | [LOCAL 52] |
| Card (compact) | 3 | [LOCAL 52] |
| Popup card / tooltip | 4 | [LOCAL 95/42] |
| Toggle | 5 (track), 2.5 (knob) | [LOCAL 52] |
| Button (chat popup option) | 3 | [LOCAL 95] |
| Badge / swatch backing | 4 | [LOCAL 52] |
| Launcher window / panel / control / chip | 14 / 10 / 8 / 999 | [LOCAL mockup] |
| Web tokens | 2, 3, 4, 5, 6, 8, 10, 12, 16, 20, 24, circle 50% | [LOCAL 16] |

### 4.2 Border and outline

- 0.5 px hairline inside panels and for dividers (`0x20FFFFFF`).
- 1 px outline for HUD borders, popups and chips.
- The menu panel draws **three passes**: outer at `x-1` radius 4 (`0x601E1E1E`), fill at `x` radius
  3.25 (`0x401E1E1E`), outline radius 5 (`0xB21A1818`). This triple pass is the signature. [LOCAL 87]
- Popup cards draw outer pass `radius+1` (`0xAF000000`), border pass `radius` (`0x40252525`), inner
  pass at `(x+1,y+1,w-2,h-2)` radius `-2.25` (`0x20FFFFFF`). [LOCAL 95]

### 4.2.1 Draw primitives

`LcuiScreen` exposes the shape vocabulary by method number: `method53/56` = rounded rect fill,
`method51` = corner cuts, `method94` = rect, `method101` = 9-slice-ish panel with per-corner flags,
`method106` = rounded header, `method117` = rounded outline. Rounded rects are four quarter-discs of
four triangle segments each, from a 5-point `cos/sin(k*PI/8)` table - no textures, no shaders for the
base geometry. [LOCAL 56/87]

### 4.3 Shadows and elevation

- In-game: **no drop shadows on panels**. Depth comes from alpha stacking (outer -> fill -> outline)
  and from text shadow only. [INFERRED from 87/95]
- Popup cards: a single outer pass (`0xAF000000`) rather than a blur. [LOCAL 95]
- Launcher web: real box-shadows are allowed (`0 40px 120px -40px #000`, `0 0 0 1px #ffffff08` in the
  owner mockup; card shadow `#11111B` in the Mocha example). [LOCAL mockup/90]
- Elevation ladder: canvas -> panel -> raised -> popup/modal. Each step is +1 surface token, never a
  lighter hue. [INFERRED]

### 4.3.1 Gradients

- Card hover is a two-stop vertical gradient `0x20575757 -> 0x50676767`. [LOCAL 42]
- Launcher background is `250deg #202128 -> #07090D`; launcher accent gradient `#00C2FF -> #007DA5`;
  success gradient `45deg #07D35C -> #00FF65`. [LOCAL 16]
- Owner mockup launch button `linear-gradient(180deg,#4ad6ff,#1FC7FF)` with an inset top highlight.
  [LOCAL mockup]
- No gradient on in-game panel fills; they are flat alpha. [INFERRED]

---

## 5. Component anatomy

All dimensions in GUI-scaled units (DIP) unless noted. "1.8.9 DIP" = one GUI-scale unit.

### 5.1 Panel

- Three rounded passes (outer/fill/outline) at radii 4 / 3.25 / 5, offsets `x-1` and `y+1`.
- Header 32 high, radius 5 top, wash `0x36000000`, divider 0.5 px `0x20FFFFFF` at `y+32.5`.
- Optional rail 105 wide, radius 8, at `y+42`, height `h-70`.
- Content inset `x+110, y+42.5`, width `w-115`.
- Never opaque. Never a 1 px solid light border all round; the border is a dark offset pass.

### 5.2 Tab strip

- Centred at `y+8`, height 16, width `font(text)+16`, gap 8.
- Active text `0xFFBEC3BD`, idle `0x96BEC3BD`.
- Lunar has **no underline** on the active tab; doc 13's 2 px accent underline is our addition
  [INFERRED]. Keep the text-weight change if an underline is used.
- Close 16x16 at `(w-24, 8)`, glyph centred, hover brightens.

### 5.3 Chip / pill

- Height 14, width `text+16`, radius 4, gap 4, letter-spaced label.
- Selected fill `0x60A2A2A2`, idle `0x20A2A2A2`; hover brightens text only, not fill.
- Special blue chip `0x805788D2`.
- Profile pill (launcher mockup): radius 999, padding 5x11, surface fill, border, 8x8 square swatch.
- Single-select categories; disabled chips drop to `0xFF606870` and stop responding. [LOCAL 13]

### 5.4 Card

**Full card 115x112** [LOCAL 52 §3.6]:
- Fill: hover gradient `0x20575757 -> 0x50676767`, base `0x20E2E2E2`, radius 6.
- Star 11x11 at `(x+3, y+3)` (hover or favourited only).
- Icon 26x26 centred at `y + h/2 - 40`.
- Name centred at `y + h/2 - 3`.
- Gear row 20 high at `y+h-40`.
- Enable pill full width, 20 high at `y+h-20`, radius 10, inner 5.

**Compact card 115x22** [LOCAL 52]:
- Radius 3, icon 10x10 at `(x+6, y+6)`, name at `x+20` (`x+6` with no icon),
  `ROBOTO_12_LIGHT` `0xFFB5B5B5`, enable toggle 22x22 at the right edge.
- Locked / override states add a tooltip with the allowed/disallowed description, upper-cased,
  radius 5, background `Integer.MIN_VALUE`.

**Web locker cell** 185x225 with 10 gap; grid is viewport-reflowed. [LOCAL 78]

### 5.5 Option row

- Row pitch 20 (14 for keybind rows), full width, divider optional.
- Label `ROBOTO_18_LIGHT` `0xFFC1C0BE` at `x+8`, width `min(160, 55%)`.
- Widget right-aligned at `x+w-8`; reset 8x8 appears on hover.
- Non-list options indented 15; group header 14 high, not indented.
- Descriptions live in tooltips, never inline - rows never grow. [LOCAL 13/52]

### 5.6 Toggle switch

- **Real Lunar boolean row** [LOCAL 42]: track 30x10, radius 5, at `y+2`; knob 20x10; label at
  `knob+10, y+3`; click anywhere on the row flips; knob slides over **100 ms**; on green, off red.
- **Card enable pill** [LOCAL 42]: 30x10, radius 10, inner 5.
- **Our own shell** [INFERRED 13]: 12x6 track with a 4x4 knob is a *different* widget - do not call it
  Lunar's toggle.
- Colours: on `0xAF29D67A` (hover `0xFF29D67A`), off `0xAFDE2152` (hover `0xFFDE2152`), inner shadow
  `0x36000000`, hover track `0x40E2E2E2`.

### 5.7 Slider

[LOCAL 52 §3.9]
- Height 14, inset 4 each side.
- Track `h/4` tall at the vertical centre; handle `h/3`.
- `pad = (width - trackW)/2`, `trackW = width - h/3*2`.
- `t = (mouseX - x - pad)/trackW`; `t<=0.01` snaps to min, `t>=0.99` to max.
- Shift precision step `10^floor(log10(max-min))/10`, rounded to that step.
- Value display interpolates 500 ms, then 250 ms.
- Notches: one per integer unit, capped 20, alpha fades in at 40/255 per frame.
- Handle alpha animates to 255 on hover at 40 per frame.
- Multi-value variant: one 16x12 field per value at 20 pitch plus "apply to all".

### 5.8 Dropdown

- Sort / filter trigger: 14x14 icon (or a 14-high pill with label + chevron), `triangle.png` mask as
  the arrow.
- Popover: max 8 rows x 14 high, 4 px scrollbar. [LOCAL 13]
- `DynamicDropdownOption` is declared a `DROPDOWN` but renders as a slider over the provider's list -
  the one place where the type name lies. [LOCAL 69]
- Enum chips may be used instead when <= 4 values fit. [INFERRED 13]

### 5.9 Text field

- Search: `100x14` in the settings tab, 14 high in the mods top row. [LOCAL 52/87]
- Text `0x90FFFFFF`, placeholder `0x30FFFFFF`; icon (magnifier) 8x8 or 12x12.
- Caret 1 px, blink 500 ms in options [INFERRED 13], 6 ticks on / 6 off (300 ms) in chat [LOCAL 95].
- No focus ring in Lunar's native shell; our own shell adds a 1 px accent ring inset 1 [INFERRED 13].

### 5.10 Colour picker

[LOCAL 52 §3.8]
- Collapsed height 14, expanded **80**.
- Header: name `ROBOTO_16_LIGHT` at `(x, y+1.5)`, hex `#AARRGGBB` right-aligned at `x+w-68`,
  swatch 10x10 at `x+w-84`, favourite 6x6 at `x+w-18` (non-default only), reset 6x6 at `x+w-8`.
- Expanded box `(x, y+14, 112, h-20)` radius 4, fill `0x20000000`.
- SV square `(x+118, y+14)` size `114 x (h-20)`; per-pixel `HSBtoRGB(hue, u, 1-v)`, cached per hue,
  uploaded as a dynamic texture and deleted on close.
- Hue column `(x+238, y+14, 9, h-20)`; alpha column `(x+252, y+14, 9, h-20)` with the marker at
  `1-alpha/255`.
- Separators 0.5 wide at `x+266`, `x+295`, `x+314`, colour `0x20A2A2A2`.
- Swatch grid: 12 defaults in 6 rows x 2 at `x+271.5, y+15+10*row`, 8x8; 6 recent at `x+301`;
  12 saved at `x+318.5`; backing 8x8 radius 4 `0x35000000`.
- Hex field `45x10` at `(x+w-68, y+2.5)`, max 8 chars, non-hex stripped, upper-cased, zero-padded.
- Assets `ui/components/hue_selector.png` (20x124) and `alpha_selector.png` (20x124) exist in both
  asset trees. [LOCAL 16]

### 5.11 Keybind chip

[LOCAL 52 §3.10 / 87 §5.1]
- Chip `textWidth x 12` at `(x + w - 12 - textWidth, y+2)`; the settings reference quotes `70x12` at
  `x+w-82`, row 14.
- Normal text `0xFFBEC3BD`; clash `0xFFD94242`.
- Armed capture shows `?`; Esc clears to `KEY_NONE`; left click while armed clears; mouse 2..5 map to
  `KEY_MOUSE(n+1)`; modifiers combine into one combo.
- Reset 8x8 at `(x+w-9, y+3)` when non-default.
- Clash tooltip 14 high, radius 4, fill `0x90000000`, white text at +12.5/+9.

### 5.12 Profile row

[LOCAL 52 §3.2]
- Rows start `y+43`, pitch 16, row height 14, full 105 width, radius 5.
- Icon 8x8 at `x+2` (label then `x+12`, else `x+8`), label letter-spaced, pencil 8x8 at `x+95` with a
  9-10 px hit region.
- Active row `0x20FFFFFF`; icon `0xA6FFFFFF`; label `0xAFFFFFFF`; pencil `0x33FFFFFF`.
- Profile cap 8; ninth is disabled with a tooltip.

### 5.13 Toast / notification

[LOCAL 56/16/95]
- Max width 200, anchor TOP_RIGHT by default, duration 2,500 ms.
- Fill `0xAF000000`, accent border `0x40252525`, radius 4 [INFERRED], inner padding 6-8 [INFERRED].
- Title bold, body `ROBOTO_12_LIGHT`; icon 24x24 when present (`notifications/info-24x24.png`,
  `warning-24x24.png`).
- Entrance: fade + 8 px slide (top centre) or 205 px horizontal slide (side anchors), exponential
  smoothing `k = 1 - exp(-dt*15)` (tau ~66.7 ms), skip draw below alpha 0.05, remove below ease 0.01.
- Never stack more than `maxShown` (1..10, default 5); overflow shows `+N more`.

### 5.14 Tooltip

- Fill `0xB4000000`, text white, `ROBOTO_12_LIGHT`, wrap at 150 px, line pitch 8, radius 4.
- Locked-card tooltips use radius 5 and `Integer.MIN_VALUE` background. [LOCAL 42/52]
- Appears on hover only; never on keyboard focus in the native shell. [INFERRED]

### 5.15 Popup (chat popup / modal)

[LOCAL 95 §2.2-2.5]
- Card width 200, gap 4, side inset 5, top-centre Y 50.
- Layout inside: title `(6,6)` bold truncated; countdown right-aligned at y 6; close x at
  `(195 - w("x"), 5)`; description lines `(6, 16 + 10i)` max 5 wrapped at 188; progress bar
  `(4, h-3.5, 192*fraction, 1)`; option buttons on one row at `y = 16 + 10*lines + 2`, height 12,
  radius 3, equal widths `(188 - 3*(n-1))/n`.
- Height `= (options == 0 ? bodyBottom : optionRowY + 12) + 6`, `bodyBottom = 16 + lines*10`.
- Hit boxes: card `[0,200) x [0,h)`; close `[186,200) x [0,16)`; option slots on the button row.
- Modal backdrop on web fades to `rgba(0,0,0,0.5)` over 200 ms with content `y:30 -> 0`. [LOCAL 78]

### 5.16 Scrollbar

- 4 px wide at `x+w-6`; track `0x203D3D3D`; thumb `0x20E2E2E2`, hover `0x60E2E2E2`.
- Thumb height `max(min(h*h/content, h), min(16, h/2))`.
- Wheel accumulates and rounds in steps of 5; dragging the thumb jumps proportionally.
- Web settings scrollbar: 16 track, 6 visible thumb, radius 16, min 36. [LOCAL 87]

### 5.17 Icon button

- Sizes: 8x8 (pencil, reset), 14x14 (sort, layout, reset defaults), 16x16 (close, checked), 17x17
  (eye, exit), 18x18 (arrows), 20x20 (feature row, HUD layout, profiles), 24x24 (keybind, info,
  warning), 40x40 (cosmetic categories), 52x52 (feature detail / settings categories), 64x64 (menu
  entry), 128x117 (animated logo layer).
- Icon is a white mask tinted at draw time; hit box is icon + 2 px, or the documented padded rect.
- Hover: brighten the tint one step; press: brighten two or switch to the accent.
- Never scale a pixel icon non-integer.

---

## 6. Iconography

[LOCAL 16 §1.3, 52, 78, 90]

- **Sizes**: 8, 12, 14, 16, 17, 18, 20, 24, 32, 40, 52, 64. The working set is 8/12/14/16/18/20/24/52.
  Feature icons ship in pairs: 20x20 for rows, 52x52 for the detail pane.
- **Style**: flat filled glyphs, no outline-only set, no gradients, no shadows, no rounded caps to
  speak of. White masks tinted at draw time.
- **Colour**: `0xFFB5B5B5`-`0xFFFFFFFF` for idle chrome, accent for active, semantic red/green/gold
  only where the meaning is semantic (padlock = locked, clash = red, online = green).
- **Alignment**: icon and text are vertically centred on the same baseline; the text baseline is
  `y + h/1.88 - lineH/2 + 0.5` - keep the 1.88 divisor. Icon+text rows reserve a 16 px icon column and
  offset text `+24 x`.
- **Do not** recolour the logo or the Mojang mark; they carry their own colour (the logo is a mask, the
  Mojang mark is `#EF323D`).
- Categories use a consistent 40x40 glyph in the locker, 52x52 in settings.

---

## 7. Motion

[LOCAL 90 §5, 95 §2.5, 52, 42, 65; durations marked INFERRED are the house token set]

| Token | Duration | Use |
|---|---|---|
| `motion.instant` | 0 ms | Snapping, guide lines, scroll offsets |
| `motion.micro` | 100 ms | Toggle knob, hover wash, fill tint |
| `motion.fast` | 120 ms | Fastest UI transition |
| `motion.base` | 150 ms | Standard transition (menu hover, mockup `.15s`) |
| `motion.standard` | 200 ms | Editor fade-in, modal backdrop, panel default |
| `motion.emphatic` | 250 ms | Double-click reset window, slider display second phase |
| `motion.slow` | 350 ms | Card drag pickup delay, long fade |
| `motion.long` | 500 ms | Slider value interpolation, editor highlight |
| `motion.entrance` | 1000 ms | Editor scale/fade in [DOC, not verified - 56 §4.3 marks it INFERRED] |
| `motion.pulse` | 1200 ms | Chat tab active pulse (300 ms half-cycle, squared) |
| `motion.ticker` | 5000 ms | Menu animation ticker |

Easings:
- `cubic ease-out` = `1-(1-t)^3`; used for entrances and fades. [LOCAL 90]
- `ease-out-quart` = `1-(1-t)^4`; house token for large surfaces [INFERRED].
- Exponential smoothing `k = 1 - exp(-dt*15)` for popup and toast motion. [LOCAL 95]
- Squared ease for the chat pulse (`t *= t`), linear approach for continuous values. [LOCAL 95/90]

What animates: opacity, offset, scale, colour/alpha, knob position, value text.
What never animates: a control's layout size or position, list reflow, scroll position, snap guides.

---

## 8. Layout grids and anchors

### 8.1 HUD anchors (10, exact)

[LOCAL 56 §1.3] Enum: `TOP_LEFT, TOP_CENTER, TOP_RIGHT, MIDDLE_LEFT, MIDDLE_CENTER, MIDDLE_RIGHT,
BOTTOM_LEFT, BOTTOM_CENTER_L, BOTTOM_CENTER_R, BOTTOM_RIGHT`. (Doc 12 says 11; the enum has 10 - the
"11" was a count error, not a missing anchor.)

```
PAD = 2.0
BOTTOM_CENTER_REACH = 30.0

anchorOriginX(a, W, w):
  LEFT family       -> 2
  CENTER family     -> W/2 - w/2
  RIGHT family      -> W - w - 2
  BOTTOM_CENTER_L   -> W/2 - w + 30
  BOTTOM_CENTER_R   -> W/2 - 30

anchorOriginY(a, H, h):
  TOP family        -> 2
  MIDDLE family     -> H/2 - h/2
  BOTTOM family     -> H - h - 2

edgeRateX(a, w):
  LEFT -> 2 | CENTER -> -w/2 | RIGHT -> -w-2 | BOTTOM_CENTER_L -> 30-w | BOTTOM_CENTER_R -> -30
edgeRateY(a, h):
  TOP -> 2 | MIDDLE -> -h/2 | BOTTOM -> -h-2

scalePivot = origin - edgeRate * scale
```

Offsets are applied at `1/scale` while the origin is evaluated in unscaled GUI space, so scaling grows
the element away from its anchor edge. `fromMouse` picks the anchor by screen thirds, with the bottom
middle band split at `W/3 + W/6`.

Element chrome: radius exactly 4 when `roundedCorners` else 0; text inset 4; baseline
`y + h/1.88 - lineH/2 + 0.5`; alpha floor 4 so invisible text stays hittable. [LOCAL 56]

### 8.2 HUD editor overlay

[LOCAL 56 §4.1]
- Handles 8x8 (gear, X) with 8 px hit padding; scale handle 5x5 `0xFF7FFFD4`.
- Snap: centre 5.0, edges 2.0; guide `0xFFD93CFF`; drag threshold 3.0; clamp 2 px on screen.
- Undo cap 50 groups keyed by `stepId`; double-click / RMB reset 250 ms; scale rounded 0.01.
- 3x3 thirds anchor overlay mirrors the anchor model.
- Editor chrome is its own surface family (darker, more opaque) and must never leak into the HUD.

### 8.3 Menu 3-column grid

`x = panelX + 123*col`, `y = panelY + 22 + 120*row`, `col = index%3`, `row = index/3`. The same
`panelIndex = row*3 + col` assignment drives persistence order. [LOCAL 52/56]

### 8.4 Launcher grid

12-column CSS grid at >=1280, 8 at >=768, 4 below; spacing on the 4 px scale; breakpoints 640, 768,
1024, 1100, 1280, 1536. [INFERRED from 16 tokens]

---

## 9. Do / Don't and the review checklist

### Do

- Use translucent near-black surfaces and let the world show through.
- Use one accent for state, semantic colour for meaning, neutrals for everything else.
- Draw panels as offset rounded passes (outer, fill, outline), not a solid border.
- Keep the 492x303 host and its region map when building a menu.
- Set labels in Roboto Light, small labels in spaced uppercase, HUD in the Minecraft font.
- Keep radii in the 3-6 range for controls, 8 for containers, 4 for chips and popups.
- Snap to integers in game; measure text with the font's own width function.
- Keep rows fixed-height; put long text in a tooltip.
- Animate opacity/offset/scale only.
- Preserve the icon mask + tint model.

### Don't

- Don't use opaque black panels or pure-white borders.
- Don't introduce a second accent or a rainbow of category colours.
- Don't use a drop shadow on an in-game panel.
- Don't grow a row to fit a description.
- Don't scale pixel icons or text by a fraction.
- Don't animate layout size, list reflow or scroll.
- Don't mix HUD chrome (`0x6F` alpha) with editor/menu chrome.
- Don't call a 12x6 toggle "Lunar's toggle" - Lunar's is 30x10.
- Don't bake a colour into a logo or icon asset.
- Don't add a decorative element that carries no state.

### Review checklist (each item pass/fail)

1. Surfaces are translucent and the background is perceptible through the panel.
2. Exactly one accent hue is used for state; semantics use red/green/gold only.
3. The panel uses the three-pass rounded draw (outer/fill/outline) with radii 4/3.25/5.
4. Header is 32 high with a 0.5 px divider at `y+32.5`.
5. The host is 492x303, or the deviation is deliberate and documented.
6. Rail is 105 wide, content starts at `x+110`.
7. Tabs are 16 high, `font+16` wide, 8 gap, centred at `y+8`.
8. Cards are 115x112 (or 115x22 compact), 3 columns, 8 gap.
9. Radii come from the ladder: 3, 4, 5, 6, 8, 12.
10. Type is Roboto Light / Raleway / Minecraft, at a documented size.
11. Colour is ARGB with the alpha from the ladder (12.5/25/38/50/69/100).
12. Icons are white masks at a standard size (8/12/14/16/18/20/24/52), tinted not coloured.
13. Hairlines are 0.5 px, borders 1 px.
14. HUD elements keep radius 4, inset 4, baseline `h/1.88`.
15. Motion uses the token durations and only animates opacity/offset/scale.
16. Scrollbars are 4 px with the documented thumb formula.
17. Hover/selected/disabled states are all present and distinct.
18. Text is integer-aligned with no anti-aliasing in game.
19. Nothing overlaps opaquely without an occlusion strategy.
20. Every colour in the mock is traceable to a token in this document.

---

## 10. How to use this document

This is the reference layer for a future `lunar-design` skill. The skill should:

1. Load this file as the single source of tokens and metrics, never re-derive them.
2. Ask only for the surface being built (launcher page, in-game menu, HUD element, locker page,
   popup) and pick the matching palette table from section 1.
3. Emit code against the host's real toolkit - `LcuiScreen`-style Java for in-game, CSS/DM Sans for
   web - with the token names from this document in comments or CSS variables.
4. Run the section 9 checklist as the acceptance gate before shipping.

Suggested skill front matter: id `lunar-design`, description "Produce Lunar-designer-style UI:
in-game menus at 492x303, HUD elements with 10 anchors, chat popups, launcher/locker web pages. Use
when a task asks for a Lunar look, a client menu, a HUD panel, or a cosmetics-page layout."

---

## 11. Source map and gaps

| Area | Best source | Status |
|---|---|---|
| Menu shell geometry | research/52, 87 | Verified twice |
| Menu palette | research/42 §2.4, 52 §3.7 | Verified |
| HUD anchors and chrome | research/56 | Verified |
| HUD default colours | research/56 §2 | Verified |
| Chat/popup geometry | research/95 | Verified |
| Chat/main-menu metrics | research/65 | Verified |
| Cosmetics grid | research/78 | Verified |
| Settings pages | research/87 | Verified |
| Launcher tokens | research/16 §3.3, 4.2 | Verified |
| Owner mockup | design-mockups/ojbs-ui-demo.html | Local direction, not Lunar |
| Option widget type map | research/69 | Verified |

Known gaps (do not invent values for these):
- Exact in-game widget tint per state for every widget (only the menu and notification constants are
  known). [16 §8]
- Which TTF each in-game text style uses per element (obfuscated call sites). [16 §8]
- Launcher sidebar width and topbar height (component props only). [16 §8]
- 108-option widgets research does not exist in this tree.
- Runtime pixel screenshots of the menu were never captured (research/64 proves the GL context but not
  the font atlas), so any claim beyond decompiled constants is marked [INFERRED].
