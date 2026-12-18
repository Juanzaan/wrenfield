# 71 - HUD merge: Lunar base + OneClient/EvergreenHUD elements

Date: 2026-12-18. Read-only research and design spec. One new file, this one.
Scope: keep the Lunar HUD model that is now ported into `java/ojbs-helper/src/OjbsHelper.java`
(`research/56`), and add the best of OneClient's HUD stack (`EvergreenHUD` on `OneConfig`) in
the same visual style.

**Sources and tags**

- `[LOCAL]` - this repo: `research/56`, `research/58`, `research/27`, `research/54`,
  `crates/ojbs-core/src/modules.rs`, `java/ojbs-helper/src/OjbsHelper.java`.
- `[WEB]` - upstream source read through the blobless clones under `%TEMP%\swarm\web` and
  `raw.githubusercontent.com` at the pinned commits:
  EvergreenHUD `579dd81068bbc25ff22e0e24f83a88736a789f4f` (GPL-3.0), OneConfig
  `f280e0f801fb6568965ea60a941dd309eb5a916f` (LGPL-3.0 + Additional Terms).
- `[INFERRED]` - our design decision, reasoned from the two sources above.

Licences: EvergreenHUD is GPL-3.0 and OneConfig is LGPL-3.0 with Additional Terms. Read the
implementation, re-implement the behaviour in our own code; do not copy their source into a
closed-source distributed build (`research/54` §3.1, §3.2).

---

## 0. Executive summary

1. **EvergreenHUD registers 43 HUD elements**: 39 unconditional plus Battery, Media, Lyrics
   and Shaders when their platform backend exists (`EvergreenHudClient.kt`) `[WEB]`.
2. **Lunar already wins the chrome.** Both stacks use radius `4` and padding `4`, but Lunar's
   defaults are the ones our HUD already draws: panel `0x6F000000`, border `0x9F000000` at
   `0.5`, shadow on, Minecraft font (`research/56` §1.5-1.6) `[LOCAL]`. OneConfig's text HUD
   default is `0x80000000` background, no shadow, `0xFF000000` border at `1` (`HudStyle.kt`)
   `[WEB]`.
3. **Add 11 elements**, all as Lunar-style elements in the same framework: TPS, Mouse
   Strokes, Block Place Count, Item Tracker, Item Lore, In-Game Time, Custom Text, C Counter,
   Entity Counter, Inventory Grid, Player Preview.
4. **Hybrid 10 more**: keep Lunar's visual element, borrow Evergreen's data/options (FPS
   percentiles, Ping average/high, Keystroke fades, Armor extra info, Item Counter formats,
   Combo/Reach discard windows, Position axis colours, Direction compass strip, Speed units).
5. **Do not port 12**: analogue clock, player head, shape, social stats, real weather,
   battery, media, lyrics, shader name, resource pack, custom image, and Evergreen's CPS /
   Potion Effects / Ping / FPS / Keystrokes as replacements.
6. **OneConfig's editor is the real prize.** Beyond `research/58` §1.1 it has per-HUD
   visibility keybinds with press modes, HUD-to-HUD anchoring, snap edges that hold during
   resize, gap markers and measurement badges, HUD groups with a shared background and group
   scale, static sizing with pinned-corner resize, clipboard actions, 100-step layout undo,
   vanilla-HUD ghosts and a shortcuts dialog `[WEB]`.

---

## 1. Lunar HUD baseline we already have

`OjbsHelper.java` carries 23 elements in parallel arrays (`HUD_ELEMENT_COUNT = 23`,
`hudElementIds`, L217-L236) `[LOCAL]`. Every element goes through the same transform:
`push` -> `scale` -> anchor origin in unscaled space -> `x/scale` offset -> draw -> `pop`
(`hudDrawElement`, L2076-L2109). Text is `hudDrawText` with alpha floor 4, per-element shadow
and per-character chroma at `x + y`. Panels are `hudRoundedRect` / `hudRoundedOutline` with
radius `4` or `0`.

| # | helper id | Lunar module | status |
|---|---|---|---|
| 0 | `watermark` | (none) | implemented |
| 1 | `clock` | CLOCK | implemented |
| 2 | `cps` | CPS | implemented |
| 3 | `keystrokes` | KEYSTROKES | implemented |
| 4 | `coordinates` | COORDINATES | implemented |
| 5 | `direction` | DIRECTION_HUD | implemented |
| 6 | `fps` | FPS | implemented |
| 7 | `ping` | PING | implemented |
| 8 | `armor-status` | ARMORSTATUS | implemented |
| 9 | `potion-effects` | POTION_EFFECTS | implemented |
| 10 | `saturation` | SATURATION | implemented |
| 11 | `potion-counter` | POTION_COUNTER | implemented |
| 12 | `day-counter` | DAY_COUNTER | implemented |
| 13 | `server-address` | SERVER_ADDRESS | implemented |
| 14 | `memory` | MEMORY | implemented |
| 15 | `playtime` | PLAYTIME | implemented |
| 16 | `velocity` | MOMENTUM (closest) | implemented |
| 17 | `reach` | REACH_DISPLAY (closest) | implemented |
| 18 | `scoreboard` | SCOREBOARD | implemented |
| 19 | `staff_list` | (none) | implemented |
| 20 | `item_counter` | ITEM_COUNTER | implemented |
| 21 | `xp_bar` | (none) | implemented |
| 22 | `food_bar` | (none) | implemented |

The registry also declares **47 inert HUD catalog rows** (`lunar_mod(...)` with
`Category::Hud`), so the whole Lunar HUD surface is visible in menus before it is drawn:
`actionbar`, `attackindicator`, `audiosubtitles`, `autotextactions`, `autotexthotkey`,
`blockoutline`, `bossbar`, `chat`, `combo`, `cooldowns`, `crosshair`, `directionhud`,
`f3display`, `heightlimit`, `hitbox`, `hitcolor`, `horsestats`, `hotbarkeyoverlay`,
`hypixelstats`, `hypixeltps`, `inventorysearch`, `itemtracker`, `knockbackjumptiming`,
`lightoverlay`, `locatorbar`, `markers`, `minimap`, `nametag`, `overlaymod`, `packdisplay`,
`pvpinfo`, `reachdisplay`, `screenshot`, `scrollabletooltips`, `servercommandconfig`,
`shaderpackdisplay`, `shulkerpreview`, `stopwatch`, `tab`, `teamview`, `titles`,
`tntcountdown`, `totemcounter`, `viewangles`, `waila`, `waypoints` `[LOCAL modules.rs]`.
That is 23 implemented + 47 declared = 70 HUD rows.

---

