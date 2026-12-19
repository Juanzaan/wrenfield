# 129 - Lunar HUD icon texture atlas map

Area: every image texture the Lunar Client HUD path draws from, the UV rectangles the HUD code asks
for, and what our helper draws procedurally today. Lunar jar: `lunar.jar` 2.23.41 (1.8.9), extracted
at `%TEMP%\lunar-re`. Helper assets: `java/ojbs-helper/assets/lunar-gui`. Scratch:
`%TEMP%\swarm\hudicons`.

Evidence tags: `[LOCAL]` = read directly from a local artifact (class constant pool, decompiled
source, image pixels, file hash). `[INFERRED]` = concluded from pixel/layout structure or a
same-shape match, not from a string constant.

## Sources and method

- `[LOCAL]` Image inventory: every `*.png` under `%TEMP%\lunar-re\assets\lunar` was listed with its
  size, and every `*.png` under `java/ojbs-helper/assets/lunar-gui` with its pixel dimensions
  (`System.Drawing.Image`).
- `[LOCAL]` Code references: all 19,499 class files were scanned byte-wise for texture-path strings
  (`AtlasScan.ClassRefs`, scratch `class-refs.txt`), and the decompiled HUD tree at
  `%TEMP%\swarm\hud\src` was grepped for `kdsbczjknknprn("` / `fqxjosbkyjzefb("` (122 hits,
  `texture-refs.txt`). `%TEMP%\lunar-re` is classes only; the jar itself was not re-opened because
  the assets are already extracted beside the classes.
- `[LOCAL]` UV math: the draw helpers are in `guqxwzteavxnzn` (decompiled at
  `%TEMP%\swarm\hud\src\util\guqxwzteavxnzn\guqxwzteavxnzn.java`). `oaityvllwezapf` (line 754)
  normalises `u,v` by a hard-coded `256.0F, 256.0F`; `jqwgbupzriylxy` (line 479) draws a whole
  texture; `lxbnoootdoofpd` (line 738) takes explicit texture dimensions.
- `[LOCAL]` Cross-check: the same UV numbers appear in the 2.22.35 reversal source
  (`%TEMP%\swarm\web\Lunar-Client-Reversal\src\reference\java\...`), which is a second, independent
  artifact for the bossbar.

## Headline findings

1. `[LOCAL]` `assets/lunar/icons/icons.png` is **512x512** but its UV space is **256x256**: the file is
   an exact nearest-neighbour 2x upscale of a 256x256 logical sheet (65,430 non-empty 2x2 blocks
   checked, only 63 are non-uniform), and `oaityvllwezapf` hard-codes 256 as the texture size.
   The HUD bossbar draws logical rects `(0,74,182,5)` (background) and `(0,79,183,5)` (progress)
   from it.
2. `[LOCAL]` Only one HUD class references `lunar:icons/icons.png`: the BOSSBAR module
   (`...nfqkzzifmvsonp.ebxfsodkcdkaas.xcdlploxmymghb`, constant at line 34). No other HUD element
   loads this atlas. The rest of the sheet has no code reference in this jar.
3. `[LOCAL]` The helper already ships the real 1.8.9 `icons.png` at
   `java/ojbs-helper/assets/lunar-gui/hud/vanilla/icons.png`; its SHA-256
   (`3F5C3D10...915E16DD`) is byte-identical to `assets/minecraft/textures/gui/icons.png` in the
   local 1.8.9 jar. So bossbar, attack-indicator, armor and food sprites can be switched to real
   textures without adding any asset.
4. `[LOCAL]` OjbsHelper draws the bossbar, direction compass, ping bars, keystroke boxes and
   crosshair procedurally; its own comments name the missing Lunar textures
   (`OjbsHelper.java:8725-8726` for `lunar:icons/icons.png 0,79`; 5864-5868 for
   `compass-modern.png`).

## A. `lunar:icons/icons.png` - the HUD atlas

`[LOCAL]` Path in jar: `assets/lunar/icons/icons.png` (15,104 bytes). Pixel space: 512x512.
Logical space: 256x256 (2x nearest upscale - every 2x2 block is uniform except 63 of 65,430).
Alpha content occupies logical x 0..181, y 0..233.

`[LOCAL]` Consumers and rectangles:

