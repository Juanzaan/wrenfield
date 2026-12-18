# 16 - Lunar GUI/HUD asset inventory (in-game + launcher)

**Desk:** research subagent, read-only over the local install; 2026-12-18. **Deliverable:** this file + staged assets under `research/16/lunar-ui/` (see §7). No code, docs or other files touched; no commits.

**Tags:** `[LOCAL]` read directly from this machine (Lunar install or repo), `[DOC]` from an earlier research file or Lunar-doc-derived material, `[INFERRED]` my inference from the cited facts.

**Sources:** `%USERPROFILE%\.lunarclient\offline\multiver\lunar.jar` (20,927 entries, 70,850,623 B), `...\lunar-lang.jar`, `%USERPROFILE%\.lunarclient\textures\assets\lunar\`, `...\jit\assets\lunar-jit\`, `...\ui\<sha1>\`, `%LOCALAPPDATA%\Programs\Lunar Client\resources\app.asar` (24,127,994 B), plus repo docs 08/13/15.

## 0. Key findings

- **There is no `assets/lunar/gui/`, `hud/` or `menu/` directory in this build.** `[LOCAL]` The whole `assets/` tree is 1,022 entries; the GUI-relevant roots are `assets/lunar/ui/` (27 PNG), `assets/lunar/icons/` (504 files), `assets/lunar/animatedlogo/`, `assets/lunar/logo/`, `assets/lunar/font/`, `assets/lunar/fonts/`, `assets/lunar/textures/font/`.
- **Lunar's in-game UI is drawn in code, not from panel art.** `[DOC 08]` `LcuiScreen` draws rounded rects, gradients, circles, 9-slice corner cuts and text; textures are mostly white/alpha **masks** tinted at draw time. `[LOCAL]` every sampled GUI texture averages to `#FFFFFF` over its opaque pixels (exceptions in §4).
- **Fonts:** Lunar adds an emoji bitmap provider on top of the vanilla font and ships 14 Roboto/Raleway TTFs for its own UI. It does **not** ship `avn`. `[LOCAL]` (§2)
- **Launcher design system is fully tokenised:** 932 CSS custom properties in `dist/assets/consts.css`; body font DMSans, display font Panton, Minecraft and Roboto Mono also loaded. `[LOCAL]`
- **Launcher window geometry is in the Electron main process, not CSS:** main 1400x800 default, 1120x800 minimum. `[LOCAL]`

## 1. In-game GUI texture inventory

### 1.1 Roots and counts (`lunar.jar`) `[LOCAL]`

| Root | Files | Format | Role |
|---|---:|---|---|
| `assets/lunar/ui/**` | 27 | PNG (2 with `.mcmeta` under apollo only) | Shape masks, checkbox, colour pickers, widget mockup sheets, category icons |
| `assets/lunar/icons/**` | 504 | 490 PNG, 14 SVG | Every icon: menus, features, cosmetics, HUD editor, main menu, sort, stars |
| `assets/lunar/animatedlogo/**` | 20 | PNG | 8-piece animated logo, 64 and 128 sizes, seasonal hats |
| `assets/lunar/logo/**` | 18 PNG + 1 SVG | PNG/SVG | Brand lockups, 16-256 px marks |
| `assets/lunar/backgrounds/**` | 59 | PNG | 6-face panoramas + splash art per theme |
| `assets/lunar/cursors/**` | 7 | PNG | Windows resize/ibeam/move/unavailable/link cursors |
| `assets/lunar/font/emoji.json` | 1 | JSON | Emoji font provider definition |
| `assets/lunar/textures/font/emoji_0..7.png` | 8 | PNG 512x512 | Emoji glyph sheets |
| `assets/lunar/fonts/*.ttf` | 14 | TTF | Roboto x12, Raleway x2 |
| `assets/minecraft/textures/gui/checkbox.png` | 1 | PNG | Only vanilla GUI texture overridden in the jar |

### 1.2 `assets/lunar/ui/**` - every file `[LOCAL]`