## 2. EvergreenHUD's full element list

Source: `EvergreenHudClient.kt` registration list plus each `client/hud/*.kt` class `[WEB]`.
All elements extend OneConfig `Hud`; text elements extend `CachedTextHud`/`TextHud`/
`GenericNumberHud`. Every element gets OneConfig's shared HUD options (font, colour,
background, radius, shadow, padding, scale, visibility keybind, show-in-F3/Tab/GUIs/Chat)
from `Hud.kt` and `HudStyle.kt` `[WEB]`. Options below are the element-specific ones.
`EH` = EvergreenHUD.

| # | EH element (file) | Purpose | Element-specific options (defaults where read) | Rendering approach | Lunar id / status |
|---|---|---|---|---|---|
| 1 | Armor Status (`ArmorHud`) | Armour + hands durability around the hotbar strip | style CUSTOM, show Helmet/Chestplate/Leggings/Boots/MainHand/Offhand, padding `5`, direction Horizontal/Vertical, reversed, item decorations, bow arrow count, `countHeld`, extraInfo None/Durability/Durability %/Item Name/Item Count, textPosition Right, dynamicColor, full/empty colour | Item icons in a strip; text per slot | ARMORSTATUS / hybrid |
| 2 | Biome (`BiomeHud`) | Current biome name | `colorByBiome` | Text | COORDINATES already has biome / fold in |
| 3 | Block Above (`BlockAboveHud`) | Name of the block above you | notify sound, notifyHeight `3`, checkHeight `10` | Text, scans up to N blocks on block-position change | (none) / add |
| 4 | C Counter (`CCounterHud`) | Rendered chunk count | - | Text `"C: <n>"`, prefix, 1 s update | (none) / add |
| 5 | Clock (`ClockHud`) | Analogue clock face | clock style | Canvas face + hands | CLOCK / do not add (analogue) |
| 6 | Digital Clock (`DigitalClockHud`) | Digital time | - | Text | CLOCK / have |
| 7 | Combo (`ComboHud`) | Hit combo | discardTime `2` s, noHitMessage `"0"`, minCombo `0` | Text, decays | COMBO / hybrid |
| 8 | CPS (`CpsHud`) | Clicks per second | divider `" \| "`, mode Left/Right/Both, hideAfter `0` s | Text, 100 ms update, click rings | CPS / have, Lunar wins |
| 9 | Custom Image (`CustomImageHud`) | Draw a local image | keepAspect, smooth, opacity `100`, cornerRadius `0` | Image decode + rounded clip | (none) / do not add |
| 10 | Custom Text (`CustomTextHud`) | Arbitrary label | `customText` multiline | Text | (none) / add |
| 11 | Day (`DayHud`) | World day number | - | Text, 1 s update | DAY_COUNTER / have |
| 12 | Direction (`DirectionHud`) | Scrolling compass strip | strip width/style | Compass strip drawn from yaw | DIRECTION_HUD / hybrid |
| 13 | Entity Counter (`EntityCounterHud`) | Loaded entity count | `showTotal` | Text, counts by type | (none) / add |
| 14 | Facing (`FacingHud`) | Cardinal facing | showDirection, style Full/Abbrev, showIntercardinals, showBearing, showAxis | Text, 50 ms update | DIRECTION_HUD / hybrid |
| 15 | FPS (`FpsHud`) | FPS with frame-time stats | formatString `#fps`, updateRate `1` s, colorByValue, showRange, hideAboveNumber | Text, `FrameTimeHelper` percentiles | FPS / hybrid |
| 16 | In-Game Time (`InGameTimeHud`) | Minecraft time of day | `twelveHour` | Text `HH:mm`, ticks -> 3.6 s per tick unit | CLOCK? no / add |
| 17 | Inventory (`InventoryHud`) | Player / ender chest / held shulker grid | type Player/Ender Chest/Held Shulker, style, showTitle, slotBounds, slotBoundsColor `0x60000000`, slotBoundsRadius, pinKey | Item grid, 16 px slots, 50 ms refresh | INVENTORY_MOD / add |
| 18 | Item Counter (`ItemCounterHud`) | Count a chosen item | item id list, potion variant, showIcon, showName, format Total/Stacks+Remainder, countShulkers, countEnderChest, hideWhenEmpty | Icon + text | ITEM_COUNTER / hybrid |
| 19 | Item Tracker (`ItemTrackerHud`) | Recent item gains/losses | displayTime `5` s, maxEntries `5`, showIcon, showName, newestFirst, combine, trackContainers, spacing `1`, textPosition Right, gained `0xFF55FF55`, lost `0xFFFF5555` | Rows with icon + delta | ITEM_TRACKER / add |
| 20 | Keystrokes (`KeystrokesHud`) | Key press boxes | mode, rows, customBind, customLabel, keyWidth/Height, arrows, cpsMode, keyGap, spacebar height/line, jumpPulse, perTick, bg/text fade in/out, pressed colours | Animated key boxes | KEYSTROKES / have, Lunar wins |
| 21 | Item Lore (`LoreHud`) | Held item lore | showName, removeEmptyLines, maxLines `0` | Multi-line text | TOOLTIP_PREVIEW-ish / add |
| 22 | Memory (`MemoryHud`) | Heap usage | displayType, trailingZeros, updateFrequency `0.5` s | Text | MEMORY / have |
| 23 | Mouse Strokes (`MouseStrokesHud`) | Mouse movement dot/snake | drawMiddleDot, dotType, rawInput, sensitivity `1`, scale `60`, snakeMs `750`, dotRadius `9`, middleDotRadius `5`, snakeThickness `5`, drawSnakeHead, snakeHeadRadius `4.5`, dot `0xFFFF5555`, head `0xFF55FFFF` | Trail polyline with decay | (none) / add |
| 24 | Ping (`PingHud`) | Latency | updateRate `500` ms, formatString `#ping`, showInSinglePlayer, colorByValue | Text, measured / server / singleplayer | PING / hybrid |
| 25 | Block Place Count (`PlaceCountHud`) | Blocks placed per interval | interval `1000` ms | Text, count ring | (none) / add |
| 26 | Player Head (`PlayerHeadHud`) | 2D/3D player face | style Face/Flat/3D | Skin layers | (none) / do not add |
| 27 | Player Preview (`PlayerPreviewHud`) | 3D paper doll | paperDoll, nametag, rotation `180`, pitch `0`, modelScale, verticalAnchor `0.5` | Offscreen entity render | (none) / add |
| 28 | Play Time (`PlayTimeHud`) | Session timer | `seconds` | Text | PLAYTIME / have |
| 29 | Position (`PositionHud`) | XYZ | displayMode, dimensionMode, showAxis, showDirection, alignDirection, showX/Y/Z/Yaw/Pitch, per-axis colours | Text, multi-line | COORDINATES / hybrid |
| 30 | Potion Effects (`PotionEffectsHud`) | Active effects list | sorting, overrides, reversed, spacing `2`, textAlignment, layoutMode, listDirection, hideVanillaEffects, showFilteredEffects | Icon + name + duration rows | POTION_EFFECTS / have, Lunar wins |
| 31 | Reach (`ReachHud`) | Last hit distance | discardTime `3000` ms, hideAfter `0`, noHitMessage `"0"` | Text, attack event | REACH_DISPLAY / hybrid |
| 32 | Resource Pack (`ResourcePackHud`) | Active pack name/icon | `ignoreOverlay` | Icon + wrapped text | PACKDISPLAY / promote row instead |
| 33 | Saturation (`SaturationHud`) | Saturation value | showRange | Text | SATURATION / have |
| 34 | Server Address (`ServerAddressHud`) | Server IP | showInSinglePlayer, noServerText `"127.0.0.1"` | Text | SERVER_ADDRESS / have |
| 35 | Shape (`ShapeHud`) | Decorative rectangle | shape style | Rounded rect | (none) / do not add |
| 36 | Social Stats (`SocialStatsHud`) | YouTube/Twitch counts | platform, channel, formatString, compact, hideWhenUnavailable | Text, network fetch | (none) / do not add |
| 37 | Speed (`SpeedHud`) | Movement speed | useX/Y/Z, speedUnit, smooth, smoothing `0.2` | Text | MOMENTUM / hybrid |
| 38 | TPS (`TpsHud`) | Server tick rate | formatString, colorByValue | Text, tick samples median/average/low | HYPIXEL_TPS (Hypixel-only) / add generic |
| 39 | Weather (`WeatherHud`) | Real-world weather | units metric/imperial, formatString, manualLocation, lat/long, hideWhenUnavailable | Text, network fetch | WEATHER_CHANGER is a game mod / do not add |
| 40 | Battery (`BatteryHud`, conditional) | Laptop battery | - | Text + bar, OS backend | (none) / do not add |
| 41 | Media (`MediaHud`, conditional) | Now playing | - | Text + progress | (none) / do not add |
| 42 | Lyrics (`LyricsHud`, conditional) | Current lyrics | - | Text | (none) / do not add |
| 43 | Shader (`ShaderHud`, conditional) | Active shader pack | - | Text | SHADERPACKDISPLAY / promote row instead |