| element | texture | uv/rect (logical px) | tint | when drawn | evidence |
|---|---|---|---|---|---|
| BOSSBAR bar background | `lunar:icons/icons.png` | `(0, 74, 182, 5)` drawn twice | bar colour, default `0xFFF249F2` on old MC / `-1` white on 1.8.9 | `renderBar` option on and at least one boss entry | `xcdlploxmymghb.java:160-162` (mods/ebxfsodkcdkaas), `Bossbar.java:134-136` (Reversal 2.22.35) |
| BOSSBAR bar progress | `lunar:icons/icons.png` | `(0, 79, 183, 5)` | same | same | `xcdlploxmymghb.java:162` |
| BOSSBAR (MC<19, no custom bar) | `minecraft:textures/gui/icons.png` | same rects | `-1` | same | `xcdlploxmymghb.java:153-155` |

`[LOCAL]` Pixel check of the two rects in the logical sheet: `(0,74)` is a dark 182x5 frame with a
track interior, `(0,79)` is the matching frame with a bright interior - i.e. background and
fill, exactly what the code draws.

`[INFERRED]` The logical sheet's top-left region follows the vanilla 1.8.9 HUD icon layout. A
16x16 cell comparison against the local 1.8.9 `icons.png` gives 50-87% pixel agreement in the
heart/food/armor rows (y 0..63) and 62% across the bossbar rows (y 64..95), then drops to 0 below
y 96 where the Lunar sheet carries extra art. Same layout, redrawn pixels - not a copy. Because
only the bossbar rects are referenced by code, the remaining sprites cannot be attributed to HUD
elements from this jar and are left unmapped.

## B. HUD element -> texture map (non-atlas textures)

