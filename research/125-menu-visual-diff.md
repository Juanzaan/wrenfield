# 125 - Mod menu visual diff: ojbs vs real Lunar Client

Sources (both read directly, pixels measured with System.Drawing):

- Lunar: `C:\Users\jpzan\AppData\Local\Temp\lunar-ref\capture-20261219-005244-438-001.png` - 1920x1009, Mods page open in-game. `[LOCAL]`
- Ours: `C:\Users\jpzan\AppData\Local\Temp\ojbs-live-test\menu.png` - 854x480, Mods page, 2 mods (FPS, CPS). `[LOCAL]`
- Crops used for the reading: `%TEMP%\swarm\menudiff\` (`L-header.png`, `L-rail.png`, `L-chips.png`, `L-card.png`, `L-cardbar.png`, `L-hud-left.png`, `L-hud-right.png`, `O-full.png`, ...). `[LOCAL]`

Scale note `[INFERRED]`: Lunar's menu is its own native-resolution UI. At 1920x1009 the panel is 988x581 px, which is 494x290 design units at 2 px/unit - the same 492x303 reference this screen already follows (`PANEL_W_REF`/`PANEL_H_REF`, OjbsScreen.java:207-208). Our capture is 854x480 at Minecraft GUI scale 2 (427x240 GUI units), so our 411x209 GUI panel fills 96 % of the width where Lunar's fills 51 %. On an equal 1920-wide window at scale 2 our panel would be 984x606 px vs Lunar 988x581 px - the panel size itself is already right; the small window is what makes it look fullscreen. Unless a row says otherwise, Lunar px are halved to compare with our GUI units.

Severity: P0 = unusable/wrong beyond recognition, P1 = major visible mismatch on a core surface, P2 = clearly noticeable, P3 = polish.

---

## 1. Panel and backdrop

| Element | Lunar | Ours | Sev | Fix | Effort |
|---|---|---|---|---|---|
| Panel rect | 988x581 px at (476,235) = 51 % x 58 % of screen `[LOCAL]` | 822x418 px (411x209 GU) at (16,47) = 96 % x 93 % `[LOCAL]` | P3 | `layout()`:12358 - already correct in GUI units; only screen size differs. No change unless a max-fraction cap is wanted | S |
| Corner radius | ~8 px = 4 GU `[LOCAL]` | `RADIUS_PANEL` = 4 (line 514) = 8 px `[LOCAL]` | - | match | - |
| Border | 1 px light line, ~#8F9595 over the world `[LOCAL]` | 1 px `PANEL_BORDER` #1A1818 near-black (line 103) `[LOCAL]` | P2 | `drawPanel()`:2076 - border to a light hairline (`0x40FFFFFF`), keep the dark outline only as an outer shadow | S |
| Panel fill | glass, world clearly readable through it (snow, trees) `[LOCAL]` | `PANEL_BG` 0xE01E1E1E, ~88 % opaque; world not readable `[LOCAL]` | P2 | `PANEL_BG` line 101 - drop alpha to ~0x80-0x90 range; no blur in 1.8.9, but transparency carries the look | S |
| Header fill | #333538, slightly lighter than body `[LOCAL]` | #252525 `[LOCAL]` (`PANEL_HEADER` 0xE0262626 line 102) | P2 | `PANEL_HEADER` - lift toward #333538 composite | S |
| Shadow | soft, barely visible `[LOCAL]` | 3-layer dark shadow, visible as a black ring `[LOCAL]` | P3 | `drawPanel()`:2078-2081 - reduce alphas | S |
| Backdrop dim | none - world stays bright `[LOCAL]` | `BACKDROP` 0xC0101014 dims the world `[LOCAL]` | P3 | `draw()`:2043 - lower to ~0x40 alpha or drop | S |

## 2. Header and tab strip

| Element | Lunar | Ours | Sev | Fix | Effort |
|---|---|---|---|---|---|
| Header height | 63 px = 31.5 GU `[LOCAL]` | 64 px = 32 GU (`HEADER_H`, line 178) `[LOCAL]` | - | match | - |
| Left side | Moon glyph + "LUNAR CLIENT" wordmark, ~28 px cap height, white `[LOCAL]` | version string only, and it is hidden when the tabs do not leave room (not visible in the capture) `[LOCAL]` | P2 | `drawHeader()`:2092 - add a logo glyph + wordmark; move version to the rail footer | M |
| Tab shape | 1 px outlined rounded boxes, transparent fill, ~154x22 px (77x11 GU), radius ~4 `[LOCAL]` | plain text; selected tab is a solid #4F94FC pill, plus a 2 px accent underline; 32 px (16 GU) tall `[LOCAL]` | P1 | `drawTabs()`:2105 - outlined box for every tab, drop the solid pill and the underline; `TAB_H` line 187 to 11 | M |
| Tab text | uppercase, ~13 px, wide tracking, #9A9A9A; selected slightly brighter `[LOCAL]` | Minecraft font, mixed case, 16 px, #A8A8A8 / white selected `[LOCAL]` | P2 | `drawTabs()`:2121 - uppercase + `letterSpace()`, smaller | M |
| Tab count | 3 root tabs (MODS / SETTINGS / WAYPOINTS); staff hidden `[LOCAL]` | 8 tabs (HUD, Mods, Cosmetics, Emotes, Apollo, Settings, Waypoints, Staff), last one truncated to "Waypoi..." `[LOCAL]` | P1 | `layout()`:12418-12464 + TABS line 75 - either Lunar's 3-tab root with the extra pages behind the rail, or a scroll/condense path; never truncate | M |
| Tab gaps | ~24 px = 12 GU `[LOCAL]` | `TAB_GAP` = 8 GU = 16 px `[LOCAL]` | P3 | `TAB_GAP` line 210 | S |
| Close | ~20x20 px outlined rounded box with an X glyph, 24 px from right `[LOCAL]` | 16x16 GU (32 px) filled `TAB_BG` square with a 6x6 X, at (w-24, 8) `[LOCAL]` | P3 | `drawHeader()`:2099-2102 + `CLOSE_SIZE` line 213 - 10 GU, outlined, thinner X | S |
| Version text | absent from the header `[LOCAL]` | drawn at the left when room allows `[LOCAL]` | P3 | `drawHeader()`:2093-2097 | S |

## 3. Profile rail

| Element | Lunar | Ours | Sev | Fix | Effort |
|---|---|---|---|---|---|
| Rail width | 210 px = 105 GU `[LOCAL]` | 210 px = 105 GU (`RAIL_W` line 180) `[LOCAL]` | - | match | - |
| Row height / pitch | 28 px row, 32 px pitch = 14 / 16 GU `[LOCAL]` | `PROFILE_ROW_H` 14, `PROFILE_PITCH` 16 (lines 225-226) `[LOCAL]` | - | match | - |
| Row shape | full-bleed band with 1 px hairline separators, no radius `[LOCAL]` | rounded pill inset 1 px, radius 5, blue-tinted selected fill `ROW_SELECTED` 0x2E4F94FC `[LOCAL]` | P2 | `drawProfileRail()`:2381-2404 - full-width rows, neutral selected fill, hairline separators | M |
| Selected fill | #4F5154 neutral grey `[LOCAL]` | #455264 blue-tinted `[LOCAL]` | P2 | same as above - `ROW_SELECTED` neutral (0x30FFFFFF-ish) | S |
| Row leading icon | per-profile glyph (head, "H", crossed swords) ~14 px `[LOCAL]` | 8x8 colour square from `BADGE_COLORS` `[LOCAL]` | P3 | `drawProfileRail()`:2392 - glyph per profile kind | M |
| Row label | 13 px, tracked, #B0B0B0; selected white `[LOCAL]` | MC font, tracked via `letterSpace()`, dim/white `[LOCAL]` | P3 | `drawProfileRail()`:2400 - font-bound | S |
| Pencil | right-aligned, ~14 px `[LOCAL]` | 8x8 drawn pencil at x+95 `[LOCAL]` | P3 | `drawPencil()`:2449 | S |
| Footer buttons | three stacked full-rail-width 22 px buttons: PROFILE SHARING (outline), SAVE AS NEW PROFILE (outline), EDIT HUD LAYOUT (filled #5788D2 blue) `[LOCAL]` | one 94x12 GU "New Profile" grey button; "Edit HUD Layout" as a tiny 88x11 outline button; no Sharing/Save rows `[LOCAL]` | P2 | `drawProfileRail()`:2406-2429 + `layoutProfileRail()`:12488-12495 - three buttons, outlined style, accent-filled HUD button | M |
| Rail footer panel | buttons sit directly on the rail, no extra card `[LOCAL]` | extra rounded footer panel 0x50000000 behind the buttons `[LOCAL]` | P3 | `drawProfileRail()`:2410-2412 | S |

## 4. Chips, sort icons and search

| Element | Lunar | Ours | Sev | Fix | Effort |
|---|---|---|---|---|---|
| Chip row | one row, 5 chips: ALL, NEW, HUD, SERVER, MECHANIC `[LOCAL]` | two rows, 8 chips: All, HUD, Combat, Render, Server, Mechanic, Dev `[LOCAL]` | P1 | `drawModToolbar()`:2770 / `drawChips()`:2621 + `layoutModsTab()`:12579 - Lunar's five, one row | M |
| Chip height | 28 px = 14 GU `[LOCAL]` | 28 px = 14 GU (`CHIP_H` line 185) `[LOCAL]` | - | match | - |
| Chip colours | ALL #4F94FC filled, NEW #476A22 green, HUD #445A7D, SERVER #4F678D, MECHANIC #4B648B steel blue `[LOCAL]` | all #2F2E2E grey; selected #504F4F grey `[LOCAL]` (`CHIP_BG`/`CHIP_BG_ON` lines 133-134) | P1 | constants 133-134 + `drawChips()`:2628 - per-chip colour (ALL = ACCENT, NEW = green, categories = steel blue) | M |
| Chip text | uppercase, ~13 px, tracked, white `[LOCAL]` | MC font, 16 px, mixed case `[LOCAL]` | P2 | `drawChips()`:2634 - uppercase + tracking | S |
| Chip gaps | 9 px `[LOCAL]` | ~8 px `[LOCAL]` | P3 | `layoutModsTab()` | S |
| Sort / layout icons | nine-dot grid first, then up/down arrows; no background box `[LOCAL]` | sort glyph first, then grid; each in a `TAB_BG` rounded box `[LOCAL]` | P3 | `drawModToolbar()`:2780-2787 - swap order, drop boxes | S |
| Search field | right-aligned in the same chip row, 229x28 px (114x14 GU), fill ~#33353A, 1 px border #4A4C50, magnifier inside `[LOCAL]` | second row, 355 px (177 GU) wide, fill near-black #0C0C0C (`FIELD_BG` 0x99000000), border `PANEL_BORDER` `[LOCAL]` | P2 | `drawModToolbar()`:2789 + `layoutModsTab()` - right-align, 100-114 GU wide, lighter fill/border | S |
| Search placeholder | "search...", ~12 px, tracked, #6A6A6A `[LOCAL]` | "search...", MC font, `TEXT_DISABLED` `[LOCAL]` | P3 | same | S |

## 5. Card grid

| Element | Lunar | Ours | Sev | Fix | Effort |
|---|---|---|---|---|---|
| Columns | 3 at 1920 (227 px card + 17 px gap in 752 px content) `[LOCAL]` | 2 at 854x480 (`cardCols` = min(3, area)) - at 1920/scale2 it would also be 3 `[LOCAL]`/`[INFERRED]` | P2 | `layoutCards()`:12801 - fine at equal width; at small windows consider shrinking `CARD_W` instead of dropping a column | M |
| Card width | 227 px = 113.5 GU `[LOCAL]` | 230 px = 115 GU (`CARD_W` line 234) `[LOCAL]` | - | match | - |
| Card height | 240 px = 120 GU `[LOCAL]` | 224 px = 112 GU (`CARD_H` line 235) `[LOCAL]` | P2 | line 235 - 120 | S |
| Gap | 17 px = 8.5 GU `[LOCAL]` | 16 px = 8 GU (`CARD_GAP` line 237) `[LOCAL]` | - | match | - |
| Grid inset | 4 px left inset from content `[LOCAL]` | 0 `[LOCAL]` | P3 | `layoutCards()` | S |
| Scrollbar | reserved gutter on the right (~30 px), thin thumb `[LOCAL]` | 4 GU overlay at the content's right edge, cards run under it `[LOCAL]` | P3 | `drawCards()`:2833 / `layoutCards()` - reserve or inset | S |

## 6. Card anatomy

Lunar card, top to bottom `[LOCAL]`: icon area (~120 px, white 44 px vector glyph, no background), centred name (~20 px, #B0B0B0, tracked), OPTIONS strip 36 px (lighter #4F4A46 fill, uppercase ~13 px tracked, vertical divider, gear 16 px at right), status bar 40 px (full width, bottom-rounded, green #30A86A "ENABLED" or crimson #B53455 "DISABLED", uppercase tracked white).

Ours `[LOCAL]`: 52 px rounded-square badge with a letter, centred MC-font name, hover-only gear, 40 px pill "Enabled"/"Disabled" with 1 px inset and radius 5.

| Element | Lunar | Ours | Sev | Fix | Effort |
|---|---|---|---|---|---|
| OPTIONS strip | always visible, 36 px, gear at right of a divider `[LOCAL]` | absent; gear appears only on hover `[LOCAL]` | P1 | `drawCard()`:2837 - add the strip at y+h-40..h-20, gear always, route clicks | M |
| Status bar | 40 px, full card width, bottom corners rounded, uppercase tracked `[LOCAL]` | 40 px pill, 1 px inset, radius 5 all corners, mixed case `[LOCAL]` | P2 | `drawCard()`:2879-2885 - inset 0, bottom radius only, `"ENABLED"`/`"DISABLED"` | S |
| Status colours | #30A86A / #B53455 `[LOCAL]` | #33AF78 / #DE2152 (`SWITCH_ON`/`SWITCH_OFF` lines 143-144) `[LOCAL]` | P2 | lines 143-144 | S |
| Icon | white monochrome vector glyph ~44 px, no plate `[LOCAL]` | 52 px tinted rounded square with the mod's first letter `[LOCAL]` | P1 | `drawCard()`:2865-2869 + `badgeLetter()`:2888 - per-mod glyph set (quads), drop the plate | L |
| Name | ~20 px, centred, #B0B0B0, tracked, no shadow `[LOCAL]` | MC font 16 px, centred, white or dim `[LOCAL]` | P3 | `drawCard()`:2871-2873 | S |
| NEW badge | small red "NEW" near the name/right `[LOCAL]` | none on cards `[LOCAL]` | P3 | `drawCard()` - reuse the row badge | S |
| Card fill | translucent gradient over the world + 1 px light border #515356, radius ~8 px `[LOCAL]` | flat #424141, faint gradient, radius 6, no visible border `[LOCAL]` | P2 | `drawCard()`:2856-2857 + `CARD_FILL_*` lines 166-167 + `roundRectGradient()`:2917 - add the 1 px border, stronger gradient | S |
| Selected card | not visible in the capture (no card selected) `[LOCAL]` - negative finding | strong blue wash #42536C (`CARD_SELECTED` 0x3E4F94FC line 170) `[LOCAL]` | P2 | `drawCard()`:2858-2860 - neutral hover, accent outline for selection (matches Lunar's outlined-control language) `[INFERRED]` | S |
| Favourite star | small outline star, top-left of one card `[LOCAL]` | 11 px star only on hover or when set `[LOCAL]` | P3 | `drawCard()`:2862 | S |

## 7. Detail pane and footer

| Element | Lunar | Ours | Sev | Fix | Effort |
|---|---|---|---|---|---|
| Detail pane | not open in the capture - no evidence to compare `[LOCAL]` | not open `[LOCAL]` | - | none this round | - |
| Footer hints | none in the content area; rail carries the buttons `[LOCAL]` | "no pending edits" + "Edit HUD Layout" text at the bottom-left `[LOCAL]` | P3 | `drawFooter()`:2178 / `drawProfileRail()`:2431-2434 | S |

## 8. Colours and fonts

| Token | Lunar | Ours | Sev | Fix | Effort |
|---|---|---|---|---|---|
| Accent | #4F94FC (ALL chip) `[LOCAL]` | `ACCENT` 0xFF4F94FC (line 119) `[LOCAL]` | - | exact match | - |
| Panel/header | #333538 header, glass body `[LOCAL]` | #252525 header, #1E1D1D body `[LOCAL]` | P2 | see section 1 | S |
| Chip fills | see section 4 `[LOCAL]` | grey only `[LOCAL]` | P1 | see section 4 | M |
| Status green/red | #30A86A / #B53455 `[LOCAL]` | #33AF78 / #DE2152 `[LOCAL]` | P2 | constants 143-144 | S |
| Rail selected | #4F5154 `[LOCAL]` | #455264 `[LOCAL]` | P2 | `ROW_SELECTED` line 128 | S |
| Card fill / border | ~#31383F over world, border #515356 `[LOCAL]` | #424141, no border `[LOCAL]` | P2 | section 6 | S |
| Font family | custom geometric sans (Inter-like) `[LOCAL]` | Minecraft pixel font everywhere `[LOCAL]` | P1 | needs a bitmap font atlas + renderer; no new classes allowed by the Boot contract, so this is a big one | L |
| Text sizes | name ~20 px, labels/chips/buttons ~13 px uppercase `[LOCAL]` | 8 px MC glyphs = 16 px at scale 2, mixed case `[LOCAL]` | P2 | follows the font work | L |

## 9. HUD around the menu

| Element | Lunar | Ours | Sev | Fix | Effort |
|---|---|---|---|---|---|
| Watermark top-left | 40 px skin head, white name, grey subtitle, green progress bar `[LOCAL]` | absent `[LOCAL]` | P2 | HUD module, not `OjbsScreen` | M |
| FPS / CPS | "[58 FPS] [0 CPS]" pixel font with shadow, top-left `[LOCAL]` | absent `[LOCAL]` | P3 | HUD module | S |
| Sprint indicator | "[Sprinting (Toggled)]" top-right `[LOCAL]` | absent `[LOCAL]` | P3 | HUD module | S |
| Rewind / Record | pill panel with a red dot, top-right `[LOCAL]` | absent `[LOCAL]` | P3 | HUD module | M |
| Player tab list | right edge, cyan "Lunar Client" header + player rows with icons `[LOCAL]` | absent `[LOCAL]` | P3 | tab list renderer | M |
| Potion effects | left edge, "Speed IV 1:00", "Strength IV" `[LOCAL]` | absent `[LOCAL]` | P3 | HUD module | M |
| Bottom HUD | hearts, hunger, hotbar visible below the panel `[LOCAL]` | not visible `[LOCAL]` | P3 | check vanilla HUD draw order under the screen | S |
| Right-edge quick icons | cosmetic shortcut column `[LOCAL]` | partial small icons at the right edge `[LOCAL]` | P3 | compare after the next capture | S |
| Server address line | not shown over the menu `[LOCAL]` | green server-address text above the panel `[LOCAL]` | P3 | hide the serverdata overlay while a screen is open | S |

---

## Top 15 fix list

| # | Fix | Sev | Where | Effort |
|---|---|---|---|---|
| 1 | Chips: Lunar's five in one row, colour-coded (ALL #4F94FC, NEW green, categories steel blue) | P1 | `drawChips()`:2621, `drawModToolbar()`:2770, `layoutModsTab()`:12579, constants 133-134 | M |
| 2 | Tab strip anatomy: outlined 1 px boxes, uppercase tracked, no solid pill, no underline | P1 | `drawTabs()`:2105 | M |
| 3 | Tab overflow: stop truncating "Waypoints"; Lunar's root is 3 tabs, extras belong elsewhere | P1 | `layout()`:12418-12464, TABS:75 | M |
| 4 | Card OPTIONS strip with gear, always visible | P1 | `drawCard()`:2837 | M |
| 5 | Card icons: white monochrome glyphs instead of letter badges | P1 | `drawCard()`:2865-2869, `badgeLetter()`:2888 | L |
| 6 | Fonts: move off the Minecraft pixel font toward Lunar's sans (bitmap atlas) | P1 | renderer-wide, `drawTabs`/`drawChips`/`drawCard` call sites | L |
| 7 | Status bar: exact #30A86A / #B53455, uppercase tracked, bottom radius only | P2 | `drawCard()`:2879, constants 143-144 | S |
| 8 | Search: right-align in the chip row, 100-114 GU wide, lighter fill and border | P2 | `drawModToolbar()`:2789, `layoutModsTab()` | S |
| 9 | Profile rail rows: neutral selected fill, full-width bands with hairlines, per-row glyphs | P2 | `drawProfileRail()`:2376-2404 | M |
| 10 | Rail footer: three stacked full-width buttons, outlined, blue EDIT HUD LAYOUT | P2 | `drawProfileRail()`:2406-2429, `layoutProfileRail()`:12481 | M |
| 11 | Card chrome: 1 px light border, stronger glass gradient, neutral selection outline | P2 | `drawCard()`:2856-2860, `roundRectGradient()`:2917 | S |
| 12 | Panel chrome: light border, glassier fill, lighter header | P2 | `drawPanel()`:2076, constants 101-105 | S |
| 13 | Card height 120 GU (240 px) and keep 3 columns at equal width | P2 | `CARD_H`:235, `layoutCards()`:12801 | S |
| 14 | Header logo: moon glyph + LUNAR CLIENT wordmark, move the version string out | P2 | `drawHeader()`:2092 | M |
| 15 | HUD chrome around the menu: watermark, FPS/CPS, sprint, tab list | P2 | HUD modules (not `OjbsScreen`) | M |

Bench notes:

- Negative findings: Lunar's detail pane and card-selected state are not visible in this capture, so neither is scored. Lunar's Staff tab is hidden.
- What already matches exactly: panel reference size (492x303 GU), header height (32 GU), rail width (105 GU), profile row height/pitch (14/16), card width (115 GU), card gap (8 GU), chip height (14 GU), accent #4F94FC.
- Effort is dominated by the font and icon systems - the geometry is mostly in the right place.