| Path (under `assets/lunar/ui/`) | px | Bytes | Looks like |
|---|---|---:|---|
| `r_rect-120x120.png` | 120x120 | 3,433 | Rounded-rect mask sheet (4 variants: filled/outline, light/dark) - nine-slice source for panels/cards |
| `r_rect-120x60.png` | 120x60 | 2,069 | Rounded-rect mask, wide variant - button/row nine-slice |
| `widgets-188x120.png` | 188x120 | 3,834 | Widget sheet mockup: panel, button, toggle, slider, swatches (blue/red tints) |
| `widgets-188x180.png` | 188x180 | 5,774 | Widget sheet: more controls (toggle track, slider handle, blue accent) |
| `widgets-248x180.png` | 248x180 | 6,463 | Widget sheet: rounded rects, slider bar, toggle, checkbox/swatch grid |
| `checkbox-32x16.png` | 32x16 | 672 | Two 16x16 checkbox states (unchecked, checked) |
| `circle.png` | 64x64 | 18,532 | Filled circle mask (radio/knob/avatar) |
| `circle_outline.png` | 64x64 | 18,898 | Circle outline mask |
| `circle_small.png` | 16x16 | 17,851 | Small filled circle mask |
| `circle_outline_small.png` | 16x16 | 17,939 | Small circle outline mask |
| `triangle.png` | 208x183 | 21,358 | Triangle mask (dropdown arrow) |
| `components/hue_selector.png` | 20x124 | 1,125 | Vertical hue gradient for the colour picker |
| `components/alpha_selector.png` | 20x124 | 702 | Vertical alpha/checker gradient |
| `icons/eye-17x17.png` | 17x17 | 387 | Bug-report eye |
| `icons/eye-closed-17x17.png` | 17x17 | 486 | Hidden state |
| `icons/pencil-17x17.png` | 17x17 | 314 | Edit profile |
| `setting/general-52x52.png` | 52x52 | 1,087 | Settings category icon |
| `setting/performance-52x52.png` | 52x52 | 1,071 | Settings category icon |
| `setting/controls-52x52.png` | 52x52 | 2,039 | Settings category icon |
| `hud-layout-20x20.png` | 20x20 | 387 | Edit-HUD-layout button |
| `profiles-20x20.png` | 20x20 | 494 | Profiles |
| `arrow-down-18x18.png` / `next-18x18.png` / `back-20x20.png` | 18x18 / 18x18 / 20x20 | 320 / 205 / 366 | Paging/back chevrons |
| `mojang-26x22.png` | 26x22 | 794 | Mojang logo, the one saturated GUI icon (dominant `#EF323D`) |
| `windows-18x18.png` | 18x18 | 292 | OS window icon |
| `images/crystal-hollows-map.png` | 640x640 | 79,869 | Map illustration used by a UI screen |

### 1.3 `assets/lunar/icons/**` - grouped `[LOCAL]`