`[LOCAL]` All rows come from the decompiled HUD tree at `%TEMP%\swarm\hud\src`; UVs are logical
texture pixels (the draw helper's own units).

| HUD element (module id) | texture | uv/rect | tint | when drawn | evidence |
|---|---|---|---|---|---|
| POTION_COUNTER / POTION_EFFECTS background | `lunar:misc/potions_inventory_legacy.png` (256x256) | `(141,166,24,24)` normal, `(165,166,24,24)` ambient | `-1` | `showBackground` option on, one per effect row | `otyiswxpvqwetm.java:166`, `mjlzqbwmorfdxi.java:21` |
| POTION effect icon (1.8.9) | `minecraft:textures/gui/container/inventory.png` | `(idx%8*18, 198 + idx/8*18, 18, 18)` | `(alpha fade * 255)<<24 \| 0xFFFFFF` | every shown effect | `mjlzqbwmorfdxi.java:62-70` |
| DIRECTION_HUD (legacy compass) | `lunar:icons/compass.png` (256x256) | tape `(u,0,65,12)`, `(u,12,65,12)`; colour overlay `(u,24,65,12)`, `(u,36,65,12)`; `u = yaw*256/360` split at 128 | `-1` then element colour | always when element enabled | `oqbdkebbxxamdf.java:15-27` |
| DIRECTION_HUD (NORMAL style) | `lunar:icons/compass-modern.png` (1186x122) | 23-px-tall strips at v = 0, 23, 46, 69, 92, 116; left cap `23x23`, middle tape, right cap; u scrolled by yaw | `-1`, `16777215` for caps | always when element enabled | `xvuoxbkpnmowgj.java:31-40, 82-86` |
| TOGGLE_SNEAK / KEYS (sprint & sneak icon) | `lunar:icons/sprinting.png`, `lunar:icons/sneaking.png` (each 144x144) | whole texture | `-1` | icon mode on; sneak icon when player is sneaking | `hvlmqfirnfitgs$gwjdcswgsqidvl` javap: `jykadcsyrdijhn(tex,x,y,24,24,-1)` |
| ARMORSTATUS (1.8.9) | `minecraft:textures/gui/icons.png` | `((empty?16:34)+offset, 9, width, 9)` | durability colour | per equipped armor slot | `adrukivpdqbmiw.java:73` |
| SATURATION / food overlay | `minecraft:textures/gui/icons.png` | 9x9 at v=27, u in {16,25,43,52,61,70,88,97,106,133} | white, red flash when low | hunger row | `xpisaafmhjdmnj.java:19-56` |
| ATTACK_INDICATOR (1.8.9) | `minecraft:textures/gui/icons.png` | `(68,94,16,16)`, `(0,94,18,18)`, `(36,94,16,4)`, `(18,112-h,18,h)`, `(52,94,w,4)` | `-1` | hotbar/crosshair attack indicator | `wtttmiwgyjpvdi.java:374-410` |
| HORSE_STATS | `lunar:horse_stats/health_boost.png`, `jump_boost.png`, `speed.png` (18x18 each) | whole texture | text colours `0xFF404040`, `0xFF2D5A0F`-family (`speedColor -13801265`, `jumpColor -15552755`, `healthColor -3199699`) | while riding a horse with stats HUD on | `riufkalebhryhw` javap constants |
| INVENTORY_HUD background | `minecraft:textures/gui/container/inventory.png` | `(7,83,162,54)` per our own port note | `-1` | element enabled | `OjbsHelper.java:9234-9237`, `wabslslnfmxjlz.java:23` |
| HUD editor circles / panels | `lunar:ui/circle.png` (64x64), `circle_small.png` (16x16), `circle_outline.png` (64x64), `circle_outline_small.png` (16x16), `triangle.png` (208x183) | whole texture stretched | element colours | potion counter panels, editor handles | `ztbismcbdejafl.java:14-18, 79-107` |
| MINIMAP markers | `lunar:markers/{normal,info,interest,danger}.png` (64x64) | whole texture | per marker | waypoint drawn on map | `uehgkdhrbwnukv.java:430` |
| MINIMAP crystal-hollows map | `lunar:ui/images/crystal-hollows-map.png` (640x640) | whole texture | `-1` | skyblock crystal hollows | `snhjrfqbxlynww.java:18` |
| HUD mod-menu icons (one per module) | `lunar:icons/features/<module>-20x20.png` and `-52x52.png` | whole texture | `-1` | mod list / HUD editor | `rryjgwqvmdohei.class` references `icons/features/` (class-refs.txt:48) |

`[LOCAL]` `bars.png` (`textures/gui/bars.png`) is referenced by the bossbar module for vanilla bar
colours (`xcdlploxmymghb.java:36`) but is a vanilla Minecraft texture, not shipped under
`assets/lunar`.

## C. `lunar:misc/potions_inventory_legacy.png` (256x256)

`[LOCAL]` HUD consumers: only the potion display (`mjlzqbwmorfdxi` / `otyiswxpvqwetm`). Exact rects
read by the HUD:

| rect | pixels | use |
|---|---|---|
| `(141,166,24,24)` | 24x24 | effect row background, non-ambient |
| `(165,166,24,24)` | 24x24 | effect row background, ambient (both are rounded dark frames; ambient differs in colour) |

`[LOCAL]` The file also carries the rest of the legacy potion container art (inventory background,
icon wells), but no HUD code path indexes it beyond the two rects above.

## D. Sprint / sneak icon sheets

`[LOCAL]` `icons/sprinting.png` and `icons/sneaking.png` are both 144x144. `hvlmqfirnfitgs` loads
them as `lunar:icons/sprinting.png` / `lunar:icons/sneaking.png` and its inner renderer draws the
whole texture into a 24x24 box (`jykadcsyrdijhn(tex, x, y, 24, 24, -1)`, javap lines 57-86), so the
144x144 art is a single icon, drawn scaled to 24x24, tint `-1`. There is no UV sub-rect.

## E. Compass sheets

`[LOCAL]` `icons/compass.png` 256x256: four horizontal strips 65x12 at v=0,12,24,36. Occupancy
measured: v=0 and v=12 are fully opaque (780/780 px), v=24 and v=36 are sparse (68/73 px) - the
base tape and its colour overlay. `u` is the yaw offset split at 128 (two halves).

`[LOCAL]` `icons/compass-modern.png` 1186x122: drawn as a tape with 23-px strips at
v = 0, 23, 46, 69, 92, 116 (`xvuoxbkpnmowgj` constants 0/23/46/69/92/116); texture width 1186 and
height 122 are passed explicitly to `amhgmjeatoepoj`.

## F. What OjbsHelper draws procedurally today

`[LOCAL]` From `java/ojbs-helper/src/OjbsHelper.java`:

| element | current draw | real texture available? |
|---|---|---|
| bossbar (34) | flat rounded fill + outline (`hudDrawBossbar`, 8715-8737) | YES - `hud/vanilla/icons.png` `(0,74,182,5)` bg and `(0,79,183,5)` progress (file already shipped) |
| direction (5) | yaw text only (`hudDrawDirection`, 5870-5879) | YES - `icons/compass-modern.png` (1186x122) and `icons/compass.png` (256x256) |
| keystrokes (3) | rounded rects + labels (`hudKeyBox`, 5937-5949) | NO - Lunar's keystrokes are text in rounded boxes, no icon texture |
| ping (7) | 5 procedural bars + text (`hudDrawPing`, 7057) | NO - bars are geometry; the `features/ping` png is only the mod-menu icon |
| crosshair (37) | procedural bars/dot (`hudDrawCrosshair`, 8795) | PARTIAL - vanilla crosshair lives in `hud/vanilla/icons.png` `(0,0,16,16)` [INFERRED - not verified in this pass] |
| potion-effects (9) | text rows only (`OjbsHelper.java:369, 453`) | YES - effect icon from `inventory.png` `(idx%8*18,198+idx/8*18,18,18)` and background from `potions_inventory_legacy.png` |
| saturation (10) | text only (`hudDrawSaturation`, 6990-6999) | NO for the element - Lunar's element is text; the food overlay is vanilla |
| armor-status (8) | real item icons via item renderer (6937-6983) | already texture-based |
| item-counter (20) | real item icon + count (7006-7054) | already texture-based |
| minimap (51) | radar drawn procedurally (`hudDrawMinimap`, 9023) | PARTIAL - marker pngs and crystal-hollows map exist |
| team-view (39) | procedural rows/bars/arrows (8032-8140) | NO - no Lunar body texture in this jar |

## G. UI chrome assets (not HUD elements, listed for completeness)

`[LOCAL]` `java/ojbs-helper/assets/lunar-gui` mirrors the jar's UI art. Sizes verified:

- `ui/circle.png` 64x64, `ui/circle_small.png` 16x16, `ui/circle_outline.png` 64x64,
  `ui/circle_outline_small.png` 16x16, `ui/triangle.png` 208x183
- `ui/widgets-188x120.png`, `ui/widgets-188x180.png`, `ui/widgets-248x180.png`,
  `ui/r_rect-120x120.png`, `ui/r_rect-120x60.png`
- `ui/components/hue_selector.png` 20x124, `ui/components/alpha_selector.png` 20x124
- `ui/setting/{general,performance,controls}-52x52.png`
- `ui/{back-20x20,next-18x18,arrow-down-18x18,profiles-20x20,mojang-26x22,checkbox-32x16,
  windows-18x18,hud-layout-20x20}.png`
- `icons/settings/*`, `icons/mainmenu/*`, `icons/cosmetics/*`, `icons/features/*` (mod-menu icons,
  20x20 and 52x52 per feature), `icons/stars/*`, `icons/rewind/*`, `icons/sort_icons/*`
- `markers/*.png` 64x64 (nominal), `textures/font/emoji_0..7.png` 512x512 each (the emoji font
  sheets consumed by `font/emoji.json`)

`[LOCAL]` `ui/hud-layout-20x20.png` is 20x20 in both the jar and the helper assets, but no class in
`%TEMP%\lunar-re` references the string `hud-layout-20x20` (byte scan). It is shipped but has no
located consumer - treat as INERT until a HUD-editor code path is found.

## H. Skyblock / item-head HUD textures

`[LOCAL]` `assets/lunar/skyblock/hud/` holds the item icons the SKYBLOCK_* HUD family draws as
items/heads: 38 critter pngs (`critter/*.png`), plus boss/head/item art (`necron, storm, maxor,
goldor, livid, bonzo_mask, spirit_mask, ...`, 18x18-64x64 typical). They are item-like sprites, not
atlas sheets - each is drawn whole via the item texture path. Likewise
`assets/lunar/icons/features/*` are per-module icons drawn whole.

## I. Negative findings

- `[LOCAL]` `lunar:saturation_outline` and `lunar:saturation_outline_hunger` (loaded by
  `unrtwfbkvxftem.java:17-18`) have **no file** under `assets/lunar` - they are generated at
  runtime from the food icon (see 79-113) or supplied by a pack. INERT/FILL for a port.
- `[LOCAL]` No HUD class besides BOSSBAR references `icons/icons.png`; the remaining sprites in
  that 256x256 logical sheet are unattributable from this jar.
- `[LOCAL]` `hud-layout-20x20.png` has no class reference.
- `[LOCAL]` The 1.8.9 vanilla `bars.png` and `widgets.png` are referenced by HUD code but are
  Minecraft assets, not Lunar assets.

## Claims ledger

| # | claim | tag | evidence |
|---|---|---|---|
| 1 | `icons.png` is 512x512 | LOCAL | image header, `%TEMP%\lunar-re\assets\lunar\icons\icons.png` |
| 2 | Its logical UV space is 256x256 | LOCAL | `guqxwzteavxnzn.java:754-758` hard-codes 256; 2x upscale proof |
| 3 | The file is a 2x nearest upscale of a 256 sheet | LOCAL | 63 non-uniform 2x2 blocks out of 65,430 |
| 4 | Bossbar uses `(0,74,182,5)` and `(0,79,183,5)` | LOCAL | `xcdlploxmymghb.java:160-162`; `Bossbar.java:134-136` |
| 5 | Bossbar default tint on old MC is `0xFFF249F2` | LOCAL | constant `-898574` (`xcdlploxmymghb.java:38`) |
| 6 | Potion background rects `(141,166)` / `(165,166)` 24x24 | LOCAL | `otyiswxpvqwetm.java:166` |
| 7 | Potion effect icon grid from `inventory.png` | LOCAL | `mjlzqbwmorfdxi.java:67-69` |
| 8 | Compass strips 65x12 at v=0,12,24,36 | LOCAL | `oqbdkebbxxamdf.java:18-27`; occupancy measured |
| 9 | compass-modern strips at v=0..116 step 23 | LOCAL | `xvuoxbkpnmowgj.java:32-39, 82` |
| 10 | Sprint/sneak sheets are 144x144 drawn whole at 24x24 | LOCAL | image size; `hvlmqfirnfitgs$gwjdcswgsqidvl` javap |
| 11 | Helper `hud/vanilla/icons.png` equals 1.8.9 `icons.png` | LOCAL | SHA-256 `3F5C3D10...915E16DD` on both |
| 12 | `saturation_outline` textures are absent from the jar | LOCAL | directory listing + byte scan |
| 13 | Logical sheet layout mirrors vanilla HUD rows | INFERRED | 16x16 cell pixel-agreement 50-87% in y 0..95 |
| 14 | Vanilla crosshair lives at `(0,0,16,16)` | INFERRED | not verified this pass |

## 20-line summary

1. Lunar's HUD draws from ~40 named textures; the only true HUD atlas is `lunar:icons/icons.png`.
2. `icons.png` is 512x512 bytes but 256x256 logically - an exact 2x upscale.
3. The draw helper hard-codes 256 as the texture size, so UVs are logical pixels.
4. Only the BOSSBAR module references `icons.png`: bar bg `(0,74,182,5)`, progress `(0,79,183,5)`.
5. Those rects are identical in 2.23.41 and the 2.22.35 reversal source - two artifacts agree.
6. The sheet's top-left region follows the vanilla HUD icon layout (hearts/food/armor/bossbar).
7. Its pixels are redrawn, not copied: max cell agreement with vanilla is 87%.
8. Everything else in the sheet has no code consumer in this jar - left unmapped.
9. `potions_inventory_legacy.png` (256x256) feeds the potion HUD: `(141,166,24,24)` and ambient `(165,166,24,24)`.
10. Potion effect icons come from vanilla `inventory.png` at `(idx%8*18, 198+idx/8*18, 18, 18)`.
11. The legacy compass is `compass.png` (256x256), four 65x12 strips at v=0/12/24/36.
12. The modern compass is `compass-modern.png` (1186x122), 23-px strips at v=0,23,46,69,92,116.
13. Sprint/sneak icons are 144x144 sheets drawn whole into 24x24 - no sub-rect.
14. Armor icons: vanilla `icons.png` at `((empty?16:34)+off, 9)`; food at v=27; attack indicator at y=94/112.
15. Horse stats: three 18x18 icons (`health_boost`, `jump_boost`, `speed`).
16. The helper already ships the real vanilla `icons.png`, byte-identical to 1.8.9.
17. OjbsHelper draws bossbar, direction strip, ping bars, keystrokes and crosshair procedurally.
18. Bossbar and direction are the two that can swap to real textures immediately (assets already local).
19. Potion-effect icons are the third: `inventory.png` and the legacy potion sheet are already in `lunar-gui`.
20. `saturation_outline` has no asset in the jar (runtime-generated), and `hud-layout-20x20.png` has no consumer - both INERT.