Count: 43 registered (`39` unconditional + `4` conditional) `[WEB]`. The README says "around
40" `[WEB]`.

### 2.1 What Evergreen adds that Lunar's model does not have

- Per-element **text style** independent of the panel: font (Minecraft/Poppins), weight,
  bold/italic/underline, case transform, text scale `[WEB HudStyle.kt]`.
- **Per-element visibility keybind** with Held/QuickPress modes and a 300 ms hold
  threshold, plus a separate toggle keybind `[WEB Hud.kt]`.
- **Show-in gates**: F3, Tab, GUIs, Chat `[WEB Hud.kt]`.
- **Static sizing** (`staticW`/`staticH`) and resize axes with a pinned corner
  `[WEB Hud.kt]`.
- **HUD groups** with a shared background, group scale, and preset layouts
  `[WEB HudGroups.kt]`.
- **HUD-to-HUD anchoring** and **background merging** (`HUD_MERGE_TOUCH = 2f`)
  `[WEB Hud.kt, HudSnapping.kt]`.
- **Measurement overlay** with side gaps and pair-distance badges
  `[WEB HudMeasure.kt]`.
- **Gap markers** while dragging, so equal spacing can be matched exactly
  `[WEB HudSnapping.kt]`.

---

## 3. OneConfig HUD editor features not already in `research/58`

`research/58` §1.1 already covers: 6 px drag-snap anchors, 9 anchor points, guide lines,
multi-select with 3 px drag slop, 400 ms double-click, undo/redo via Compose snapshots,
profiles/presets with import/export, searchable options, per-element reset, controller
support, backdrop blur, close animation, sounds and nudge sizes. Reading the HUD module at
`f280e0f` `[WEB]` adds the following, which `58` does not name:

| Feature | Exact behaviour / constant | Source |
|---|---|---|
| Per-HUD visibility keybind | `visibilityKeybind` + `visibilityKeyMode` Held/QuickPress + `visibilityKeyHoldThreshold = 300` ms | `Hud.kt` |
| Toggle keybind | separate `toggleKeybind` flips `hidden` | `Hud.kt` |
| Show-in gates | `showInF3`, `showInTab`, `showInScreens`, `showInChat`, all `true` | `Hud.kt` |
| HUD-to-HUD anchoring | `anchorTargetId`, 9 `anchorPoint`s, own `selfAnchorPoint`, `anchorOffsetX/Y`, chain backstop `MAX_ANCHOR_DEPTH = 16` | `Hud.kt` |
| Background merge | adjacent backgrounds fuse; `HUD_MERGE_TOUCH = 2f`; merged HUDs get a `MergeLink` per axis | `Hud.kt`, `HudSnapping.kt` |
| Snap edges hold during resize | `snapEdgeX/Y` Start/Centre/End survives width changes | `Hud.kt` |
| Snap constants | `HUD_GRID_SIZE = 8f`, `HUD_SNAP_SCREEN_PADDING = 4f`, `ALIGN_EPSILON = 0.01f`, `GAP_EPSILON = 0.05f` | `HudSnapping.kt` |
| Gap markers | dashed markers show the free gap before/after a dragged HUD, matching a reference gap within `GAP_EPSILON` | `HudSnapping.kt` |
| Measurement overlay | side gaps to neighbours and pairwise distance badges, dashed `3f/3f`, badge height `16`, padding `5`, font `10` | `HudMeasure.kt` |
| Grid overlay | 8 px grid at alpha `0.07` | `HudMeasure.kt` |
| HUD groups | `groupPath` with `/` separator, group scale `0.25..4`, uniform-scale check, single-background takeover, group presets and actions | `HudGroups.kt` |
| Group layout | `LAYOUT_GAP = 4f`, default HUD box `60 x 20` | `HudGroups.kt` |
| Static sizing | `staticWidth`, `staticW = 200f`, `staticH = 48f`, reseed from natural content | `Hud.kt` |
| Resize axes / pinned corner | `resizeAxes` Both/X/Y; resize pins a corner, unpins after settle | `Hud.kt`, `HudResize.kt` |
| Clipboard actions | copy, cut, paste, duplicate, select all, delete, lock/unlock group | `HudDesignSession.kt` |
| Undo scale | `HISTORY_LIMIT = 100` layouts (Lunar: 50 groups); undo-all + redo; float tolerance `1e-3` | `HudHistory.kt` |
| Ignored undo options | `layoutRefW`, `layoutRefH`, `posSchema`, `hudClass`; anchored HUDs treat `relativeX/Y` as derived | `HudHistory.kt` |
| Keep-on-screen clamp | `MIN_VISIBLE = 12f` px (Lunar: 2 px) | `Hud.kt`, `HudGeometry.kt` |
| Section grid | 3 x 3 sections, `GRID_SIZE = 3` | `Hud.kt` |
| Vanilla HUD ghosts | shows the vanilla element footprint while editing | `HudVanillaGhosts.kt`, `VanillaHudFootprint.kt` |
| HUD tour | first-run walkthrough | `HudTour.kt` |
| Shortcuts dialog | grouped shortcut sheet, `Alt` = no snap, `G` = grid | `HudShortcuts.kt` |
| Alignment picker | per-HUD `alignment` plus growth anchor | `Hud.kt`, `AlignmentPicker.kt` |
| Pivot fractions | `pivotFractionX/Y` derived from `xForWidth` / `yForHeight` | `Hud.kt` |
| Chroma | colour object carries chroma + speed; per-element `textChroma`, `textChromaSpeed`, `borderChroma` | `HudText.kt`, `HudStyle.kt` |
| Fonts | `Font.Minecraft` / `Font.Poppins`, `Weight` Thin..Black, bold/italic/underline, case transform | `Hud.kt`, `HudStyle.kt` |
| Profile isolation | separate HUD config per profile, partial-file safety | `HudProfileIsolationTest.kt`, `HudPartialFileTest.kt` |