| Folder | n | Size pattern | Category |
|---|---:|---|---|
| `(root)` | 49 | 24x24 (13), 16x16 (8), 64x64 (8), 17x17 (4) | Menu/brand/action icons: `exit-17x17`, `pencil-64`, `star-64x64`, `play`, `menu`, `compass`, `moon-64`, `sun-64`, `refresh-16x16`, `reset-settings-24x24`, `reset-position-24x24`, `keybind-24x24`, `large-menu-24x24`, `compact-menu-24x24`, `icons.png` (512x512 atlas), `compass-modern.png` (1186x122), `sneaking/sprinting` (144x144) |
| `features/` | 253 | 20x20 (125) + 52x52 (124) + 18x18 (3) + 50x50 (1) | One icon per mod, small for rows and large for the detail pane: e.g. `fps`, `cps`, `keystrokes`, `armorstatus`, `cooldowns`, `crosshair`, `waypoints`, `scoreboard`, `potion_effects`, `zoom` |
| `cosmetics/` | 29 | 40x40 (18), 32x32 (6), 28x28 (2), 20x20, 16x16 | Cosmetic categories (hat, cloak, wings, pet, aura, mask, shoes, ...), back arrow, cart, padlock |
| `mainmenu/` | 22 | 20x20 (5), 96x96 (2), 24x24 (2), 17x17 (2), 1280x360, 360x60 | Title-screen buttons (modmenu 64x64, cosmetics, globe, camera, music, skin-changer, realms, replaymod, flashback) + seasonal art |
| `mainmenu/anniversary/` | 72 | 60x82 each | 12 colour variants x {burst1-3, lc, moon, moon-burst1-3, normal} |
| `settings/` | 7 | 16x16 (3), 18x18 (2), 32x32, 12x12 | Checked/cog/reset/arrows |
| `sort_icons/` | 4 | 24x24 | `alphabetical`, `custom`, `last_modified`, `normal` |
| `stars/` | 6 | 26x28 (4), 64x64, 12x12 | Favourite star, 4 Lunar colour variants |
| `profiles/` | 5 | 20x20 | `apple`, `clock`, `crossed-swords`, `hypixel`, `mouse` |
| `assets/` | 35 | 16x16 (12), 17x17, 12x12, 28x28 ... | Small chrome: accept/deny, arrows, controller, cosmetic/emote 28x28, magnifier 12x12, media 32x32, speaker/mute |
| `rewind/` | 8 | 16x16 (6), 24x24 (2) | Replay controls |
| `notifications/` | 2 | 24x24 | info, warning |
| `waila/`, `radio/`, `auth/` | 3 | 32x32, 48x48, 32x32 | Misc |

### 1.4 Main menu / branding `[LOCAL]`

| Asset | px |
|---|---|
| `animatedlogo/128/logo_128_no_stars.png` + `logo_128_star_1..8.png` | 128x117 each |
| `animatedlogo/128/logo-anniversary-hat.png`, `logo-santa-hat.png` | 256x234 |
| `animatedlogo/64/logo_64_no_stars.png` + `logo_64_star_1..8.png` | 64x59 |
| `logo/logo-16/24/32/64/100x100/128x117/256x256.png` | 16x16, 24x24, 32x32, 64x64, 100x100, 128x117, 256x256 |
| `logo/logo-branding-215x33.png` (actual 216x33), `logo-branding-light-215x33`, `-light-430x66`, `-thick-300x60`, `-thick-440x88`, `-thick-logo-390x60` | brand lockups |
| `backgrounds/splash.png` and per-theme `splash.png` | 427x240 |
| `backgrounds/panorama_0..5.png` | 256x256 (japan theme 512x512) |
| `backgrounds/post-default-403x171.png`, `dirt_background.png` | 403x171, 16x16 |
| `apollo/button_circle.png`, `button_circle_border.png` | 256x256 (`.mcmeta`: blur+clamp, no animation) |
| `curtains.png` | 100x75 |

### 1.5 Nine-slice / sprite notes `[INFERRED from LOCAL pixels + DOC 08]`

- Panels/buttons: `r_rect-*` and `widgets-*` are the only panel-like art; the actual mod-menu panel is drawn procedurally (`method53/56` rounded rects, `method51` corner cuts), so these sheets are mockup/reference, not the live panel.
- Toggles/sliders: no standalone toggle texture; `widgets-*` show the track/knob shapes, live widgets are drawn (`ToggleButtonWidget`, `NumberSliderWidget`).
- Icons: every file under `icons/` is a single sprite (no atlases except `icons.png` 512x512 and the emoji sheets).
- Sprite sheets: `checkbox-32x16` = 2 frames; `hue_selector`/`alpha_selector` = gradients; emoji sheets = 16x16 grids (256 glyphs each).

## 2. Font inventory

### 2.1 `lunar:font/*` resources `[LOCAL]`

`assets/lunar/font/emoji.json` is a modern font-provider JSON with 8 `bitmap` providers:

