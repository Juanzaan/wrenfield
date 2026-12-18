# 82 - HUD + editor parity matrix (Lunar inventory vs Lunar One)

Date: 2026-12-18. Audit worker in `ojbs-lunarclient making`, read-only.
One new file, this one. No `crates/`, `java/` or existing `research/*.md` was modified.
No game or build was run; every claim is from reading the working tree.

**Inputs read**

- `research/56-lunar-hud-exact-port.md` (Lunar HUD framework, element inventory, editor constants, delta list)
- `research/27-lunar-hud-rendering-re.md` (draw chain, geometry, editor, chroma)
- `research/12-hud-editor-spec.md` (editor capability list; superseded on the anchor count by 56)
- `research/52-lunar-menu-ui-loader-re.md` §4 (editor constants and behaviours)
- `research/71-hud-merge-lunar-oneclient.md` (OneClient/Evergreen additions and hybrids)
- `research/73-hud-performance-bakeoff.md` (our helper's FBO/cache state and gaps)
- `java/ojbs-helper/src/OjbsHelper.java`, `java/ojbs-helper/src/OjbsScreen.java`
- `crates/ojbs-core/src/modules.rs`, `config.rs`, `hud_model.rs`
- `crates/ojbs-hud/src/hud.rs`, `editor.rs`, `lunar.rs`

**Tags.** `[LOCAL]` = read in this tree or in the cited research doc. `[INFERRED]` = reasoned from code, not observed at runtime.
There is no "round-2" document in `research/`. The second-round notes are taken here to be
`research/56` §4.3 (corrections) plus `research/27` §5 (match-it list); that assumption is repeated where it matters.

**Status legend**

- **FULL** - draw path, documented options, anchor/scale math and editor behaviour all match Lunar.
- **PARTIAL** - a path exists, but options, render math or editor behaviour diverge.
- **MISSING** - no path or no behaviour.

---

## 0. Bottom line

- The Java helper carries **23 HUD elements + a separate chat overlay** (`HUD_ELEMENT_COUNT = 23`,
  `OjbsHelper.java:217`, ids `:234-239`). Nineteen map to a Lunar element; four are ours
  (`watermark`, `staff_list`, `xp_bar`, `food_bar`). **None reaches FULL.**
- The Rust HUD draws the **same 23 ids** (`hud.rs:134-172`) with reduced content. It has **no**
  OneClient ADD element from `research/71` and **none** of the ten hybrid option sets.
- There are two editors: the Rust canvas editor (`crates/ojbs-hud/src/editor.rs`) and the Java
  HUD tab editor inside `OjbsScreen.java`. Neither has a **scale handle**.
- Java editor uses **11 anchors**, including a plain `bottomCenter` Lunar does not have, and the
  indices after `bottomCenterLeft` no longer line up with the helper's 10-anchor enum
  (`OjbsScreen.java:217-223` vs `OjbsHelper.java:179-188`).
- Six P0 defects: no config-to-helper bridge found, the default scale divisor is inverted,
  the Java anchor table is shifted, the Java editor never seeds from the live config,
  the Rust scale model does not divide offsets by scale, and the HUD is hidden while the
  Java editor is open.

---

## 1. Method

1. Built the Lunar element inventory from `56` §2-§3 and `27` §1, keeping the exact option
   names and defaults those docs verified.
2. Located every element in the Java helper (`hudElementIds`, `hudMeasureElement`,
   `hudDrawElementBody`) and in the Rust registry (`modules.rs`, `draw_module`).
3. Checked the option surface: Java public `setHudElement*` methods (`:1390-1664`), the
   per-element option reads inside draw functions, and the Rust `option_bool`/`option_f32` reads.
4. Checked anchor/scale: `hudAnchorOriginX/Y`, `hudEdgeRateX/Y`, `hudGetScale` on the Java side;
   `anchor_origin`, `resolve_lunar_position`, `module_scale`, `scaled` on the Rust side.
5. Checked editor behaviours against `52` §4 and `56` §4, once for each editor.
6. Cross-checked the OneClient list against `71` §4 and §6.

Line numbers are from this checkout. `research/73` warns the Java helper was being edited by
another worker; method names are the stable reference where a line may drift.

---

## 2. Lunar HUD element inventory and our coverage

`ID` is Lunar's module id as listed in `56` §2. "Our path" is the helper id / Rust module that
draws it. Status is the best available path (Java or Rust), not the worse one.

| # | Lunar ID | Key Lunar options / defaults (56/27) | Our path | Status |
|---|---|---|---|---|
| 1 | FPS | `showFPSText=true`, `reverseOrder=false`; size 56x18 (50..62 x 10..22) | `fps` | PARTIAL |
| 2 | CPS | `showCPSText=true`, `rightClick=false`, `reverseText=false`, `ignoreCancelledClicks=false`, `lineColor=0xFF202020`; 56x18 | `cps` | PARTIAL |
| 3 | KEYSTROKES | W/A/S/D/SPACE/LMB/RMB + mouse tracker; box 18, border 1, bg `0x6F000000`, pressed `0x6FFFFFFF`, text pressed black, 0.5 s anim, compact mode | `keystrokes` | PARTIAL |
| 4 | COORDINATES | `background`, `textShadow`, `border`, thickness 0.5, bg `0x6F000000`, border `0x9F000000`, `cardinalDirection`, `directionAffect`, `decimalPlaces=2`, `showLabel`; XYZ/biome/direction/chunks | `coordinates` | PARTIAL |
| 5 | POTION_EFFECTS | NORMAL/MINIMAL/VANILLA; `background`, `textShadow`, thickness 0.5, bg/border, `effectName/Duration/Amplifier`, `potionBlink`, `blinkDuration=10`; dummy entries in editor | `potion-effects` | PARTIAL |
| 6 | ARMORSTATUS | protection + durability children; `itemCount`, `itemName`, `damageOverlay`, `background`, `border`, `vanillaMode`, `hotbarAnchor`; 2 px gap, +4 panel, 2/3 content | `armor-status` | PARTIAL |
| 7 | SCOREBOARD | header/body `0x50000000`, border `0x9F000000` at 0.5, `border=false`, `textShadow=false`, 15 rows, 2 px inset, `lockToVanillaPosition`, hidden | `scoreboard` | PARTIAL |
| 8 | BOSSBAR | 182 wide, TOP_CENTER (0,1), scale 0.5..1.5, `useMinecraftGUIScale`, bar colour, `renderBar`, `renderBossText`, `customBossBar`, `lockToVanillaPosition` | none | MISSING |
| 9 | ACTION_BAR | `lockToVanillaPosition` + the standard text options | none | MISSING |
| 10 | CHAT | `chatShadow`, `unlimitedChat`, `smoothChat`, background/input opacity, tabs, popups, emoji; replaces vanilla chat | Java chat overlay (`OjbsHelper.java:6570`) | PARTIAL |
| 11 | CROSSHAIR | thickness 1, width/height 4, gap 0, colour -1, dot 3, outline `0x88000000`, `gridStretch`, dynamic bow/attack, spectator | none | MISSING |
| 12 | HURT_CAM | `disableHurtCam=false`, `hurtShakingIntensity=1.0`, `oldCameraTilt=false` | none | MISSING |
| 13 | ITEM_PHYSICS | `rotationSpeed=0.5` | none | MISSING |
| 14 | PING | width 56; height 10/18/28 from background+icon; `background`, `brackets`, `textShadow`, `iconMode`; 5 bars 2x7 at 2x; tiers 150/300/600/1000; `dynamicPingColor` | `ping` | PARTIAL |
| 15 | SERVER_ADDRESS | `serverIcon=true`; 56x18 | `server-address` | PARTIAL |
| 16 | COOLDOWNS | circle start/end/edge and text colours | Apollo cooldown list (`OjbsHelper.java:3651`), not the Lunar element | PARTIAL |
| 17 | TITLES | `showTitle`, `showSubtitle`, `keepTitleCentered`, `showInHudEditor`; scale 0.5..1.5 | Apollo title (`OjbsHelper.java:3636`), not the Lunar element | PARTIAL |
| 18 | TEAM_VIEW | `apolloTeams`, `teamviewHypixel`, Hypixel team/party colours | team data feeds `staff_list` | MISSING |
| 19 | WEATHER_CHANGER | `rainStrength=1.0`, `rainColor=-1`, `playThunderSound`, `lightningFreq=1.0`, radius 128, offset Y 0 | none | MISSING |
| 20 | MEMORY | text colour overridden from a mod option | `memory` | PARTIAL |
| 21 | CLOCK | `militaryTime=false`, `showAmPm=true` | `clock` | PARTIAL |
| 22 | REACH_DISPLAY | 65x18 (40..72 x 10..22); `reverseOrder`, `hideZero`, `highlightAttackablePlayers`, `highlightColor` | `reach` | PARTIAL |
| 23 | COMBO | text element, decays on timeout | none (`combo` catalog row only) | MISSING |
| 24 | DIRECTION_HUD | width 280, marker, marker value, direction/marker colours, bg/border, teammates/waypoints/external markers | `direction` (text only) | PARTIAL |
| 25 | ITEM_COUNTER | `renderItemIcon`, `background`, bg/border `0x6F000000`, thickness 0.5, `childScale=1.0` | `item_counter` | PARTIAL |
| 26 | SATURATION | `showSaturationOverlay`, `saturationColor=0xFFFFC600`, `useInverseColor` | `saturation` | PARTIAL |
| 27 | DAY_COUNTER | size 46x18 | `day-counter` | PARTIAL |
| 28 | POTION_COUNTER | TOP_CENTER (0,62), 56x18 | `potion-counter` | PARTIAL |
| 29 | PLAYTIME | session timer | `playtime` | PARTIAL |
| 30 | MOMENTUM | `useGroundSpeed`, `useAverageVelocity`, `averagingPeriod=8` | `velocity` | PARTIAL |
| 31 | FOV | current FOV degrees | none | MISSING |
| 32 | INVENTORY_MOD | 0.25..2.0 child; hotbar customizer, drop protection, key overlay, potion quick display, slot lock/bind, inventory HUD, animations, search | none | MISSING |
| 33 | TAB | header/footer/background `0x80000000` | none | MISSING |
| 34 | NAMETAG | (draw body not in jar slice) | none | MISSING |
| 35 | TOOLTIP_PREVIEW | shulker / pick-block / map / ender-chest variants | none | MISSING |
| 36 | PVP_INFO | health / melee / projectile children | none | MISSING |
| 37 | STOPWATCH | (draw body not in jar slice) | none | MISSING |
| 38 | MARKERS | (draw body not in jar slice) | none | MISSING |
| 39 | LOCATOR_BAR | (draw body not in jar slice) | none | MISSING |
| 40 | MINIMAP | (draw body not in jar slice) | none | MISSING |
| 41 | WAILA | (draw body not in jar slice) | none | MISSING |
| 42 | AUDIO_SUBTITLES | (draw body not in jar slice) | none | MISSING |
| 43 | KNOCKBACK_GROUND_GRAPH | 70x70 | none | MISSING |
| 44 | KNOCKBACK_JUMP_TIMING | MIDDLE_CENTER, 0,-22 | none | MISSING |
| 45 | COSMETICS_DEBUG_WAILA | debug element | none | MISSING |
| 46 | HYPIXEL_BEDWARS_* | family of game elements | none | MISSING |
| 47 | SKYBLOCK_* | family of game elements | none | MISSING |
| 48 | REPLAYMOD_RECORDING_INDICATOR_CHILD | child element | none | MISSING |
| 49 | TOTEM_ANIMATION_OVERLAY_CHILD | child element | none | MISSING |
| 50 | STICKY_NOTES | (draw body not in jar slice) | none | MISSING |
| 51 | HOTBAR_CUSTOMIZER | (draw body not in jar slice) | none | MISSING |
| 52 | INVENTORY_HUD | (draw body not in jar slice) | none | MISSING |

Rows 34-42 and 50-52 are named in `56` §2 as "id/anchor verified, drawing math unknown"; that is
a limit of the Lunar jar slice, not of this audit.

**Counts.** 19 Lunar elements have some path, 33 have none, and the family/child rows are
grouped. Every existing path is PARTIAL; none is FULL.

---

## 3. The 23 helper elements + chat

Columns: `opts` = Lunar option surface wired; `a/s` = anchor and scale model;
`ed` = editable in the HUD editor; `content` = the data the element shows.
Java evidence is `OjbsHelper.java` unless stated; Rust is `hud.rs`; registry defaults are
`modules.rs`.

| # | id | Lunar twin | Java draw | Rust draw | opts | a/s | ed | content | Status |
|---|---|---|---|---|---|---|---|---|---|
| 0 | `watermark` | none | L465-498 Rust / Java `:2439-2441` | `draw_watermark` L465-498 | PARTIAL | PARTIAL | PARTIAL | FULL | PARTIAL |
| 1 | `clock` | CLOCK | `:2442-2444` | `draw_clock` L500-518 | PARTIAL | PARTIAL | PARTIAL | FULL | PARTIAL |
| 2 | `cps` | CPS | `:2445-2452` | `draw_cps` L520-564 | PARTIAL | PARTIAL | PARTIAL | PARTIAL | PARTIAL |
| 3 | `keystrokes` | KEYSTROKES | `:2453-2456`, `hudDrawKeystrokes` L2268-2298 | `draw_keystrokes` L566-642 | PARTIAL | PARTIAL | PARTIAL | PARTIAL | PARTIAL |
| 4 | `coordinates` | COORDINATES | `:2457-2466` | `draw_coordinates` L685-695 | PARTIAL | PARTIAL | PARTIAL | PARTIAL | PARTIAL |
| 5 | `direction` | DIRECTION_HUD | `:2467-2475` | `draw_direction` L697-707 | PARTIAL | PARTIAL | PARTIAL | PARTIAL | PARTIAL |
| 6 | `fps` | FPS | `:2476-2478` | `draw_fps` L709-718 | PARTIAL | PARTIAL | PARTIAL | FULL | PARTIAL |
| 7 | `ping` | PING | `:2479-2486`, `hudDrawPing` L2661-2673 | `draw_ping` L720-733 | PARTIAL | PARTIAL | PARTIAL | PARTIAL | PARTIAL |
| 8 | `armor-status` | ARMORSTATUS | `:2487-2496`, `hudDrawArmorStatus` L2613-2658 | `draw_armor_status` L735-745 | PARTIAL | PARTIAL | PARTIAL | PARTIAL | PARTIAL |
| 9 | `potion-effects` | POTION_EFFECTS | `:2497-2499`, `hudPotionLines` L2702-2761 | `draw_potion_effects` L830-870 | PARTIAL | PARTIAL | PARTIAL | PARTIAL | PARTIAL |
| 10 | `saturation` | SATURATION | `:2500-2510` | `draw_saturation` L757-766 | PARTIAL | PARTIAL | PARTIAL | FULL | PARTIAL |
| 11 | `potion-counter` | POTION_COUNTER | `:2511-2513` | `draw_potion_counter` L768-777 | PARTIAL | PARTIAL | PARTIAL | FULL | PARTIAL |
| 12 | `day-counter` | DAY_COUNTER | `:2514-2521` | `draw_day_counter` L779-788 | PARTIAL | PARTIAL | PARTIAL | PARTIAL | PARTIAL |
| 13 | `server-address` | SERVER_ADDRESS | `:2522-2526` | `draw_server_address` L790-799 | PARTIAL | PARTIAL | PARTIAL | FULL | PARTIAL |
| 14 | `memory` | MEMORY | `:2527-2533` | `draw_memory` L801-811 | PARTIAL | PARTIAL | PARTIAL | FULL | PARTIAL |
| 15 | `playtime` | PLAYTIME | `:2534-2536` | `draw_playtime` L813-828 | PARTIAL | PARTIAL | PARTIAL | FULL | PARTIAL |
| 16 | `velocity` | MOMENTUM | `:2537-2545` | `draw_velocity` L907-916 | PARTIAL | PARTIAL | PARTIAL | FULL | PARTIAL |
| 17 | `reach` | REACH_DISPLAY | `:2546-2550`, `hudReachText` L2820-2835 | `draw_reach` L918-927 | PARTIAL | PARTIAL | PARTIAL | PARTIAL | PARTIAL |
| 18 | `scoreboard` | SCOREBOARD | `hudDrawScoreboard` L2398-2428, measure L2869-2918 | `draw_scoreboard` L1059-1086 | PARTIAL | PARTIAL | PARTIAL | PARTIAL | PARTIAL |
| 19 | `staff_list` | none | `:2554-2556`, `hudStaffLines` L2837-2867 | `draw_staff_list` L1088-1115 | PARTIAL | PARTIAL | PARTIAL | FULL | PARTIAL |
| 20 | `item_counter` | ITEM_COUNTER | `:2557-2565` | `draw_item_counter` L929-941 | PARTIAL | PARTIAL | PARTIAL | FULL | PARTIAL |
| 21 | `xp_bar` | none (INVENTORY_MOD is different) | `:2566-2569`, `hudDrawXpBar` L2349-2364 | `draw_xp_bar` L1164-1174 | PARTIAL | PARTIAL | PARTIAL | FULL | PARTIAL |
| 22 | `food_bar` | none | `:2570-2573`, `hudDrawFoodBar` L2367-2395 | `draw_food_bar` L1176-1195 | PARTIAL | PARTIAL | PARTIAL | FULL | PARTIAL |
| 23 | chat | CHAT | not an element; overlay `:6570` | catalog row only (`modules.rs:500`), placeholder | PARTIAL | MISSING | PARTIAL | PARTIAL | PARTIAL |

### 3.1 Why every row is PARTIAL

**Java side**

- The generic option setters exist (`:1390-1664`: enabled, anchor, offset, scale, background,
  border, text shadow, rounded corners, chroma, speed, type, plus globals for GUI scale, clock,
  potion mode and scoreboard lock), but **no caller of any of them exists in this repo**
  (grep for `setHudElement*` returns only the definitions). If the agent bridges them by
  reflection at runtime, that bridge is not in the tree. With no caller the table is fixed at
  its `static {}` defaults (`:325-368`): all 23 enabled, scale 1, shadow/background/rounded on.
- No setter exists for `hudElementAlign`, text colour, panel colour or border colour, so those
  fields can never change (`:245-255` vs `:1390-1664`).
- Element-specific Lunar options are not modelled per element: ping bars/height modes, CPS
  right-click/reverse/line colour, potion blink/overrides, armour protection child, scoreboard
  header/body colours, coordinates biome/chunks/decimals, and so on.
- Anchor origin and pivot math is a correct port (`:1712-1781`), and offsets are applied at
  `1/scale` (`:2099-2100`), but `hudGetScale` deviates from the documented formula when
  `hudGuiScale` is unset (`:1860-1868`, defect D2).
- Every element can be drawn, but only the `case` elements (3, 7, 8, 18, 21, 22) have their own
  body; the rest share `hudDrawLines` (`:2184-2260`).

**Rust side**

- All 23 dispatch (`draw_module` L134-172), but `module_scale`/`scaled` multiply a global scale
  and `resolve_lunar_position` adds `dx` directly in canvas space (L32-41, L381-412). Offsets are
  not divided by scale and the anchor origin is not evaluated in `canvas/scale` space.
- `roundedCorners` and `border` are never read; radii are fixed 5/6/7. `background` is read in
  some paths and ignored in others (watermark, clock, CPS, keystrokes always draw a panel).
- `textShadow` defaults to `false` and is only read by `draw_placeholder` and `draw_list_panel`;
  `draw_status_panel` ignores it (L210, L1047, L682).
- Text is vertically centred (`draw_text_vcenter*`), not Lunar's `h/1.88` baseline.

### 3.2 Element-specific gaps worth naming

- **Ping** - bars 5 x (2 wide, 14 tall) at 4 px pitch (`:2661-2668`), a single fixed height.
  Lunar is 1 px bars on a 2 px pitch, 7 tall, scaled 2x, and the element height is 10/18/28 from
  background/icon. Brackets use the text colour, not a bracket colour; `hudPingColor` is always
  dynamic (`:2696-2700`).
- **Keystrokes** - fixed 18 px boxes and LMB/RMB above SPACE (`:2291-2297`). Lunar puts SPACE
  under A/S/D and the mouse buttons below it, has a mouse tracker, compact mode and per-key
  options. Rust uses 24 px boxes and no press animation (`:579-581`).
- **Armour** - icons and durability overlay at `x+2, y+3+18*row` (`:2642-2651`), panel drawn
  even when the background option is off (`:2613-2615`). No protection child, item name,
  damage overlay, hotbar anchor or vanilla mode.
- **Potion effects** - three modes exist only as a global (`hudPotionMode`), no dummy effects in
  the editor, no blink, no icons or per-effect overrides (`:2702-2761`).
- **Scoreboard** - header and body share one colour, rows are always `name: score`, there is no
  synthetic "Lunar Client" objective, no hidden/display-toggle option (`:2398-2428`).
- **Chat** - the overlay is real (`renderChatOverlay`, `:6570`), but it is not a HUD element:
  its position comes from chat settings, and the editor's `chat` box writes `lunarAnchor/x/y`
  that the overlay never reads.
- **Reach** - range is hardcoded to 4.5 (`:2829`), not the player's attack range.
- **Day counter** - `state.day.max(1)` hides day 0 (`hud.rs:786`).
- **Coordinates** - Rust floors to integers and drops biome/chunks/direction (`hud.rs:651-660`);
  Java always prints labels and drops biome/chunks/decimals (`OjbsHelper.java:2462-2464`).

---

## 4. Editor behaviour parity

Lunar constants from `52` §4 and `56` §4.1: 10 anchors, pad 2, reach 30, hit padding 8,
handle 8x8, scale handle 5x5 `0xFF7FFFD4`, snap centre 5 / edge 2, drag 3, clamp 2,
undo 50, double-click 250 ms, scale step 0.01.

| Behaviour | Lunar | Java `OjbsScreen` | Rust `editor.rs` | Status |
|---|---|---|---|---|
| Anchor set | 10 (`pvwphlfjzuztll`) | 11 incl. plain `bottomCenter` (`:217-223`) | 10 (`hud.rs:250-348`) | PARTIAL |
| Anchor origin math | PAD 2, reach 30, W/2-w+30 / W/2-30 | correct (`:4786-4813`) | correct at scale 1 (`hud.rs:381-402`) | PARTIAL |
| Scale pivot | `origin - edgeRate*scale` | exposed, not used by a handle (`:1767-1781`) | exposed in `hud_model`, not used by `hud.rs` | MISSING |
| Drag move | yes, group drag | yes (`:5091-5132`) | yes (`:446-511`) | FULL |
| Drag threshold 3 px | yes | yes (`:5092-5098`) | yes (`:461-467`) | FULL |
| Snap to screen centre 5 px | yes | against anchors only (`:5185-5190`) | no anchor snap; grid only (`:470-488`) | PARTIAL |
| Snap to element edges 2 px | yes | no element-to-element pass | no | MISSING |
| Snap guide colour | `0xFFD93CFF` | `0x80FF7799` (`:4896-4901`) | accent preview, not an anchor guide (`:863-868`) | PARTIAL |
| Multi-select click | Ctrl toggles | yes (`:5065-5068`, `:4998-5023`) | yes (`:392-404`) | FULL |
| Marquee | yes | no; empty click clears (`:5045-5050`) | yes (`:430-442`, `:517-533`) | PARTIAL |
| Undo/redo | 50, grouped by stepId | 50, burst grouping, no stepId (`:5385-5428`) | 32, one snapshot per gesture (`:20`, `:80-108`) | PARTIAL |
| Redo cleared on edit | yes | yes (`:5397`) | yes (`:86`) | FULL |
| Profiles | Lunar profile list, cap 8 | 8 in memory, export/import via edit ring (`:5448-5527`) | none | PARTIAL |
| Reset position | RMB / double click 250 ms | RMB 250 ms + R + detail reset (`:5145-5165`, `:5247-5274`) | R key (`:599-609`) | PARTIAL |
| Search | mod/option search | shared menu search; option search disabled in HUD mode (`:6257`) | none | PARTIAL |
| Colour picker | Lunar colour option | HSV picker + hex + swatches in detail pane (`:2180-2404`) | none | PARTIAL |
| Keybind capture | Lunar key option | detail pane capture (`:4518-4540`) | none | PARTIAL |
| Hide | X handle, Ctrl+X | X handle + Delete toggle (`:4903-4909`, `:5309-5321`) | Delete disables (`:610-616`) | FULL/PARTIAL |
| Scale handle | 5x5 drag | none; only gear/X (`:4853-4860`) | none; panel +/- (`:662-784`) | MISSING |
| Gear/X handles | 8x8 | 8x8 drawn dark, not Lunar colours (`:4903-4909`) | none | PARTIAL |
| Grid | n/a (our addition) | 8 px (`:4876-4883`) | 8 px, major every 5 (`:815-837`) | FULL |
| On-screen clamp | 2 px | 2 px (`:5219-5232`) | 2 px (`:204-216`) | FULL |
| Z-cycle | alt-click stack | no | Tab / Shift+Tab (`:562-570`) | PARTIAL |
| Double-click reset | 250 ms | no (RMB only) | no | MISSING |
| `panelIndex` renumber | 3-column grid, dense | no | no | MISSING |
| Shortcut sheet | n/a | one hint line (`:4914-4915`) | 3-line cheatsheet (`:963-977`) | FULL |

**Java editor integration.** `hudEntryEnsure` creates every entry at `topRight, 0, 0, visible`
(`:4755-4770`); `hudSyncEntries` only ensures ids (`:4773-4779`). Nothing reads the module's
current anchor/offset/hidden state, so the editor canvas does not reflect the live HUD. Entries
are pushed back as `lunarAnchor`, `x`, `y`, `hidden` (`:5431-5444`) - `x`/`y`, not `dx`/`dy` - and
no Rust drain for those keys exists in this repo (grep for `lunarAnchor` finds only the option
name and tests). The edit ring is consumed by Java's own import path (`:5499-5527`).

**Capacity.** `OjbsHelper.MAX_MODS = 64` (`:427`) and the editor arrays are sized from it
(`:518-523`), while the registry has 70 HUD rows (23 implemented + 47 catalog, `71` §1). Six HUD
rows cannot appear in the editor.

---

## 5. OneClient additions from research/71

### 5.1 The 11 ADD elements

All are absent from `modules.rs` as implemented rows. `itemtracker` exists only as an inert
catalog row (`modules.rs:532`).

| Element | Spec | Status | Evidence |
|---|---|---|---|
| TPS | `71` §6 A1 | MISSING | no `tps` row in `modules.rs:168-490` |
| Mouse Strokes | A2 | MISSING | no `mouse-strokes` row |
| Block Place Count | A3 | MISSING | no `block-place-count` row |
| Item Tracker | A4 | MISSING | catalog `itemtracker` only (`modules.rs:532`) |
| Item Lore | A5 | MISSING | no `item-lore` row |
| In-Game Time | A6 | MISSING | no `in-game-time` row |
| Custom Text | A7 | MISSING | no `custom-text` row |
| C Counter | A8 | MISSING | no `c-counter` row |
| Entity Counter | A9 | MISSING | no `entity-counter` row |
| Inventory Grid | A10 | MISSING | no `inventory-grid` row |
| Player Preview | A11 | MISSING | no `player-preview` row |

### 5.2 The 10 hybrid option sets (`71` §6.1)

None is present. `modules.rs` gives the mapped modules only `background`, sometimes `labels` or
`textShadow`:

| Element | Options asked for | Present today |
|---|---|---|
| `fps` | `format` with `#fps #avg #p95 #low1 #cst` | none (`modules.rs:254-266`) |
| `ping` | `format`, `showAverage` | none (`:268-280`) |
| `keystrokes` | `fadeInMs`, `fadeOutMs`, `jumpPulse`, `showCps` | none (`:212-224`) |
| `armor-status` | `extraInfo`, `textPosition`, `dynamicColor` | none (`:282-294`) |
| `item_counter` | `countFormat`, `countShulkers`, `countEnderChest`, `hideWhenEmpty` | none (`:450-462`) |
| `combo` | `discardTime`, `minCombo`, `noHitMessage` | inert catalog row |
| `reach` | `discardTimeMs`, `hideAfter` | none (`:408-420`) |
| `coordinates` | `perAxisColors`, `showYawPitch` | `background`, `labels` only (`:226-238`) |
| `direction` | `compassStrip`, `showBearing`, `showAxis` | `background` only (`:240-252`) |
| `velocity` | `useX/Y/Z`, `unit`, `smoothing` | `background` only (`:394-406`) |

### 5.3 OneConfig editor features (`71` §3)

| Feature | Status | Where |
|---|---|---|
| Per-HUD visibility keybind + Held/QuickPress + 300 ms | MISSING | - |
| Toggle keybind | MISSING | module keybind exists in the model, no HUD editor capture in Rust |
| Show-in F3/Tab/GUIs/Chat gates | MISSING | - |
| HUD-to-HUD anchoring, 9 points, depth 16 | MISSING | - |
| Background merge, `HUD_MERGE_TOUCH=2` | MISSING | - |
| Snap edges hold during resize | MISSING | - |
| Snap constants 8/4/0.01/0.05 | PARTIAL | grid 8 only (`config.rs:141-150`) |
| Gap markers | MISSING | - |
| Measurement overlay | MISSING | - |
| Grid overlay, 8 px | PARTIAL | Rust `:815-837`; Java 8 px |
| HUD groups + group layout | MISSING | - |
| Static sizing / resize axes / pinned corner | MISSING | - |
| Clipboard actions | MISSING | - |
| Undo limit 100 | PARTIAL | Java 50, Rust 32 |
| Keep-on-screen clamp 12 px | PARTIAL | both clamp at 2 px |
| Section grid 3x3 | MISSING | - |
| Vanilla HUD ghosts | MISSING | - |
| HUD tour | MISSING | - |
| Shortcuts dialog | PARTIAL | Rust cheatsheet; Java hint line |
| Alignment picker | PARTIAL | anchor cycle in Rust panel; anchor ids in Java |
| Pivot fractions | MISSING | pivot exposed, not used |
| Chroma + speed per element | PARTIAL | Java helper has chroma; Rust has none |
| Font/weight/case options | MISSING | - |
| Profile isolation | PARTIAL | Java in-memory profiles; Rust Lunar import (`lunar.rs:128-278`) |

### 5.4 Do-not-port list

`71` §9 says do not add analogue clock, player head, shape, social stats, real weather, battery,
media, lyrics, shader name, resource pack name, custom image, or Evergreen replacements for CPS,
potion effects, ping, FPS, keystrokes, position. All are correctly absent as new elements; the
existing resource-pack/shader catalog rows are still inert.

---

## 6. Visual defects ranked

Priority is visible impact on a normal HUD, not effort. `[LOCAL]` evidence.

### P0 - the HUD is wrong before any option is touched

| ID | Defect | Evidence | Impact |
|---|---|---|---|
| D1 | No config-to-helper bridge for the 23 Java elements; every `setHudElement*` is uncalled in this repo | `OjbsHelper.java:1390-1664`; grep finds no callers | Menu edits (enable, anchor, scale, shadow, background, chroma) never reach the in-game HUD; all 23 always draw at defaults |
| D2 | Default scale divisor is `1/mcScale`, so `s = option * mcScale` instead of `option / mcScale` when `hudGuiScale` is unset | `OjbsHelper.java:1860-1868` | At GUI scale 2 the element scale is 2 instead of 0.5 - a 4x linear difference from Lunar's formula |
| D3 | Java editor has 11 anchors with a plain `bottomCenter`; helper has 10 and rejects `bottomCenter` | `OjbsScreen.java:217-223`; `OjbsHelper.java:179-188`, `:1823-1825` | Bottom-centre-right and bottom-right selections are written one index high or dropped; layout lands on the wrong edge |
| D4 | Java editor entries are seeded at `topRight, 0, 0` and never read the live config | `OjbsScreen.java:4755-4779` | The editor shows every element stacked top-right; the first save overwrites real positions |
| D5 | Rust resolves anchors in full-canvas space and applies `dx` directly; no `x/scale`, no pivot | `hud.rs:381-412`, `:451-463`, `:86` | An element drifts away from its anchor edge as its scale changes; Lunar pins the anchor edge |
| D6 | Java HUD is hidden under any screen (`mc.m == null`) and elements with no data hide themselves; no editor flag, dummy lines or placeholder | `OjbsHelper.java:3367-3369`, `:2487-2553` | The editor canvas shows stand-in boxes, not the live HUD; empty armour/potion/scoreboard cannot be judged or selected |

### P1 - visibly not Lunar

| ID | Defect | Evidence | Impact |
|---|---|---|---|
| D7 | Rust panel radius is fixed 5/6/7; `roundedCorners` and `border` options are never read | `hud.rs:483-484, 515-516, 552-553, 579-581` | Every Rust panel differs from Lunar's 4 (or 0) |
| D8 | Rust `textShadow` defaults false and `draw_status_panel` ignores it | `hud.rs:210, 682, 1047` | Most elements lose the shadow Lunar defaults to true |
| D9 | Rust text is v-centred, not `y + h/1.88 - lineH/2 + 0.5` | `hud.rs:682, 868, 1148` | Text sits a pixel or two off on every panel height |
| D10 | Java FBO composite blits with `SRC_ALPHA` over already alpha-multiplied content and restores framebuffer 0, not the previous binding | `OjbsHelper.java:3071-3091` | Translucent panels get alpha twice; breaks under shader/OptiFine stacks (`73` §2.3) |
| D11 | Occlusion cache is keyed only on time and `hudMarkDirty` never invalidates it; rects are recorded progressively | `OjbsHelper.java:2064-2066, 2122-2182` | Panels clip against last-frame positions for up to 200 ms |
| D12 | Ping is a fixed 14 px bar group; no 10/18/28 height modes, no 4 px inset, brackets use text colour, dynamic colour always | `OjbsHelper.java:2661-2673`, `:268-269` | The ping panel differs at every GUI scale |
| D13 | Keystrokes are fixed boxes: Java LMB/RMB above SPACE, no compact/mouse tracker; Rust 24 px, no animation | `OjbsHelper.java:2268-2298`; `hud.rs:566-642` | Layout is not the recognisable Lunar W/ASD/space/mouse shape |
| D14 | Scoreboard header/body colours are one constant; no synthetic objective, hidden toggle or display message | `OjbsHelper.java:2398-2428, 2869-2918` | A custom-coloured or empty sidebar looks different |
| D15 | Potion effects have no editor dummy entries, blink or icons; mode is global | `OjbsHelper.java:2497-2499, 2702-2761` | The element disappears from the editor when no effects are active |
| D16 | Armour has no protection/durability child, item name, damage overlay, hotbar anchor or vanilla mode; background option ignored | `OjbsHelper.java:2613-2658`, `:367` | Half the Lunar armour information is absent |
| D17 | FPS and CPS strings are reversed/different: `FPS 60`, `L 0 R 0` vs Lunar `60 FPS`, `0 \| 0 CPS` | `hud.rs:540-546, 716`; `OjbsHelper.java:2449, 2477` | Immediate visual mismatch on the two most common elements |
| D18 | Java editor snaps only to anchor origins, not other elements; guide is `0x80FF7799`, not `0xFFD93CFF` | `OjbsScreen.java:5171-5217, 4896-4901` | No element-to-element alignment; wrong guide colour |
| D19 | No scale handle in either editor | `OjbsScreen.java:4853-4860`; `editor.rs:280-298, 662-784` | Scale is only reachable through the panel +/- buttons or the detail option |
| D20 | Profile export caps at 16 chunks x 52 chars = 832 chars | `OjbsScreen.java:248-249, 5485-5496` | A 70-row layout serialises to roughly 2 kB, so import loses the tail |
| D21 | Java profiles are in-memory; Rust has none | `OjbsScreen.java:557-566, 5448-5527` | Profiles vanish on restart; no profile UI in the Rust editor |
| D22 | Undo depth Rust 32 vs Lunar 50; Java has no stepId grouping | `editor.rs:20, 80-108`; `OjbsScreen.java:5385-5400` | Fewer undo steps; rapid distinct edits can fold together |
| D23 | Java draws elements in fixed table order; Rust sorts by `panelIndex` | `OjbsHelper.java:3593-3595`; `hud.rs:419-447` | The two renderers stack the same config differently, and neither matches Lunar's registry order |
| D24 | The editor's `chat` box writes anchor/x/y the chat overlay never reads | `OjbsHelper.java:6570`; `modules.rs:500` | Moving Chat in the editor does nothing |
| D25 | Reach range hardcoded 4.5 | `OjbsHelper.java:2829` | Wrong cap on servers with a different attack range |
| D26 | Day 0 displays as day 1 | `hud.rs:786` | Off-by-one at world start |
| D27 | Coordinates lack decimals, biome, chunks and direction (Rust); Java always labels | `hud.rs:651-660, 692-694`; `OjbsHelper.java:2462-2464` | The Lunar coordinate panel is much richer |
| D28 | Rounded-rect radius clamp ignores Lunar's conditional `w/2` vs `w` for clipped corners | `OjbsHelper.java:3196-3206` vs `56` §1.5 | Corner shape differs when panels overlap |
| D29 | Ping colour is always dynamic; no `dynamicPingColor` option | `OjbsHelper.java:2696-2700` | Colour cannot be pinned |
| D30 | XP/food labels are drawn at panel top, not on the bar centre | `OjbsHelper.java:2362, 2393` | Label sits high in the panel |

### P2 - polish and correctness

| ID | Defect | Evidence |
|---|---|---|
| D31 | `hudCacheDelete` never resets `hudFboFailed`, so one FBO failure is permanent | `OjbsHelper.java:3094-3158` |
| D32 | All 23 HUD modules default enabled; Lunar defaults most off | `OjbsHelper.java:325-362`; `modules.rs:168-490` |
| D33 | No setter for alignment or text/panel/border colour | `OjbsHelper.java:245-255` vs `:1390-1664` |
| D34 | Watermark ignores `text`; Java clock ignores `use24h`; Java coordinates ignore `labels` | `OjbsHelper.java:2439-2465` |
| D35 | Java armour ignores the background option | `OjbsHelper.java:2613-2615` |
| D36 | Rust `faces_right` includes BottomCenterLeft, flipping `dx` relative to Java's `hudInwardX` | `hud.rs:327-335, 406-412`; `OjbsHelper.java:1674-1676` |
| D37 | `MAX_MODS=64` vs 70 HUD rows | `OjbsHelper.java:427`; `71` §1 |
| D38 | Compass boundary at exactly 45 degrees rounds to W | `hud.rs:645-648` |
| D39 | Java editor never renumbers `panelIndex` | `OjbsScreen.java:5431-5444` |
| D40 | No F1 `hideGUI` gate in `onFrame` | `OjbsHelper.java:3367` |

### 6.1 What `research/56` listed that is now resolved

- HUD framebuffer cache: Java now has an FBO with a 50 ms throttle and dirty flag (`73` §3);
  `56` §7 #1 is stale for the Java helper. The Rust canvas is a different renderer.
- Corner radius 4.0: Java uses `HUD_CORNER_RADIUS = 4.0f` (`:197`, `:2195`). Rust still 5/6/7.
- Text alpha floor and chroma: implemented in Java (`:1893-1924`, `:2042`). Rust has neither.
- `/1.88` baseline: implemented in Java `hudDrawLines` (`:2253`). Rust does not.

### 6.2 What is still open from `56` §7 / `27` §5

Quad batching; Rust corner radius; "Lunar look" theme defaults; per-element scale model in Rust;
Rust text-shadow default; Rust chroma; multi-line spacing in Rust; 4 px background padding in
Rust; shared anchor/pivot formula between renderer and editor; editor undo depth/grouping; edge
and centre snapping; Lunar handles; `panelIndex` renumber; exact scoreboard; bossbar; action
bar/titles/chat/crosshair/hurt-cam/item physics; ping bars; potion modes; armour; keystrokes;
occlusion; feature icons/font shader/emoji assets.

---

## 7. Prioritised fix list

Effort: S <= half a day, M 1-3 days, L > 3 days. Each item names the exact function to touch.

| # | Priority | File / function | Change | Effort |
|---|---|---|---|---|
| 1 | P0 | `crates/ojbs-agent` HUD bridge + `OjbsHelper` setters `:1390-1664` | Push each `ModuleConfig` (enabled, anchor, dx/dy, scale, background, border, shadow, rounded, chroma, speed, type) into the helper on config change; add a drain for the edit ring (`lunarAnchor`, `x`, `y`, `hidden`) | L |
| 2 | P0 | `OjbsHelper#hudGetScale` `:1860-1868` | Use `mcScale` as the divisor when `hudGuiScale` is unset, matching `option / guiScale`; or set `hudGuiScale` from the GUI scale in `Boot` | S |
| 3 | P0 | `OjbsScreen` anchors `:217-223`, `hudAnchorX/Y` `:4786-4813` | Replace the 11-entry table with Lunar's 10 ids in the helper's order; delete plain `bottomCenter`; align indices with `OjbsHelper:179-188` | S |
| 4 | P0 | `OjbsScreen#hudEntryEnsure/hudSyncEntries` `:4755-4779` | Seed entries from the live module config on open and after every external change; do not default to top-right | M |
| 5 | P0 | `crates/ojbs-hud/src/hud.rs#resolve_lunar_position/anchor_origin` `:381-412` | Resolve in `canvas/scale` space and apply `dx/scale`, or delete the duplicate and call `ojbs_core::hud_model::resolve` | M |
| 6 | P0 | `OjbsHelper#onFrame/drawHudContent` `:3367-3369, 3587-3637`; `hudMeasureElement` `:2487-2553` | Add an editor flag: draw the HUD above the editor screen, force elements visible, inject dummy armour/potion/scoreboard lines | M |
| 7 | P1 | `hud.rs` panel draw sites `:483, 515, 552, 579` | Read `roundedCorners` (radius 4 or 0) and `border`; one shared panel helper | M |
| 8 | P1 | `hud.rs#draw_status_panel` `:663-683` | Pass `option_bool("textShadow").unwrap_or(true)` to every text call | S |
| 9 | P1 | `hud.rs` text calls / `canvas.rs` | Add a Lunar baseline helper (`h/1.88 - lineH/2 + 0.5`) and use it for text elements | S |
| 10 | P1 | `OjbsHelper#hudCacheEnd` `:3071-3091` | Composite with `ONE, ONE_MINUS_SRC_ALPHA`; save and restore the real framebuffer binding | S |
| 11 | P1 | `OjbsHelper#hudUpdateClips` `:2122-2182` | Invalidate on layout change, not only on 200 ms; compute after all rects are recorded | S |
| 12 | P1 | `OjbsHelper#hudDrawPing` `:2661-2673` + measure `:2479-2486` | 1 px bars at 2x, height modes 10/18/28, 4 px inset, bracket colour, `dynamicPingColor` | M |
| 13 | P1 | `OjbsHelper#hudDrawKeystrokes` `:2268-2298` | Lunar solver: SPACE under ASD, mouse below, compact mode, mouse tracker, per-key options | M |
| 14 | P1 | `OjbsHelper#hudDrawScoreboard` `:2398-2428` | Header/body colour options, synthetic objective, hidden/display toggle, exact row source | S |
| 15 | P1 | `OjbsHelper#hudPotionLines` `:2702-2761` | Dummy entries in editor, blink, icons, per-effect overrides | M |
| 16 | P1 | `OjbsHelper#hudDrawArmorStatus` `:2613-2658` | Protection/durability children, item name, damage overlay, hotbar anchor, background option | M |
| 17 | P1 | `OjbsScreen#hudSnapAdjustX/Y` `:5171-5217` | Add element-edge snapping at 2 px and centre at 5 px against every box; guide `0xFFD93CFF` | M |
| 18 | P1 | `OjbsScreen` editor + `editor.rs` | Scale handle 5x5 `0xFF7FFFD4` with pivot, 0.5 dead zone, 0.01 rounding and min/max clamp | M |
| 19 | P1 | `OjbsScreen#hudProfile*` `:5448-5527`; `editor.rs` | Persist profiles; raise export cap or send a full profile through a dedicated path | M |
| 20 | P1 | `editor.rs` `UNDO_DEPTH:20` | Raise to 50 and group a gesture into one snapshot (already one per drag; add held-key coalescing) | S |
| 21 | P1 | `crates/ojbs-core/src/modules.rs` defaults | Default most HUD rows off, mirroring Lunar's 70/99 off; keep a small core set on | S |
| 22 | P2 | `OjbsHelper` chat `:6570` + `modules.rs:500` | Make chat an element (or make the editor box drive the overlay's anchor) | L |
| 23 | P2 | `OjbsHelper`/`modules.rs` | Add bossbar, action bar, titles, crosshair one at a time; each needs its own draw path | L |
| 24 | P2 | `modules.rs` + `hud.rs` | Add the 11 OneClient elements (`71` §6) | L |
| 25 | P2 | `modules.rs` + draw functions | Add the 10 hybrid option sets (`71` §6.1) | M |
| 26 | P2 | `OjbsHelper#hudReachText` `:2820-2835` | Read the player's attack range instead of 4.5 | S |
| 27 | P2 | `hud.rs#draw_day_counter` `:779-788` | Drop `.max(1)`; display the real day | S |
| 28 | P2 | `hud.rs#format_xyz` `:651-660` | Two decimals, biome, chunks, direction; honour `showLabel` | M |
| 29 | P2 | `OjbsHelper#hudRoundedRectClipped` `:3190-3226` | Match Lunar's conditional radius clamp | S |
| 30 | P2 | `OjbsHelper#hudDrawXpBar/hudDrawFoodBar` `:2349-2395` | Centre the label against the bar | S |
| 31 | P2 | `OjbsHelper#hudCacheDelete` `:3142-3158` | Reset `hudFboFailed` when the context/size changes | S |
| 32 | P2 | `OjbsScreen` HUD entries `:5431-5444` | Renumber `panelIndex` densely on save and drop zero values | S |
| 33 | P3 | `hud.rs#compass_direction` `:645-648` | Use floor-based sectors so 45 degrees is not W | S |

---

## 8. Machine-readable matrix

```json
{
  "audit": "82-hud-editor-parity-matrix",
  "date": "2026-12-18",
  "legend": {
    "FULL": "draw path, documented options, anchor/scale math and editor behaviour match Lunar",
    "PARTIAL": "path exists but options, render math or editor behaviour diverge",
    "MISSING": "no path or no behaviour"
  },
  "helper_elements": [
    {"id":"watermark","lunar_id":null,"java":{"draw":"FULL","options":"PARTIAL","anchor_scale":"PARTIAL","editor":"PARTIAL"},"rust":{"draw":"FULL","options":"PARTIAL","anchor_scale":"PARTIAL","editor":"PARTIAL"},"content":"FULL","status":"PARTIAL","evidence":["OjbsHelper.java:2439-2441","hud.rs:465-498"],"notes":"no Lunar twin; judged against Lunar chrome rules"},
    {"id":"clock","lunar_id":"CLOCK","java":{"draw":"FULL","options":"PARTIAL","anchor_scale":"PARTIAL","editor":"PARTIAL"},"rust":{"draw":"FULL","options":"PARTIAL","anchor_scale":"PARTIAL","editor":"PARTIAL"},"content":"FULL","status":"PARTIAL","evidence":["OjbsHelper.java:2442-2444","hud.rs:500-518","modules.rs:184-196"],"notes":"use24h only; Lunar militaryTime/showAmPm"},
    {"id":"cps","lunar_id":"CPS","java":{"draw":"FULL","options":"PARTIAL","anchor_scale":"PARTIAL","editor":"PARTIAL"},"rust":{"draw":"FULL","options":"PARTIAL","anchor_scale":"PARTIAL","editor":"PARTIAL"},"content":"PARTIAL","status":"PARTIAL","evidence":["OjbsHelper.java:2445-2452","hud.rs:520-564"],"notes":"no rightClick/reverseText/ignoreCancelled/lineColor; format differs"},
    {"id":"keystrokes","lunar_id":"KEYSTROKES","java":{"draw":"FULL","options":"PARTIAL","anchor_scale":"PARTIAL","editor":"PARTIAL"},"rust":{"draw":"FULL","options":"PARTIAL","anchor_scale":"PARTIAL","editor":"PARTIAL"},"content":"PARTIAL","status":"PARTIAL","evidence":["OjbsHelper.java:2268-2298","hud.rs:566-642"],"notes":"fixed layout; no compact/mouse tracker/per-key options"},
    {"id":"coordinates","lunar_id":"COORDINATES","java":{"draw":"FULL","options":"PARTIAL","anchor_scale":"PARTIAL","editor":"PARTIAL"},"rust":{"draw":"FULL","options":"PARTIAL","anchor_scale":"PARTIAL","editor":"PARTIAL"},"content":"PARTIAL","status":"PARTIAL","evidence":["OjbsHelper.java:2457-2466","hud.rs:685-695"],"notes":"XYZ only; no biome/chunks/decimals/directionAffect"},
    {"id":"direction","lunar_id":"DIRECTION_HUD","java":{"draw":"FULL","options":"PARTIAL","anchor_scale":"PARTIAL","editor":"PARTIAL"},"rust":{"draw":"FULL","options":"PARTIAL","anchor_scale":"PARTIAL","editor":"PARTIAL"},"content":"PARTIAL","status":"PARTIAL","evidence":["OjbsHelper.java:2467-2475","hud.rs:697-707"],"notes":"text yaw/pitch; Lunar is a 280 px compass strip"},
    {"id":"fps","lunar_id":"FPS","java":{"draw":"FULL","options":"PARTIAL","anchor_scale":"PARTIAL","editor":"PARTIAL"},"rust":{"draw":"FULL","options":"PARTIAL","anchor_scale":"PARTIAL","editor":"PARTIAL"},"content":"FULL","status":"PARTIAL","evidence":["OjbsHelper.java:2476-2478","hud.rs:709-718"],"notes":"text only; no showFPSText/reverseOrder; Rust order reversed"},
    {"id":"ping","lunar_id":"PING","java":{"draw":"FULL","options":"PARTIAL","anchor_scale":"PARTIAL","editor":"PARTIAL"},"rust":{"draw":"FULL","options":"PARTIAL","anchor_scale":"PARTIAL","editor":"PARTIAL"},"content":"PARTIAL","status":"PARTIAL","evidence":["OjbsHelper.java:2661-2673","hud.rs:720-733"],"notes":"no bars/tiers in Rust; Java lacks height modes, bracket colour, dynamic toggle"},
    {"id":"armor-status","lunar_id":"ARMORSTATUS","java":{"draw":"FULL","options":"PARTIAL","anchor_scale":"PARTIAL","editor":"PARTIAL"},"rust":{"draw":"FULL","options":"PARTIAL","anchor_scale":"PARTIAL","editor":"PARTIAL"},"content":"PARTIAL","status":"PARTIAL","evidence":["OjbsHelper.java:2613-2658","hud.rs:735-745"],"notes":"icons only; no protection/durability child or options"},
    {"id":"potion-effects","lunar_id":"POTION_EFFECTS","java":{"draw":"FULL","options":"PARTIAL","anchor_scale":"PARTIAL","editor":"PARTIAL"},"rust":{"draw":"FULL","options":"PARTIAL","anchor_scale":"PARTIAL","editor":"PARTIAL"},"content":"PARTIAL","status":"PARTIAL","evidence":["OjbsHelper.java:2702-2761","hud.rs:830-870"],"notes":"global mode only; no dummy entries, blink, icons or overrides"},
    {"id":"saturation","lunar_id":"SATURATION","java":{"draw":"FULL","options":"PARTIAL","anchor_scale":"PARTIAL","editor":"PARTIAL"},"rust":{"draw":"FULL","options":"PARTIAL","anchor_scale":"PARTIAL","editor":"PARTIAL"},"content":"FULL","status":"PARTIAL","evidence":["OjbsHelper.java:2500-2510","hud.rs:757-766"],"notes":"Lunar overlay/colour options absent"},
    {"id":"potion-counter","lunar_id":"POTION_COUNTER","java":{"draw":"FULL","options":"PARTIAL","anchor_scale":"PARTIAL","editor":"PARTIAL"},"rust":{"draw":"FULL","options":"PARTIAL","anchor_scale":"PARTIAL","editor":"PARTIAL"},"content":"FULL","status":"PARTIAL","evidence":["OjbsHelper.java:2511-2513","hud.rs:768-777"],"notes":"text panel, no 56x18 sizing"},
    {"id":"day-counter","lunar_id":"DAY_COUNTER","java":{"draw":"FULL","options":"PARTIAL","anchor_scale":"PARTIAL","editor":"PARTIAL"},"rust":{"draw":"FULL","options":"PARTIAL","anchor_scale":"PARTIAL","editor":"PARTIAL"},"content":"PARTIAL","status":"PARTIAL","evidence":["OjbsHelper.java:2514-2521","hud.rs:779-788"],"notes":"Rust max(1) hides day 0"},
    {"id":"server-address","lunar_id":"SERVER_ADDRESS","java":{"draw":"FULL","options":"PARTIAL","anchor_scale":"PARTIAL","editor":"PARTIAL"},"rust":{"draw":"FULL","options":"PARTIAL","anchor_scale":"PARTIAL","editor":"PARTIAL"},"content":"FULL","status":"PARTIAL","evidence":["OjbsHelper.java:2522-2526","hud.rs:790-799"],"notes":"no server icon"},
    {"id":"memory","lunar_id":"MEMORY","java":{"draw":"FULL","options":"PARTIAL","anchor_scale":"PARTIAL","editor":"PARTIAL"},"rust":{"draw":"FULL","options":"PARTIAL","anchor_scale":"PARTIAL","editor":"PARTIAL"},"content":"FULL","status":"PARTIAL","evidence":["OjbsHelper.java:2527-2533","hud.rs:801-811"],"notes":"no text colour option"},
    {"id":"playtime","lunar_id":"PLAYTIME","java":{"draw":"FULL","options":"PARTIAL","anchor_scale":"PARTIAL","editor":"PARTIAL"},"rust":{"draw":"FULL","options":"PARTIAL","anchor_scale":"PARTIAL","editor":"PARTIAL"},"content":"FULL","status":"PARTIAL","evidence":["OjbsHelper.java:2534-2536","hud.rs:813-828"],"notes":"session start is first draw, not world join"},
    {"id":"velocity","lunar_id":"MOMENTUM","java":{"draw":"FULL","options":"PARTIAL","anchor_scale":"PARTIAL","editor":"PARTIAL"},"rust":{"draw":"FULL","options":"PARTIAL","anchor_scale":"PARTIAL","editor":"PARTIAL"},"content":"FULL","status":"PARTIAL","evidence":["OjbsHelper.java:2537-2545","hud.rs:907-916"],"notes":"no useGroundSpeed/useAverageVelocity/averagingPeriod"},
    {"id":"reach","lunar_id":"REACH_DISPLAY","java":{"draw":"FULL","options":"PARTIAL","anchor_scale":"PARTIAL","editor":"PARTIAL"},"rust":{"draw":"FULL","options":"PARTIAL","anchor_scale":"PARTIAL","editor":"PARTIAL"},"content":"PARTIAL","status":"PARTIAL","evidence":["OjbsHelper.java:2820-2835","hud.rs:918-927"],"notes":"range hardcoded 4.5; no discard/hide options"},
    {"id":"scoreboard","lunar_id":"SCOREBOARD","java":{"draw":"FULL","options":"PARTIAL","anchor_scale":"PARTIAL","editor":"PARTIAL"},"rust":{"draw":"FULL","options":"PARTIAL","anchor_scale":"PARTIAL","editor":"PARTIAL"},"content":"PARTIAL","status":"PARTIAL","evidence":["OjbsHelper.java:2398-2428","hud.rs:1059-1086"],"notes":"no header/body colour options, synthetic objective, hidden toggle"},
    {"id":"staff_list","lunar_id":null,"java":{"draw":"FULL","options":"PARTIAL","anchor_scale":"PARTIAL","editor":"PARTIAL"},"rust":{"draw":"FULL","options":"PARTIAL","anchor_scale":"PARTIAL","editor":"PARTIAL"},"content":"FULL","status":"PARTIAL","evidence":["OjbsHelper.java:2837-2867","hud.rs:1088-1115"],"notes":"no Lunar twin"},
    {"id":"item_counter","lunar_id":"ITEM_COUNTER","java":{"draw":"FULL","options":"PARTIAL","anchor_scale":"PARTIAL","editor":"PARTIAL"},"rust":{"draw":"FULL","options":"PARTIAL","anchor_scale":"PARTIAL","editor":"PARTIAL"},"content":"FULL","status":"PARTIAL","evidence":["OjbsHelper.java:2557-2565","hud.rs:929-941"],"notes":"text only; no icon or counting options"},
    {"id":"xp_bar","lunar_id":null,"java":{"draw":"FULL","options":"PARTIAL","anchor_scale":"PARTIAL","editor":"PARTIAL"},"rust":{"draw":"FULL","options":"PARTIAL","anchor_scale":"PARTIAL","editor":"PARTIAL"},"content":"FULL","status":"PARTIAL","evidence":["OjbsHelper.java:2349-2364","hud.rs:1164-1174"],"notes":"no Lunar twin"},
    {"id":"food_bar","lunar_id":null,"java":{"draw":"FULL","options":"PARTIAL","anchor_scale":"PARTIAL","editor":"PARTIAL"},"rust":{"draw":"FULL","options":"PARTIAL","anchor_scale":"PARTIAL","editor":"PARTIAL"},"content":"FULL","status":"PARTIAL","evidence":["OjbsHelper.java:2367-2395","hud.rs:1176-1195"],"notes":"no Lunar twin"},
    {"id":"chat","lunar_id":"CHAT","java":{"draw":"PARTIAL","options":"PARTIAL","anchor_scale":"MISSING","editor":"PARTIAL"},"rust":{"draw":"MISSING","options":"MISSING","anchor_scale":"MISSING","editor":"MISSING"},"content":"PARTIAL","status":"PARTIAL","evidence":["OjbsHelper.java:6570","modules.rs:500"],"notes":"separate overlay, not a HUD element; editor box is inert"}
  ],
  "editor_behaviours": [
    {"feature":"anchors","lunar":"10","java":"PARTIAL","rust":"PARTIAL","evidence":["OjbsScreen.java:217-223","hud.rs:250-348"],"notes":"Java has 11 with a non-Lunar bottomCenter and shifted indices; Rust has the 10 in the model"},
    {"feature":"anchor_origin","lunar":"PAD 2, reach 30","java":"FULL","rust":"PARTIAL","evidence":["OjbsHelper.java:1712-1737","hud.rs:381-402"],"notes":"Rust correct at scale 1 only"},
    {"feature":"scale_pivot","lunar":"origin - edgeRate*scale","java":"MISSING","rust":"MISSING","evidence":["OjbsHelper.java:1767-1781","hud_model.rs:308-334"],"notes":"exposed but no handle uses it"},
    {"feature":"drag","lunar":"yes, group","java":"FULL","rust":"FULL","evidence":["OjbsScreen.java:5091-5132","editor.rs:446-511"]},
    {"feature":"drag_threshold","lunar":"3","java":"FULL","rust":"FULL","evidence":["OjbsScreen.java:5092-5098","editor.rs:461-467"]},
    {"feature":"snap_center","lunar":"5","java":"PARTIAL","rust":"MISSING","evidence":["OjbsScreen.java:5185-5190","editor.rs:470-488"],"notes":"Java only against anchor origins; Rust grid only"},
    {"feature":"snap_edge","lunar":"2","java":"MISSING","rust":"MISSING","evidence":["OjbsScreen.java:5171-5217"],"notes":"no element-to-element pass"},
    {"feature":"snap_guide_colour","lunar":"0xFFD93CFF","java":"PARTIAL","rust":"PARTIAL","evidence":["OjbsScreen.java:4896-4901","editor.rs:863-868"],"notes":"Java 0x80FF7799; Rust accent preview"},
    {"feature":"multi_select","lunar":"Ctrl toggle","java":"FULL","rust":"FULL","evidence":["OjbsScreen.java:4998-5023","editor.rs:392-404"]},
    {"feature":"marquee","lunar":"yes","java":"MISSING","rust":"FULL","evidence":["OjbsScreen.java:5045-5050","editor.rs:430-442"]},
    {"feature":"undo_redo","lunar":"50 grouped","java":"PARTIAL","rust":"PARTIAL","evidence":["OjbsScreen.java:5385-5428","editor.rs:20,80-108"],"notes":"Java burst grouping only; Rust 32"},
    {"feature":"profiles","lunar":"cap 8","java":"PARTIAL","rust":"MISSING","evidence":["OjbsScreen.java:5448-5527"],"notes":"Java in-memory only; export cap 832 chars"},
    {"feature":"reset","lunar":"RMB / double click 250 ms","java":"PARTIAL","rust":"PARTIAL","evidence":["OjbsScreen.java:5145-5165","editor.rs:599-609"],"notes":"Java RMB+R+detail; Rust R only; no double click"},
    {"feature":"search","lunar":"mod and option search","java":"PARTIAL","rust":"MISSING","evidence":["OjbsScreen.java:6257"],"notes":"option search disabled in HUD mode"},
    {"feature":"colour_picker","lunar":"HSV + hex + swatches","java":"PARTIAL","rust":"MISSING","evidence":["OjbsScreen.java:2180-2404"],"notes":"detail pane widget, not editor-specific"},
    {"feature":"keybind_capture","lunar":"multi-modifier chip","java":"PARTIAL","rust":"MISSING","evidence":["OjbsScreen.java:4518-4540"]},
    {"feature":"hide","lunar":"X handle, Ctrl+X","java":"FULL","rust":"PARTIAL","evidence":["OjbsScreen.java:5309-5321","editor.rs:610-616"],"notes":"Rust Delete disables, no hidden state"},
    {"feature":"scale_handle","lunar":"5x5 0xFF7FFFD4, 0.5 dead zone, 0.01","java":"MISSING","rust":"MISSING","evidence":["OjbsScreen.java:4853-4860","editor.rs:662-784"]},
    {"feature":"gear_x_handles","lunar":"8x8","java":"PARTIAL","rust":"MISSING","evidence":["OjbsScreen.java:4903-4909"],"notes":"dark fill, not Lunar colours"},
    {"feature":"grid","lunar":"n/a","java":"FULL","rust":"FULL","evidence":["OjbsScreen.java:4876-4883","editor.rs:815-837"]},
    {"feature":"clamp","lunar":"2 padding","java":"FULL","rust":"FULL","evidence":["OjbsScreen.java:5219-5232","editor.rs:204-216"]},
    {"feature":"z_cycle","lunar":"stack cycle","java":"MISSING","rust":"FULL","evidence":["editor.rs:562-570"]},
    {"feature":"double_click_reset","lunar":"250 ms","java":"MISSING","rust":"MISSING","evidence":["OjbsScreen.java:5145-5165"]},
    {"feature":"panelindex_renumber","lunar":"3-column dense","java":"MISSING","rust":"MISSING","evidence":["OjbsScreen.java:5431-5444"]},
    {"feature":"shortcuts_sheet","lunar":"n/a","java":"PARTIAL","rust":"FULL","evidence":["OjbsScreen.java:4914-4915","editor.rs:963-977"]}
  ],
  "oneclient_additions": [
    {"element":"TPS","status":"MISSING","evidence":["modules.rs:168-490"],"notes":"no tps module"},
    {"element":"Mouse Strokes","status":"MISSING","evidence":["modules.rs:168-490"],"notes":"no mouse-strokes module"},
    {"element":"Block Place Count","status":"MISSING","evidence":["modules.rs:168-490"],"notes":"no block-place-count module"},
    {"element":"Item Tracker","status":"MISSING","evidence":["modules.rs:532"],"notes":"inert catalog row only"},
    {"element":"Item Lore","status":"MISSING","evidence":["modules.rs:168-490"],"notes":"no item-lore module"},
    {"element":"In-Game Time","status":"MISSING","evidence":["modules.rs:168-490"],"notes":"no in-game-time module"},
    {"element":"Custom Text","status":"MISSING","evidence":["modules.rs:168-490"],"notes":"no custom-text module"},
    {"element":"C Counter","status":"MISSING","evidence":["modules.rs:168-490"],"notes":"no c-counter module"},
    {"element":"Entity Counter","status":"MISSING","evidence":["modules.rs:168-490"],"notes":"no entity-counter module"},
    {"element":"Inventory Grid","status":"MISSING","evidence":["modules.rs:168-490"],"notes":"no inventory-grid module"},
    {"element":"Player Preview","status":"MISSING","evidence":["modules.rs:168-490"],"notes":"no player-preview module"}
  ],
  "oneclient_hybrids": [
    {"element":"fps","options":"format tokens","status":"MISSING","evidence":["modules.rs:254-266"]},
    {"element":"ping","options":"format, showAverage","status":"MISSING","evidence":["modules.rs:268-280"]},
    {"element":"keystrokes","options":"fadeInMs, fadeOutMs, jumpPulse, showCps","status":"MISSING","evidence":["modules.rs:212-224"]},
    {"element":"armor-status","options":"extraInfo, textPosition, dynamicColor","status":"MISSING","evidence":["modules.rs:282-294"]},
    {"element":"item_counter","options":"countFormat, countShulkers, countEnderChest, hideWhenEmpty","status":"MISSING","evidence":["modules.rs:450-462"]},
    {"element":"combo","options":"discardTime, minCombo, noHitMessage","status":"MISSING","evidence":["modules.rs:503"]},
    {"element":"reach","options":"discardTimeMs, hideAfter","status":"MISSING","evidence":["modules.rs:408-420"]},
    {"element":"coordinates","options":"perAxisColors, showYawPitch","status":"MISSING","evidence":["modules.rs:226-238"]},
    {"element":"direction","options":"compassStrip, showBearing, showAxis","status":"MISSING","evidence":["modules.rs:240-252"]},
    {"element":"velocity","options":"useX/Y/Z, unit, smoothing","status":"MISSING","evidence":["modules.rs:394-406"]}
  ],
  "defects": [
    {"id":"D1","priority":"P0","area":"config bridge","evidence":["OjbsHelper.java:1390-1664"],"impact":"menu edits never reach the HUD","fix":"bridge ModuleConfig to the helper setters and drain the edit ring"},
    {"id":"D2","priority":"P0","area":"scale","evidence":["OjbsHelper.java:1860-1868"],"impact":"default divisor is inverted when hudGuiScale is unset","fix":"divide by mcScale"},
    {"id":"D3","priority":"P0","area":"editor anchors","evidence":["OjbsScreen.java:217-223","OjbsHelper.java:179-188"],"impact":"bottom anchors are shifted or rejected","fix":"10-entry Lunar table"},
    {"id":"D4","priority":"P0","area":"editor seed","evidence":["OjbsScreen.java:4755-4779"],"impact":"editor starts every element at top-right","fix":"seed from live config"},
    {"id":"D5","priority":"P0","area":"rust scale model","evidence":["hud.rs:381-412","hud.rs:451-463"],"impact":"elements drift from anchors when scaled","fix":"resolve in canvas/scale space and divide offsets"},
    {"id":"D6","priority":"P0","area":"editor visibility","evidence":["OjbsHelper.java:3367-3369","OjbsHelper.java:2487-2553"],"impact":"no live HUD under the editor; empty elements vanish","fix":"editor flag, forced visibility, dummy content"},
    {"id":"D7","priority":"P1","area":"rust chrome","evidence":["hud.rs:483-484","hud.rs:515-516","hud.rs:552-553"],"impact":"radius 5/6/7 instead of 4/0; border and rounded options unread","fix":"shared panel helper with roundedCorners and border"},
    {"id":"D8","priority":"P1","area":"rust text shadow","evidence":["hud.rs:210","hud.rs:682","hud.rs:1047"],"impact":"shadow missing on most elements","fix":"default true and pass to every text call"},
    {"id":"D9","priority":"P1","area":"rust baseline","evidence":["hud.rs:682","hud.rs:868","hud.rs:1148"],"impact":"text vertically centred instead of h/1.88","fix":"Lunar baseline helper"},
    {"id":"D10","priority":"P1","area":"java composite","evidence":["OjbsHelper.java:3071-3091"],"impact":"double alpha and wrong framebuffer restore","fix":"ONE, ONE_MINUS_SRC_ALPHA and save the real binding"},
    {"id":"D11","priority":"P1","area":"java occlusion","evidence":["OjbsHelper.java:2064-2066","OjbsHelper.java:2122-2182"],"impact":"clips use stale rects for up to 200 ms","fix":"invalidate on layout change"},
    {"id":"D12","priority":"P1","area":"ping","evidence":["OjbsHelper.java:2661-2673"],"impact":"fixed height, no inset, no bracket colour","fix":"height modes and 4 px inset"},
    {"id":"D13","priority":"P1","area":"keystrokes","evidence":["OjbsHelper.java:2268-2298","hud.rs:566-642"],"impact":"wrong key order and box size; no compact mode","fix":"Lunar solver"},
    {"id":"D14","priority":"P1","area":"scoreboard","evidence":["OjbsHelper.java:2398-2428"],"impact":"no header/body colour options or synthetic objective","fix":"options and objective source"},
    {"id":"D15","priority":"P1","area":"potion effects","evidence":["OjbsHelper.java:2702-2761"],"impact":"vanishes in editor; no blink or icons","fix":"dummy entries and per-effect options"},
    {"id":"D16","priority":"P1","area":"armour","evidence":["OjbsHelper.java:2613-2658"],"impact":"no protection/durability child or options","fix":"add child bars and options"},
    {"id":"D17","priority":"P1","area":"formats","evidence":["hud.rs:540-546","hud.rs:716"],"impact":"FPS and CPS strings differ from Lunar","fix":"match the Lunar formats"},
    {"id":"D18","priority":"P1","area":"java snap","evidence":["OjbsScreen.java:5171-5217"],"impact":"no element-edge snap; wrong guide colour","fix":"edge/centre snap and 0xFFD93CFF"},
    {"id":"D19","priority":"P1","area":"scale handle","evidence":["OjbsScreen.java:4853-4860","editor.rs:662-784"],"impact":"no direct scale drag","fix":"5x5 handle with pivot and clamp"},
    {"id":"D20","priority":"P1","area":"profile export","evidence":["OjbsScreen.java:248-249","OjbsScreen.java:5485-5496"],"impact":"layouts over 832 chars truncate on import","fix":"raise the cap or add a dedicated path"},
    {"id":"D21","priority":"P1","area":"profiles","evidence":["OjbsScreen.java:557-566"],"impact":"profiles are lost on restart; Rust editor has none","fix":"persist profiles"},
    {"id":"D22","priority":"P1","area":"undo","evidence":["editor.rs:20","OjbsScreen.java:5385-5400"],"impact":"Rust 32 deep; Java no stepId groups","fix":"50 and grouping"},
    {"id":"D23","priority":"P1","area":"draw order","evidence":["OjbsHelper.java:3593-3595","hud.rs:419-447"],"impact":"renderers stack the same config differently","fix":"one documented order"},
    {"id":"D24","priority":"P1","area":"chat box","evidence":["OjbsHelper.java:6570","modules.rs:500"],"impact":"editor chat box is inert","fix":"make chat an element or drive the overlay"},
    {"id":"D25","priority":"P1","area":"reach","evidence":["OjbsHelper.java:2820-2835"],"impact":"hardcoded 4.5 range","fix":"read attack range"},
    {"id":"D26","priority":"P2","area":"day counter","evidence":["hud.rs:779-788"],"impact":"day 0 shows as 1","fix":"drop max(1)"},
    {"id":"D27","priority":"P2","area":"coordinates","evidence":["hud.rs:651-660","OjbsHelper.java:2462-2464"],"impact":"no decimals, biome, chunks or direction","fix":"full Lunar line set"},
    {"id":"D28","priority":"P2","area":"rounded rect clamp","evidence":["OjbsHelper.java:3190-3226"],"impact":"corner shape differs when clipped","fix":"match Lunar conditional clamp"},
    {"id":"D29","priority":"P2","area":"ping colour","evidence":["OjbsHelper.java:2696-2700"],"impact":"colour cannot be pinned","fix":"dynamicPingColor option"},
    {"id":"D30","priority":"P2","area":"xp/food baseline","evidence":["OjbsHelper.java:2349-2395"],"impact":"label sits high","fix":"centre against the bar"},
    {"id":"D31","priority":"P2","area":"fbo retry","evidence":["OjbsHelper.java:3094-3158"],"impact":"one failure is permanent","fix":"reset hudFboFailed on context or size change"},
    {"id":"D32","priority":"P2","area":"defaults","evidence":["OjbsHelper.java:325-362","modules.rs:168-490"],"impact":"all 23 on by default; Lunar defaults most off","fix":"default core set only"},
    {"id":"D33","priority":"P2","area":"option setters","evidence":["OjbsHelper.java:245-255","OjbsHelper.java:1390-1664"],"impact":"alignment and colours cannot change","fix":"add setters"},
    {"id":"D34","priority":"P2","area":"option reads","evidence":["OjbsHelper.java:2439-2465"],"impact":"watermark text, clock 24h, coordinate labels ignored","fix":"read the options"},
    {"id":"D35","priority":"P2","area":"armour background","evidence":["OjbsHelper.java:2613-2615"],"impact":"background option ignored","fix":"gate the panel"},
    {"id":"D36","priority":"P2","area":"bottom-centre-left sign","evidence":["hud.rs:327-335","OjbsHelper.java:1674-1676"],"impact":"Rust and Java move dx in opposite directions","fix":"one convention"},
    {"id":"D37","priority":"P2","area":"editor capacity","evidence":["OjbsHelper.java:427"],"impact":"6 of 70 HUD rows cannot appear","fix":"raise MAX_MODS"},
    {"id":"D38","priority":"P3","area":"compass boundary","evidence":["hud.rs:645-648"],"impact":"45 degrees reads W","fix":"floor sectors"},
    {"id":"D39","priority":"P3","area":"panelIndex renumber","evidence":["OjbsScreen.java:5431-5444"],"impact":"indices stay sparse","fix":"dense renumber on save"},
    {"id":"D40","priority":"P3","area":"hideGUI","evidence":["OjbsHelper.java:3367"],"impact":"HUD draws with F1 hidden","fix":"add the hideGUI gate"}
  ]
}
```

---

## 9. Limits

- No game or build was run, so nothing here is a runtime observation. Every status is from code reading.
- The Java helper was reportedly being edited by another worker during this audit (`73` §0). Line numbers may drift; method names are the stable reference.
- The Lunar jar slice is incomplete (`56` §2). Elements marked "draw body not in jar slice" have verified ids and anchors only; their options may be richer than listed.
- "No caller in this repo" for the helper setters and the edit-ring drain is a statement about this checkout. A runtime reflection bridge outside the tree would not appear in the grep.
- The "round-2" notes were taken to be `56` §4.3 and `27` §5 because no round-2 document exists under `research/`.