Chroma is the one place Lunar's model is deeper: Lunar has a colour option with
`chroma:boolean`, `chromaSpeed 1..100` and a `WAVE`/`SHIFT` type, evaluated per character at
`x + y` (`research/56` §1.7) `[LOCAL]`. OneConfig's chroma is a flat flag with a speed.
**Use Lunar's chroma model in the merged HUD.**

---

## 4. Classification

Legend: **HAVE** = Lunar/our HUD already does it; **ADD** = new element; **HYBRID** =
Lunar element wins, Evergreen option/data folded in; **NO** = do not port.

### 4.1 Lunar elements we have (23 implemented + 47 declared)

See §1. The 23 implemented are the whole draw surface today. The 47 catalog rows are the
Lunar HUD surface still to be drawn; the merge does not replace them.

### 4.2 OneClient elements to ADD (priority P0 = do first)

| EH element | Priority | Why |
|---|---|---|
| TPS | P0 | No generic Lunar equivalent; `hypixeltps` is Hypixel-only and inert. |
| Mouse Strokes | P0 | No Lunar equivalent; aim feedback for PvP. |
| Block Place Count | P0 | No Lunar equivalent; bridging practice. |
| Item Tracker | P1 | Lunar `itemtracker` exists only as a catalog row. |
| Item Lore | P1 | No equivalent HUD; held-item tooltip is cheap. |
| In-Game Time | P1 | Lunar has real-world CLOCK, not world time. |
| Custom Text | P1 | Arbitrary labels; no Lunar equivalent. |
| C Counter | P1 | Rendered chunk count; perf diagnosis. |
| Entity Counter | P1 | Loaded entity count; perf diagnosis. |
| Inventory Grid | P2 | Lunar `inventorymod` is a different feature; shulker/ender peeking is strong. |
| Player Preview | P2 | 3D paper doll; no Lunar HUD equivalent. |

### 4.3 OneClient elements worse than Lunar's version (do not add as replacements)

| EH element | Lunar version that wins | Reason |
|---|---|---|
| CPS | CPS (`synckasigeeemw`) | Lunar has right-click separator line, reverse text, bracket colour, ignore-cancelled option. EH is one line. |
| Potion Effects | POTION_EFFECTS (`mcqgaalqtllgbd`) | Lunar has NORMAL/MINIMAL/VANILLA renderers, blink, per-effect overrides. EH's options are broader but its layout is generic. |
| Keystrokes | KEYSTROKES (`mcbprrhorsyjvs`) | Lunar has the layout solver, per-key animated press and compact mode. EH's rows/fades are worth stealing, not the element. |
| Ping | PING (`phthzboijltadx`) | Lunar's 5-bar `icons.png` icon and tiers (150/300/600/1000) are the recognisable HUD. |
| FPS | FPS (`ilsmdzftggkrtu`) | Lunar's is simple and matches the debug counter. Keep it, add EH's percentile format as an option only. |
| Position | COORDINATES (`ejoyfeojgbrsmp`) | Lunar's panel already carries XYZ, biome, direction and chunks. EH's per-axis colours are worth stealing. |
| Clock (analogue) | CLOCK (`jzgzmfwljrgbaq`) | Analogue clock is a novelty; text is the Lunar idiom and cheaper. |
| Player Head | Player Preview (new) | A 2D face is subsumed by the 3D paper doll. |
| Resource Pack | PACKDISPLAY catalog row | Lunar already declares it; promote the row, do not create a second HUD id. |
| Shader | SHADERPACKDISPLAY catalog row | Same: promote the existing row. |

### 4.4 Elements where a hybrid is best (and which style wins where)

| Element | Style that wins | What is kept from each |
|---|---|---|
| Armor Status | **Lunar chrome/layout**, EH data | Lunar 2 px item gap, +4 panel, 2/3 content pad, BOTTOM_RIGHT row; EH extraInfo (durability %, name, count), textPosition, dynamic durability colour. |
| Combo | **Lunar element**, EH options | Lunar text element + panel; EH `discardTime 2 s`, `minCombo 0`, `noHitMessage "0"`. |
| Reach | **Lunar element**, EH options | Lunar REACH_DISPLAY size 65x18; EH `discardTime 3000 ms`, `hideAfter`, `noHitMessage`. |
| Coordinates / Position | **Lunar panel**, EH colours | Lunar 4 px inset and panel; EH per-axis X/Y/Z colours, yaw/pitch toggles. |
| Direction / Facing | **Lunar panel**, EH content | Lunar DIRECTION_HUD panel and markers; EH compass strip, intercardinals, bearing, axis. |
| FPS | **Lunar element**, EH format | Lunar `"<fps> FPS"` default; EH `#avg/#p95/#low1/#cst` tokens as an opt-in format string. |
| Ping | **Lunar bars**, EH numbers | Lunar 5-bar icon and tiers; EH average/high and colour-by-value as a second line option. |
| Keystrokes | **Lunar solver**, EH animation | Lunar W/A/S/D/space/LMB/RMB layout; EH fade in/out ms, CPS sub-line, jump pulse. |
| Item Counter | **Lunar element**, EH counting | Lunar panel/text; EH stacks+remainder, potion variant, shulker/ender-chest counting, hide-when-empty. |
| Speed / Velocity | **Lunar element**, EH units | Lunar velocity text; EH X/Y/Z toggles, unit dropdown, smoothing factor. |