| Field | Value |
|---|---|
| Files | `lunar:font/emoji_0.png` ... `emoji_7.png` (resolve to `assets/lunar/textures/font/emoji_*.png`) |
| Sheet size | 512x512 each |
| Grid | 16 columns x 16 rows = 256 codepoints per sheet, 32x32 px per cell |
| Declared metrics | `height: 8`, `ascent: 7` (glyphs drawn at 8 px logical height) |
| Codepoints | U+E000 upward, contiguous; `emoji_7` ends at U+E74C, the rest of that sheet is `\u0000` |
| Defined glyphs | **1,869** (7 x 256 + 77) |
| Sheet 7 content | Mostly empty (average alpha 43/255); sheets 0-6 are full colour emoji art |

No other `lunar:font/*` resource exists; there is no TTF/OTF provider JSON in the jar. The 14 TTFs sit under `assets/lunar/fonts/` (not the font provider namespace): `roboto-{black,blackitalic,bold,bolditalic,italic,light,lightitalic,medium,mediumitalic,regular,thin,thinitalic}.ttf`, `raleway-{extrabold,light}.ttf` (2,445,024 B total).

### 2.2 Does Lunar replace `avn`? `[LOCAL + DOC 13]`

- `lunar.jar` contains **no `avn` (or `avo`/`avr`) class**; the vanilla font renderer is not re-shipped. `[LOCAL]`
- Vanilla 1.8.9 `avn`: `int[256] charWidth`, `fontHeight` field `a` = 9; our shell measures with `fr.a(String)` and uses line pitch 11. `[DOC 13]`
- Lunar ships `assets/lunar/shaders/font.fsh` + `font.vsh` and the TTF stack, so `[INFERRED]` its own UI text is TTF-rendered through a custom pipeline, while vanilla chat/tab/scoreboard text still uses `avn`. The emoji provider is additive: it maps private-use codepoints on top of the existing font.
- `Raleway` is used for the small-caps face (`FontRegistry.method7()` per doc 08), Roboto for body text. `[DOC 08; family inference from the shipped files]`

### 2.3 Launcher fonts

| Source file | Families and weights |
|---|---|
| `ui-bundle/assets/index.css` | DMSans 100-900 normal+italic; Minecraft 400/700 (+italics); Panton 390 normal, 400 italic; Roboto 100/300/400/500/700/900 (+italics); Halloween (MeltedMonster) 400 |
| `asar/dist/assets/consts.css` | DMSans 100-900 normal+italic; Minecraft 400/700 (+italics, 700 normal inlined as base64 woff2); Panton 290 normal, 300 italic, 390 normal, 400 italic; Roboto Mono 100/300/400/500/700 (+italics) |
| `--font-panda-*` tokens | `modern` = DMSans, `panton` = Panton, `minecraft` = Minecraft, `roboto-mono` = Roboto Mono |

## 3. Launcher UI inventory

### 3.1 Static images in `app.asar` `dist/assets/` `[LOCAL]`

| Group | Files (name WxH) |
|---|---|
| Hero / promos | `big-image.webp 1920x1080`, `speedrunning-draftout.webp 1920x1080`, `speedrunning-mcsr.jpeg 320x180`, `home-container.png 1300x300`, `friend.png 666x375`, `police.png 500x250`, `modern.webp 660x353` |
| Feature cards | `boosted-frames.webp 480x164`, `cosmetics-emotes.webp 480x164`, `countless-mods.webp 480x164`, `multi-version.webp 480x164`, `no-content.webp 289x163` |
| Brand / art | `badlion.png 1752x2000`, `hypixel.png 512x512`, `iris.webp 96x96`, `skyblock-wiki.png 194x194`, `no-track-art.png 512x512`, `powered-by-klipy.png 640x137`, `qr.png 447x447`, `recovery-compass.png 4960x160`, `modal-purple-overlay.png 475x172`, `overlay.png 475x173`, `top.png 475x125` |
| Small | `crafting-table.png 300x300`, `fallback-background.png 854x480`, `gold-headphones.png 114x98`, `mini-astronaut.png 80x105`, `placeholder.png 231x165`, `players.png 231x165`, `vanilla-flat.png 128x128`, `vanilla.png 124x135` |

### 3.2 Static images in `%USERPROFILE%\.lunarclient\ui\e305378c...\assets\` `[LOCAL]`