**Style rule in one line:** Lunar owns every pixel of chrome (panel, border, radius, font,
inset, baseline, shadow, chroma); Evergreen owns content and data where it is richer.
`[INFERRED]`

---

## 5. The visual style rulebook (Lunar-native, so added elements look native)

All values from `research/56` §1.3-1.7 and `OjbsHelper.java` constants `[LOCAL]`.

### 5.1 Font and text

| Rule | Value |
|---|---|
| Font | Minecraft's font only (`fr` / `avn`). Poppins/Roboto are menu chrome, never HUD. |
| Weight/style | no bold/italic/underline in the HUD; Minecraft's font has none of those faces. |
| Case | preserve the source string; optional `UPPER`/`lower` case transform is a per-element option, default `NONE`. |
| Text colour | `0xFFFFFFFF` (`-1`). |
| Shadow | per-element `textShadow`, **default true**. |
| Alpha floor | `max(alpha, 4)` before drawing text. |
| Text inset | `4` px left/right when a background is on, else `0`. |
| Single-line baseline | `y + h / 1.88f - lineHeight / 2f + 0.5f` (never `/2`). |
| Multi-line | first line `y + (h/2 - (sumLineHeights + lineCount)/2 + 1)`, then `+ lineHeight + 1` per line. |
| Chroma | per character, position `x + y`, `WAVE` default / `SHIFT`, speed `1..100` default `40`. |

### 5.2 Panel, border, radius