| Group | Files (name WxH) |
|---|---|
| Backgrounds | `bg.png 1920x1080`, `space.png 2880x1603`, `space-purple.webp 2880x1603`, `nether.png 960x540`, `overworld.png 960x540`, `end.png 960x540`, `curtains.png 500x375`, `starburst-bg.png 462x308`, `grass.png 300x300` |
| Illustrations | `badlion.png 240x274`, `broom.png 290x254`, `witch-hat.png 290x254` (also `santa-hat.webp 290x254`), `planet.png 251x269`, `palm-tree.png 128x128`, `tada.png 128x128`, `placeholder.png 499x280`, `m1_bonzo.png 185x185`, `m7_necron.png 201x201`, `skycrypt-logo.png 64x64`, `unknown_server.png 128x128`, `spray-32x32.png 32x32`, `powered-by-klipy.png 640x137` |
| Fonts | 37 TTF (DMSans x18, Roboto x12, Minecraft x4, Panton x2, MeltedMonster) |
| Other | `index.css` (20,970 B), one `.ogg` |

The other three `ui/<sha1>/` builds are the same shape (76 JS files each); `e305378c...` is the build cited by doc 08 and staged here.

### 3.3 CSS-derived constants

Source files: **`asar/dist/assets/consts.css`** (291,418 B, 932 tokens) and **`ui-bundle/assets/index.css`** (20,970 B).

| Token group | Values (`consts.css`) |
|---|---|
| Type sizes | base 16, sm 14, xs 12 px; scale 12/14/16/18/20/24/30/36/48/60/72 px; launcher 4/8/10/12/14/16/20/24/40 px |
| Weights | 300 light, 400 regular, 500 medium, 600 semibold, 700 bold |
| Radii | 2, 4, 6, 8, 12, 16, 24 px; launcher 3/5/10/16/20 px, circle 50%; card 1.15rem |
| Spacing | 4 px step scale (`--spacing-4` = 1 rem/16 px ... `--spacing-96` = 24 rem) |
| Breakpoints | 640, 768, 1024, 1280, 1536, 1100 px |
| Blur | 8, 12, 16, 24, 40, 64 px |
| Line height | 1 / 1.25 / 1.5 / 1.75 / 2 |

### 3.4 Window and layout constants `[LOCAL]`

From `dist-electron/electron/main.js` (Electron `BrowserWindow` options):

| Window | Default | Minimum |
|---|---|---|
| main launcher | 1400x800 | 1120x800 |
| satellite | 1200x700 | 1100x692 |
| mission-control | 1300x800 | 1000x800 |
| embedded-browser | 1400x800 | 460x500 |
| embedded checkout | 565x445 | - |
| auth popup | 510x600 | fixed, non-resizable |
| updater | 300x400 | fixed 300x400 |
| visualise-resolution | 854x480 | - |

Also `[LOCAL]`: embedded-browser content starts at `y = 92` (top chrome); main window is frameless (`frame:false` on Windows) with a custom topbar; persisted settings default `launcher-resolution-main` = 1300x750 (`1300x800` for mission control). The player header card is `width:260px`; one bar is `height:42px`. `[LOCAL main.js]`

**Not derivable:** the launcher sidebar width and topbar height exist only as component props inside the minified React bundle; no CSS variable, class or exported constant names them. `[INFERRED]` A live screenshot measurement would be needed; I did not have a screenshot in this sweep.

## 4. Colour palette

### 4.1 In-game

Drawn in code (ARGB ints, from the decompiled archive) `[DOC 08]`:

| Tier | Value | Use |
|---|---|---|
| Background | `0xAF000000` (#000 69%) | Notification card fill |
| Background | `0x36000000` (#000 21%) | Mod-menu header wash |
| Surface | `0x401E1E1E` (#1E1E1E 25%) | Mod-menu panel fill gradient |
| Border | `0x601E1E1E` (#1E1E1E 38%) | Mod-menu outline |
| Border | `0x40252525` (#252525 25%) | Notification accent border |
| Text | `0x20FFFFFF` (#FFFFFF 12.5%) | Secondary/dim text |
| Text | `#FFFFFF` | Primary text |
| Accent | `0x224E96FF` (#4E96FF 13%) | Selected row fill `[DOC 13]` |
| Hover | `0x14FFFFFF` (#FFFFFF 8%) | Row hover `[DOC 13]` |
| Danger | `#FF4D4F` | Keybind-conflict border `[DOC 13]` |

Sampled texture colours `[LOCAL, alpha-weighted average over opaque pixels]`:

| Texture group | Average / dominant | Note |
|---|---|---|
| All `ui/` masks and ~all `icons/` | `#FFFFFF` | White masks; the visible colour is a tint applied at draw time |
| `ui/mojang-26x22.png` | `#EF323D` dominant | Only saturated GUI icon |
| `ui/components/hue_selector.png` | rainbow (`#2640FF` dominant) | Hue gradient |
| `ui/widgets-188x120.png`, `widgets-188x180.png` | `#A83A46`, `#5788D2` dominant | Mockup swatches, not live colours |
| `textures/font/emoji_0..7.png` | `#706063`, `#7E6958`, `#807565`, `#7D726C`, `#8E7B5D`, `#846D49`, `#736768`, `#231E1C` | Full-colour emoji art |
| `backgrounds/*/splash.png` | thematic art (no flat palette) | Backgrounds only |

### 4.2 Launcher (`consts.css` tokens) `[LOCAL]`

| Tier | Values (token) |
|---|---|
| Background | `#13141A` (space-1), `#1A1B21` (space-2), `#22232C` (space-3), `#090400` (navbar solid), `#080808` (footer), gradient `250deg #202128 -> #07090D` (launcher background), `#252629` (launcher light opaque) |
| Surface | `#282A34` (space-4), `#2F313B` (space-5), `#383A44` (space-6), `rgba(19,20,26,.93)` (space alpha-0), `rgba(9,4,0,.45)` navbar, `rgba(9,4,0,.65)` navbar secondary |
| Border | `rgba(202,203,245,.08)` (alpha-3), `rgba(204,214,255,.11)` (alpha-4), `#464752` (space-7), `#5E606C` (space-8) |
| Accent | `#1FC7FF` (sky-blue-9), `#27CBFF` (sky-blue-11), `#C345FF` (enchanted-purple-9), `#C14E4F` (navbar CTA), `#D2595A` (CTA hover), `#00C2FF -> #007DA5` (launcher blue gradient) |
| Success | `#00FF65` (emerald-green-9), `#3BBE54` (launcher green), `#47D060` hover, gradient `45deg #07D35C -> #00FF65` |
| Warning | `#FFBD2E` (shinny-gold-9), `#E6913D` (launcher orange), `#F4B31A` (gold-10) |
| Danger | `#FF4D4F` (redstone-red-9), `#DB4040` (launcher red), `#E65151` hover, `#C42526` gradient end |
| Text | `#EDEEF3` (space-12 / space alpha-12), `#B1B3C0` (space-11), `#797B87` (space-10), `#6C6E7A` (space-9) |
| Misc | `#47E9FF` system, `#FF45D6` Lunar pink, `#AA0000` owner, `#55FFFF` developer, `#FF5555` admin, `#AA00AA` agent, `#00AAAA` staff, `#00A814` artist |

## 5. Layout constants

### 5.1 In-game (`[DOC 08]`, `[DOC 13]`; unit = GUI-scaled px)

| Element | Value |
|---|---|
| Mod-menu panel | 492 x 303 centred; header 32; divider y+32.5; footer 18 |
| Left rail | width 105; profile slot 16 (row 14 + 2), rows from y+43; pencil x+95; cap 8 profiles |
| Content pane | x+110, y+42.5, w-115, h-48; search row 16; chip row 12 at +20; list top +38 |
| Tabs | 16 high, centred, 8 px gaps; close 16x16 at (w-24, 8) |
| Rail footer buttons | Edit HUD 88x11; New Profile 94x12; Import 94x12; 4 px gaps |
| Settings search / scrollbar | 100x14; 4 px scrollbar |
| Mod row (ours, doc 13) | 20 high, 4 gap (pitch 24); compact 14+2; option row 24; group header 14 |
| Toggle / slider | track 12x6, knob 4x4; slider track 100x2, knob 4x8 |
| HUD editor centre cluster | logo 64x58.5; mods pill 100x28; cosmetics/emotes 28x28; bug eye 24x24 at (32, h-28) |
| HUD editor handles | 2 x 8x8 (gear, X); hit padding 8; snap thresholds 5.0 / 2.0; drag threshold 3 |
| HUD editor help panel | 240 wide at (0, h-185); keycap rows 12 |
| Notifications | max width 200; default 2,500 ms; anchor TOP_RIGHT |
| Locker settings overlay (web) | 900 x 600 responsive |

### 5.2 Launcher

Window sizes in §3.4. Token-derived: 4 px spacing grid, radii 3/5/10/16/20, type 4-40 px (launcher scale) and 12-72 px (general scale), breakpoints 640/768/1024/1100/1280/1536. Sidebar width and topbar height: not exposed `[INFERRED]`.

## 6. What to mirror first (ranked by visual impact)

1. **Dark neutral glass language:** `#1E1E1E` at 25-38% over world, black washes at 21-69%, white text. It is the whole in-game look.
2. **Rounded-rect geometry:** 4-5 px radius on panels, 3-4 px on rows, drawn procedurally (no panel art needed).
3. **Accent discipline:** one blue (`#1FC7FF` launcher, `#4E96FF` in-game selection) plus semantic red/green/gold; everything else neutral.
4. **Text tiers:** `#EDEEF3` primary, `#B1B3C0` secondary, `#797B87` muted on dark.
5. **Mod-menu frame:** 492 x 303, header 32, rail 105, content inset 110 - the recognisable silhouette.
6. **Tab strip grammar:** 16 px tabs, 8 px gaps, active underline.
7. **Widget metrics:** 12x6 toggle with 4x4 knob, 100x2 slider, 4 px scrollbar, 14 px rows.
8. **Icon system:** 20x20 inline, 52x52 category, white masks tinted at draw time; 1.8.9 can reuse the same sizes.
9. **Launcher type pairing:** DMSans body + Panton caps for headings, 12-16 px body sizes.
10. **Emoji fallback (optional):** 8 px bitmap provider grid is cheap to replicate if chat emoji matter.

## 7. Staged assets (`research/16/lunar-ui/`)

Lunar-derived, local-only placeholders copied from this machine's install for the implementation agents; do not publish or redistribute. Original relative paths kept.

| Path | Contents |
|---|---|
| `ingame/assets/lunar/ui/`, `icons/`, `animatedlogo/`, `logo/`, `cursors/`, `apollo/`, `font/emoji.json`, `fonts/`, `textures/font/` | 702 files total across both trees, 13,914,621 B: in-game GUI masks/icons/logo/fonts/emoji sheets |
| `launcher/ui-bundle/assets/` | 63 files, 5,582,469 B: images, 37 TTF, `index.css` |
| `launcher/asar/dist/assets/` | 35 files, 1,579,970 B: 31 images + 4 CSS (`consts.css`, `main.css`, `find-highlight.css`, `use-history-navigation.css`) |

Not staged (too large, not GUI widgets): `assets/lunar/backgrounds/**` panoramas/splashes (6,942,871 B across 59 files) and `assets/lunar/mobs/**`, `skyblock/**`.

## 8. Still unknown

1. Exact launcher sidebar width / topbar height (component props only).
2. In-game widget tint values at runtime for every widget state (only the mod-menu and notification constants in doc 08 are known).
3. Which `widgets-*` sheet entries map to which live widget (sheets are mockups; the live widgets are code-drawn).
4. Whose TTF each in-game text style uses (Roboto vs Raleway per element) - not recoverable from the obfuscated classes in this sweep.
5. Full emoji shortcode map (`assets/lunar/emoji/shortcodes.json` was not parsed here).