| Rule | Value |
|---|---|
| Panel fill | `0x6F000000` (alpha 111). |
| Border colour | `0x9F000000` (alpha 159). |
| Border thickness | `0.5` px default, range `0.5..3.0`. |
| Border default | off (Lunar's `border` option is off; the colour/thickness above are the defaults when on). |
| Corner radius | exactly `4.0` when `roundedCorners`, else `0`. Nothing else. |
| Background padding | `4` px per side: `w = contentW + 8`, `h = contentH + 8`. |
| Shadow | text shadow only; there is **no** drop shadow or glow on panels. |
| Scoreboard colours | header and body `0x50000000`, border `0x9F000000` at `0.5`, 2 px text inset, 15 rows max. |
| Keystroke box | `18x18`, 1 px gap, fill `0x6F000000`, pressed `0x6FFFFFFF`, pressed text `0xFF000000`, radius = element radius. |

### 5.3 Geometry and scale

| Rule | Value |
|---|---|
| Anchors | the 10 Lunar anchors; `PAD = 2`, bottom-centre reach `30`. |
| Scale | `option / guiScale` (or `1/guiScale`), option range `0.25..5.0`, default `1.0`. |
| Offset | stored in GUI units, applied as `x / scale` after the anchor origin. |
| Anchor origin | evaluated in unscaled space (`W/scale`, `H/scale`). |
| Integer snapping | `floor(v + 0.01)` when on, else round to GUI pixel. |
| Draw order | registry order; `panelIndex` is list/grid order, not z-order. |

### 5.4 What an added element must reuse

Every added element goes through `hudDrawElement` -> `hudMeasureElement` -> `hudDrawElementBody`
and uses `hudAddLine`, `hudRoundedRect`, `hudRoundedOutline`, `hudDrawText`. No added element
may draw its own unscaled quad or bypass the clip pass. `[INFERRED]`

### 5.5 Semantic colours allowed inside values (Lunar precedent)

Lunar's COORDINATES uses per-segment colours and PING has a green icon, so semantic colour
inside a value is native. Allowed: X `0xFFFF5555`, Y `0xFF55FF55`, Z `0xFF5555FF`, yaw/pitch
white, durability full `0xFFFFFFFF` -> empty `0xFFFF5555`, TPS green at 20 -> red at 15,
ping green <=30 -> red >=200, item gained `0xFF55FF55` / lost `0xFFFF5555`. Everything else
uses the element text colour.

---

## 6. Implementation spec for each ADD in `OjbsHelper.java`

Common changes for all of them:

- `HUD_ELEMENT_COUNT` 23 -> 34 (11 new, indices 23..33).
- `hudElementIds` append the 11 ids in index order.
- The `static {}` defaults block gets one `hudApplyDefaults(i, anchor, dx, dy)` per element;
  the existing loop already sets scale `1`, align LEFT, background/shadow/rounded true,
  chroma speed `40`, type WAVE, text `-1`, panel `0x6F000000`, border `0x9F000000`.
- `hudMeasureElement` gets a `case` per index; `hudDrawElementBody` gets a `case` only where
  the default `hudDrawLines` is not enough.
- Every new option needs a setter + getter pair next to the existing
  `setHudElement...` methods (L1383-L1660) and a matching row in the agent's option table.

Format tokens follow Evergreen's `#token` convention; unknown tokens are left literal.

---

### A1 - `tps` (index 23) - server tick rate

- **Source**: Evergreen `TpsHud.kt` `[WEB]`; Lunar closest `HYPIXEL_TPS` (`hypixeltps`,
  inert, Hypixel-only) `[LOCAL modules.rs]`.
- **Data**: sample `mc.f` world tick counter every frame. Keep `hudTpsLastTicks`,
  `hudTpsLastMillis`, an 8-slot ring of per-second TPS. `tps = (ticks * 1000.0f) / dt`,
  clamp `0..20`; `avg` = mean ring, `low` = min ring. Server changes reset the ring.
- **Measure**: `hudAddLine(hudTpsText(), hudElementTextColor[23])`.
- **Draw**: default `hudDrawLines` path.
- **Options**: `format` string `"TPS: #tps"` (max 48), `decimals` int `1` (0..2),
  `colorByValue` bool `false`, `windowSeconds` int `1` (1..10).
- **Anchor/scale**: `TOP_RIGHT`, dx `14`, dy `230`, scale `1.0`.
- **Format**: `#tps`, `#avg`, `#low`; colour by value only inside the number token.

### A2 - `mouse-strokes` (index 24) - mouse movement trail

- **Source**: Evergreen `mouse/MouseStrokesHud.kt` `[WEB]`.
- **Data**: `org.lwjgl.input.Mouse.getDX()/getDY()` per frame, decayed trail ring
  (128 points, `x,y,timeMs`). Same decay as EH: `exp(-DECAY_RATE * dt)`.
- **Measure**: `hudElementContentWidth = hudElementContentHeight = 40` (default scale box;
  `mouseBoxSize` option 20..120).
- **Draw**: own case in `hudDrawElementBody`: draw panel first (standard path), then a
  polyline of the last `snakeMs` points inside the box, alpha fading by age, plus a centre
  dot (`dotRadius`) and a head dot (`snakeHeadColor`).
- **Options**: `dotType` enum `DOT,SNAKE` (default `DOT`), `scale` float `60` (20..120),
  `snakeMs` float `750` (100..3000), `dotRadius` float `9` (1..30), `snakeThickness`
  float `5` (1..15), `drawHead` bool `true`, `dotColor` colour `0xFFFF5555`,
  `headColor` colour `0xFF55FFFF`, `rawInput` bool `false`.
- **Anchor/scale**: `BOTTOM_RIGHT`, dx `24`, dy `220`, scale `1.0`.

### A3 - `block-place-count` (index 25) - blocks placed

- **Source**: Evergreen `PlaceCountHud.kt` `[WEB]`.
- **Data**: reuse the right-click ring (`hudRightClicks`, `hudRightClickHead`) and count a
  placement only when the held stack is a block and the right button transitions
  up->down (same `hudLastRightDown` edge the CPS element already tracks). Sliding window
  `interval` ms; display = count in window.
- **Measure/draw**: text line, default path.
- **Options**: `intervalMs` int `1000` (500..3000), `showLabel` bool `true`.
- **Anchor/scale**: `BOTTOM_LEFT`, dx `20`, dy `216`, scale `1.0`.
- **Format**: `"Blocks: <n>"` or `"<n>"`.

### A4 - `item-tracker` (index 26) - recent item gains/losses

- **Source**: Evergreen `ItemTrackerHud.kt` `[WEB]`. Clash: the catalog already has
  `itemtracker` (inert) `[LOCAL modules.rs]` - promote that row rather than declaring a
  second near-duplicate id.
- **Data**: snapshot the 36 main-inventory slots once per tick into an int array keyed by
  item id; diff against the previous snapshot when the tick changes. Each delta becomes
  an entry `{itemId, amount, stack, bornMs}`. Entries older than `displayTime` are dropped;
  keep at most `maxEntries`, newest first.
- **Measure**: one line per entry, `icon + "+n Name"`; icon width `8` when `showIcon`.
- **Draw**: default lines path; icon via `hudDrawItemIcon` (new helper: `zx` stack drawn
  with `axx`/`bqf` 16x16 item renderer at `z = -200`, or a 8x8 text fallback when the
  renderer is unavailable).
- **Options**: `displayTime` float `5` (1..30), `maxEntries` int `5` (1..10),
  `showIcon` bool `true`, `showName` bool `true`, `newestFirst` bool `true`,
  `combine` bool `true`, `gainedColor` colour `0xFF55FF55`, `lostColor` colour `0xFFFF5555`.
- **Anchor/scale**: `BOTTOM_RIGHT`, dx `24`, dy `260`, scale `1.0`.

### A5 - `item-lore` (index 27) - held item lore

- **Source**: Evergreen `LoreHud.kt` `[WEB]`.
- **Data**: held stack `player.bA()`; display name via `stack.q()`; lore via reflection so no
  new mapping is needed: `getTagCompound()` -> `getCompoundTag("display")` ->
  `getTagList("Lore", 8)`, each `NBTTagString.toString()` -> `hudStripFormatting`. Missing
  NBT means hidden (in editor, show one placeholder line `"Lore"`).
- **Measure/draw**: multi-line `hudAddLine` per lore row, default path.
- **Options**: `showName` bool `true`, `removeEmptyLines` bool `true`, `maxLines` int `0`
  (0 = all, 0..50), `lineColor` colour `-1`.
- **Anchor/scale**: `TOP_LEFT`, dx `14`, dy `358`, scale `1.0`.

### A6 - `in-game-time` (index 28) - Minecraft time of day

- **Source**: Evergreen `InGameTimeHud.kt` `[WEB]`.
- **Data**: `mc.f.K()` world time `% 24000`, `+6000`, seconds `* 3.6`, `HH:mm`.
- **Measure/draw**: text line, default path.
- **Options**: `twelveHour` bool `false`, `showLabel` bool `false`.
- **Anchor/scale**: `TOP_LEFT`, dx `14`, dy `394`, scale `1.0`.
- **Format**: `06:00` (matching EH's tick maths).

### A7 - `custom-text` (index 29) - arbitrary label

- **Source**: Evergreen `CustomTextHud.kt` `[WEB]`.
- **Data**: agent-pushed string through `setHudCustomText(String)`; `\n` splits lines,
  cap 4 lines x 64 chars.
- **Measure/draw**: default path.
- **Options**: `text` string `"ojbs"`, `case` enum `NONE,UPPER,LOWER` (`NONE`),
  `color` colour `-1`.
- **Anchor/scale**: `TOP_LEFT`, dx `14`, dy `430`, scale `1.0`.

### A8 - `c-counter` (index 30) - rendered chunk count

- **Source**: Evergreen `CCounterHud.kt` `[WEB]`.
- **Data**: on 1.8.9 `mc.e.ae()` debug string contains `"C: <n>/..."`; parse after `"C: "`
  and before `/`. If absent, show `0`. Update every 1 s.
- **Measure/draw**: text line, default path.
- **Options**: `prefix` string `"C: "`.
- **Anchor/scale**: `TOP_LEFT`, dx `14`, dy `466`, scale `1.0`.

### A9 - `entity-counter` (index 31) - loaded entities

- **Source**: Evergreen `EntityCounterHud.kt` `[WEB]`.
- **Data**: `mc.f.f` loaded entity list `size()`, plus per-type counts in a 16-entry map
  bounded to the top 5 types. Recompute every 500 ms.
- **Measure/draw**: default path; optional second column of `Type n` rows.
- **Options**: `showTotal` bool `true`, `showTypes` bool `false`, `maxTypes` int `5` (1..10).
- **Anchor/scale**: `TOP_LEFT`, dx `14`, dy `502`, scale `1.0`.

### A10 - `inventory-grid` (index 32) - inventory / ender chest / shulker

- **Source**: Evergreen `InventoryHud.kt` `[WEB]`.
- **Data**: mode `PLAYER` reads `player.bi` main inventory (36 + armour + offhand);
  `ENDER_CHEST` reads the ender chest inventory via reflection on the player's inventory
  object (field list differs per mapping - name the reflection target in one `FILL`
  comment); `SHULKER` reads the held shulker's `NBTTagList` `BlockEntityTag/Items` at runtime.
- **Measure**: `cols = mode == player ? 9 : 9`, `rows` per mode; slot `18x18`, item
  `16x16` inset `1`; panel = grid + `4`.
- **Draw**: own case: panel/border (standard), then per slot a `0x60000000` slot bound when
  `slotBounds`, then the item icon + stack count via `axx` at `z = -200`.
- **Options**: `type` enum `PLAYER,ENDER_CHEST,SHULKER` (`PLAYER`), `showTitle` bool `true`,
  `slotBounds` bool `false`, `slotBoundsColor` colour `0x60000000`,
  `slotBoundsRadius` float `0` (0..8), `scale` follows the element scale only.
- **Anchor/scale**: `BOTTOM_RIGHT`, dx `24`, dy `300`, scale `1.0`.

### A11 - `player-preview` (index 33) - 3D paper doll

- **Source**: Evergreen `PlayerPreviewHud.kt` `[WEB]`.
- **Data**: local player entity; in editor use the player or a dummy model.
- **Measure**: static box `40 x 60` (`modelW/modelH` options).
- **Draw**: own case: panel/border, then `RenderManager` player model render at
  `x + w/2, y + h, scale`, with `GL11.glPushMatrix` + rotate `rotation` (yaw) and `pitch`,
  restore state in `finally`. No shadow pass.
- **Options**: `paperDoll` bool `false`, `nametag` bool `false`, `rotation` float `180`
  (0..360), `pitch` float `0` (-90..90), `modelScale` float `30` (10..80).
- **Anchor/scale**: `BOTTOM_RIGHT`, dx `24`, dy `380`, scale `1.0`.

### 6.1 Hybrid option additions (no new element)

Add these as options on the existing elements, all defaulting to today's behaviour:

- `fps`: `format` string `"#fps FPS"`, tokens `#fps #avg #p95 #low1 #cst`.
- `ping`: `format` string `"[#pingms]"`, `showAverage` bool `false`.
- `keystrokes`: `fadeInMs`/`fadeOutMs` int `75`, `jumpPulse` bool `false`, `showCps` bool
  `false`.
- `armor-status`: `extraInfo` enum `NONE,DURABILITY,PCT,NAME,COUNT` (`NONE`),
  `textPosition` enum `LEFT,RIGHT,ABOVE,BELOW` (`RIGHT`), `dynamicColor` bool `false`.
- `item_counter`: `countFormat` enum `TOTAL,STACKS` (`TOTAL`), `countShulkers` bool `false`,
  `countEnderChest` bool `false`, `hideWhenEmpty` bool `false`.
- `combo`: `discardTime` float `2` (1..10), `minCombo` int `0`, `noHitMessage` string `"0"`.
- `reach`: `discardTimeMs` int `3000` (1000..10000), `hideAfter` float `0`.
- `coordinates`: `perAxisColors` bool `false`, `showYawPitch` bool `false`.
- `direction`: `compassStrip` bool `false`, `showBearing` bool `false`, `showAxis` bool
  `false`.
- `velocity`: `useX/Y/Z` bool `true`, `unit` enum `BPS,KMH` (`BPS`), `smoothing`
  float `0.2` (0.01..1).

---

## 7. Module rows to add to `crates/ojbs-core/src/modules.rs`

Convention: implemented rows are full `ModuleDef { ... }` literals before the catalog
block; `lunar_id: ""` when there is no Lunar twin; `default_enabled: false` for new
elements so a merge never turns the HUD on by itself. `Anchor` variants available in the
registry: `TopLeft`, `TopRight`, `BottomLeft`, `BottomRight`, ... (match existing rows).

Add after `food_bar`:

```rust
    ModuleDef {
        id: "tps",
        name: "TPS",
        description: "Server ticks per second with average and low samples.",
        category: Category::Hud,
        default_enabled: false,
        default_keybind: "",
        default_anchor: Anchor::TopRight,
        default_dx: 14,
        default_dy: 230,
        default_options: &[("format", "TPS: #tps"), ("decimals", "1"), ("colorByValue", "false")],
        implemented: true,
        lunar_id: "",
    },
    ModuleDef {
        id: "mouse-strokes",
        name: "Mouse Strokes",
        description: "Mouse movement trail with a centre dot.",
        category: Category::Hud,
        default_enabled: false,
        default_keybind: "",
        default_anchor: Anchor::BottomRight,
        default_dx: 24,
        default_dy: 220,
        default_options: &[("dotType", "DOT"), ("scale", "60"), ("snakeMs", "750")],
        implemented: true,
        lunar_id: "",
    },
    ModuleDef {
        id: "block-place-count",
        name: "Block Place Count",
        description: "Blocks placed in a sliding time window.",
        category: Category::Hud,
        default_enabled: false,
        default_keybind: "",
        default_anchor: Anchor::BottomLeft,
        default_dx: 20,
        default_dy: 216,
        default_options: &[("intervalMs", "1000"), ("showLabel", "true")],
        implemented: true,
        lunar_id: "",
    },
    ModuleDef {
        id: "itemtracker",
        name: "Item Tracker",
        description: "Shows you when and how much items you pick up or drop.",
        category: Category::Hud,
        default_enabled: false,
        default_keybind: "",
        default_anchor: Anchor::BottomRight,
        default_dx: 24,
        default_dy: 260,
        default_options: &[("displayTime", "5"), ("maxEntries", "5"), ("showIcon", "true")],
        implemented: true,
        lunar_id: "itemtracker",
    },
    ModuleDef {
        id: "item-lore",
        name: "Item Lore",
        description: "Lore lines of the held item.",
        category: Category::Hud,
        default_enabled: false,
        default_keybind: "",
        default_anchor: Anchor::TopLeft,
        default_dx: 14,
        default_dy: 358,
        default_options: &[("showName", "true"), ("removeEmptyLines", "true"), ("maxLines", "0")],
        implemented: true,
        lunar_id: "",
    },
    ModuleDef {
        id: "in-game-time",
        name: "In-Game Time",
        description: "Minecraft time of day as a clock.",
        category: Category::Hud,
        default_enabled: false,
        default_keybind: "",
        default_anchor: Anchor::TopLeft,
        default_dx: 14,
        default_dy: 394,
        default_options: &[("twelveHour", "false")],
        implemented: true,
        lunar_id: "",
    },
    ModuleDef {
        id: "custom-text",
        name: "Custom Text",
        description: "Arbitrary multi-line label.",
        category: Category::Hud,
        default_enabled: false,
        default_keybind: "",
        default_anchor: Anchor::TopLeft,
        default_dx: 14,
        default_dy: 430,
        default_options: &[("text", "ojbs"), ("case", "NONE")],
        implemented: true,
        lunar_id: "",
    },
    ModuleDef {
        id: "c-counter",
        name: "C Counter",
        description: "Rendered chunk count from the debug string.",
        category: Category::Hud,
        default_enabled: false,
        default_keybind: "",
        default_anchor: Anchor::TopLeft,
        default_dx: 14,
        default_dy: 466,
        default_options: &[("prefix", "C: ")],
        implemented: true,
        lunar_id: "",
    },
    ModuleDef {
        id: "entity-counter",
        name: "Entity Counter",
        description: "Loaded entity count, optionally by type.",
        category: Category::Hud,
        default_enabled: false,
        default_keybind: "",
        default_anchor: Anchor::TopLeft,
        default_dx: 14,
        default_dy: 502,
        default_options: &[("showTotal", "true"), ("showTypes", "false"), ("maxTypes", "5")],
        implemented: true,
        lunar_id: "",
    },
    ModuleDef {
        id: "inventory-grid",
        name: "Inventory Grid",
        description: "Player, ender chest or held shulker items as a slot grid.",
        category: Category::Hud,
        default_enabled: false,
        default_keybind: "",
        default_anchor: Anchor::BottomRight,
        default_dx: 24,
        default_dy: 300,
        default_options: &[("type", "PLAYER"), ("showTitle", "true"), ("slotBounds", "false")],
        implemented: true,
        lunar_id: "",
    },
    ModuleDef {
        id: "player-preview",
        name: "Player Preview",
        description: "3D paper doll of the local player.",
        category: Category::Hud,
        default_enabled: false,
        default_keybind: "",
        default_anchor: Anchor::BottomRight,
        default_dx: 24,
        default_dy: 380,
        default_options: &[("rotation", "180"), ("pitch", "0"), ("modelScale", "30")],
        implemented: true,
        lunar_id: "",
    },
```

**Id clashes / near-clashes `[LOCAL modules.rs]`**

| New id | Existing row | Resolution |
|---|---|---|
| `itemtracker` | catalog `itemtracker` (inert) | Promote the existing row; never add a second row with the same id. |
| `tps` | `hypixeltps` (different mod) | No clash; keep both. |
| `inventory-grid` | `inventorymod` (Gameplay) | Different feature; no clash. |
| `in-game-time` | `clock` (real time) | Different data; no clash. |
| `player-preview` | `3dskins` (Gameplay) | Different scope; no clash. |
| `mouse-strokes`, `block-place-count`, `item-lore`, `custom-text`, `c-counter`, `entity-counter` | none | No clash. |

The registry coverage tests (`research/58` §4, `modules.rs` doc comment) must be regenerated
after these rows are added; `itemtracker` changes from inert to implemented, so its
`implemented` flag and options move to the HUD block.

---

## 8. Prioritised top 10 (S/M/L)

| Rank | Element | Effort | Why first |
|---|---|---|---|
| 1 | TPS | S | One counter, no new render path, fills a real gap. |
| 2 | Mouse Strokes | M | New polyline draw, but unique aim feedback. |
| 3 | Block Place Count | S | Reuses the click ring; bridging value. |
| 4 | Item Tracker | M | Inventory diff + icon helper; the icon helper is reused later. |
| 5 | Item Lore | S | Held stack + multi-line text path. |
| 6 | In-Game Time | S | One arithmetic line. |
| 7 | Custom Text | S | Agent-pushed string, zero game state. |
| 8 | C Counter | S | Debug string parse. |
| 9 | Entity Counter | S | World entity list size. |
| 10 | Inventory Grid | L | Slot grid + item renderer + three modes. |

`Player Preview` (L) is rank 11: the 3D render path is worth doing once the item icon helper
exists. Effort legend: S = 1-2 days, M = 3-5 days, L = 1-2 weeks.

---

## 9. Do not add

| Element | Reason |
|---|---|
| Clock (analogue) | Text clock is the Lunar idiom; face + hands costs more draw for less info. |
| Player Head | Subsumed by Player Preview. |
| Shape | Decorative; use the existing background/border options. |
| Social Stats | Network fetch, API keys, rate limits; not a HUD merge item. |
| Weather (real world) | Geolocation + network service; Lunar's WEATHER_CHANGER is a game mod, not a display. |
| Battery | Windows-laptop-only JNA backend; niche. |
| Media / Lyrics | Per-OS media APIs (WinRT, DBus, MPRIS, macOS framework); large platform surface. |
| Shader pack name | Lunar already declares `shaderpackdisplay`; promote that row. |
| Resource pack name | Lunar already declares `packdisplay`; promote that row. |
| Custom Image | Arbitrary file decode + GPU upload; not needed for the HUD merge. |
| CPS / Potion Effects / Ping / FPS / Keystrokes as replacements | Lunar's versions are richer or more recognisable (§4.3). |
| Position as a replacement | Lunar COORDINATES already carries more; take the colours only. |

---

## 10. Build order

1. Style rulebook into the helper: confirm `HUD_PANEL_COLOR`, `HUD_BORDER_COLOR`,
   `HUD_BORDER_THICKNESS`, radius `4`, 4 px inset, `/1.88` baseline are used by every
   element path (§5). `[LOCAL]`
2. Grow `HUD_ELEMENT_COUNT` to 34, add the id table and defaults (§6).
3. Ship the S elements first: TPS, Block Place, Item Lore, In-Game Time, Custom Text,
   C Counter, Entity Counter.
4. Add the item-icon helper, then Item Tracker and Inventory Grid.
5. Add the polyline helper, then Mouse Strokes.
6. Add the 3D render path, then Player Preview.
7. Port the hybrid options (§6.1) onto existing elements, one option at a time, defaults
   unchanged.
8. Only then the editor features from §3: per-HUD visibility keybind, HUD groups,
   snap edges and gap markers, measurement overlay. Editor work must not change HUD chrome.

---

## Summary

- EvergreenHUD registers 43 elements; 11 ADD, 10 HYBRID, 12 NO, the rest HAVE.
- Lunar's style wins everywhere: panel `0x6F000000`, border `0x9F000000` at `0.5`, radius
  `4`, 4 px inset, Minecraft font, shadow on, alpha floor 4, `/1.88` baseline, 10 anchors.
- OneConfig's editor adds keybinds, groups, anchors, snap edges, gap/measure overlays,
  static resize, clipboard and 100-step undo beyond `research/58`.
- 11 new ids at indices 23..33; `itemtracker` is promoted, not duplicated.
