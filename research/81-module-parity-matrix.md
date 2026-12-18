# 81 - Module parity matrix: Lunar Client vs Lunar One

Read-only audit. Sources: `research/data/lunar-reversal-modules.json` (176 modules, 1,484 options),
`research/data/lunar-modules-options.json` (installed jar, 102 modules, 1,553 options),
`research/apollo/mod-options-full.json` (99 mods, 1,312 options) and `research/apollo/mod-options-reversal.json`
(107 mods), `crates/ojbs-core/src/modules.rs` (`REGISTRY`, 121 rows), `crates/ojbs-core/src/mods_spec.rs`
(`OptionKind`), `research/57-lunar-module-catalog-diff.md`, `research/69-lunar-option-type-system.md`,
`research/46-lunar-gap-register.md`, `java/ojbs-helper/src/OjbsHelper.java` and `OjbsScreen.java`,
`crates/ojbs-agent/src/apollo_modules.rs` and `render_scene.rs`. Nothing was run; no repo file was modified.

Tags: **[LOCAL]** read from the artifact or repo in this session; **[INFERRED]** estimated from the dossier.

---

## 0. Summary

- Lunar's installed module surface is **102 modules / 1,553 options**; the Reversal harvest adds **176 modules /
  1,484 options**, of which the extra 74 are internal HUD elements, handlers, option rows and debug classes.
- Our registry declares **121 rows: 23 implemented HUD rows and 98 inert catalog rows**, plus **25 option pairs**.
- **99 of 102** Lunar modules have a registry row. The 3 without one are `sba` (90 options), `uhc-overlay` (6),
  `neu` (1) **[LOCAL]**.
- **16 of 102** Lunar modules have a HUD draw path (`hudDrawElementBody` in `OjbsHelper.java`); the other 83 rows
  are inert and the 3 above are absent. Add our 7 Lunar-less HUD modules and 23 rows draw.
- **0 of 102** Lunar modules are FULL: no module carries its whole option set. Every drawing module is PARTIAL.
- Option-level parity is the real gap: **334 of 1,553** Lunar options (21.5%) sit in a module that draws anything,
  and only **25** option pairs are declared in the registry at all.
- Every one of the 1,553 installed options is **representable** in the doc-69 option model (boolean, int/float,
  colour), but the Java bridge today drops all **266 numeric** options to boolean because their type string is
  `number`, not `int`/`float` **[LOCAL: `OjbsHelper.sanitizeOptionSpec`]**.

---

## 1. Status model

Per module, five facts are checked: **row** (`REGISTRY` entry), **draw** (HUD path in `OjbsHelper`), **options**
(catalog options surfaced), **editor** (HUD editor / option rows in `OjbsScreen`), **handler** (agent or helper
consumes the module's state).

| status | meaning |
|---|---|
| FULL | row + draw + every catalog option represented + handler |
| PARTIAL | at least a row and a draw path, options incomplete (counted per module) |
| ROW-ONLY | registry row exists, no draw path, no handler - inert |
| MISSING | no registry row |

`editor` is checked separately: `OjbsScreen` renders option rows generically and edits only the 23 helper HUD
entries; no catalog row has a HUD editor entry. `handler` for HUD rows is the helper draw path; the agent's
Apollo state (`apollo_modules.rs`: beams, borders, cooldowns, notifications, titles, team members, staff mods,
configurable) is not wired to any registry row.

Result **without** the all-options requirement (a module is "usable" when it draws and is editable):
**23 usable (23% of the registry, 16% of Lunar's 102), 98 ROW-ONLY, 3 MISSING, 0 FULL.**

---

## 2. Module matrix (Lunar's 102 installed modules)

Columns: Lunar options, registry row, HUD draw, status. Lunar id spelling kept.

| Lunar module | Options | Row | Draw | Status |
|---|---:|---|---|---|
| `2d-items` | 1 | yes | - | ROW-ONLY |
| `3d-skins` | 16 | yes | - | ROW-ONLY |
| `action-bar` | 3 | yes | - | ROW-ONLY |
| `armorstatus` | 31 | yes | yes | PARTIAL |
| `attack-indicator` | 32 | yes | - | ROW-ONLY |
| `audio-subtitles` | 10 | yes | - | ROW-ONLY |
| `auto-text-actions` | 1 | yes | - | ROW-ONLY |
| `auto-text-hotkey` | 2 | yes | - | ROW-ONLY |
| `block-outline` | 20 | yes | - | ROW-ONLY |
| `bossbar` | 8 | yes | - | ROW-ONLY |
| `chat` | 43 | yes | - | ROW-ONLY |
| `chunk-borders` | 11 | yes | - | ROW-ONLY |
| `clock` | 17 | yes | yes | PARTIAL |
| `color-saturation` | 6 | yes | - | ROW-ONLY |
| `combo` | 15 | yes | - | ROW-ONLY |
| `cooldowns` | 6 | yes | - | ROW-ONLY |
| `coordinates` | 12 | yes | yes | PARTIAL |
| `cps` | 20 | yes | yes | PARTIAL |
| `crosshair` | 13 | yes | - | ROW-ONLY |
| `damage-tint` | 6 | yes | - | ROW-ONLY |
| `day-counter` | 16 | yes | yes | PARTIAL |
| `direction-hud` | 19 | yes | - | ROW-ONLY |
| `f3-display` | 9 | yes | - | ROW-ONLY |
| `fog` | 11 | yes | - | ROW-ONLY |
| `fov` | 25 | yes | - | ROW-ONLY |
| `fps` | 16 | yes | yes | PARTIAL |
| `freelook` | 5 | yes | - | ROW-ONLY |
| `glint-colorizer` | 10 | yes | - | ROW-ONLY |
| `gui-scale` | 3 | yes | - | ROW-ONLY |
| `height-limit` | 15 | yes | - | ROW-ONLY |
| `hit-color` | 3 | yes | - | ROW-ONLY |
| `hitbox` | 124 | yes | - | ROW-ONLY |
| `horse-stats` | 5 | yes | - | ROW-ONLY |
| `hurt-cam` | 4 | yes | - | ROW-ONLY |
| `hypixel-bedwars` | 10 | yes | - | ROW-ONLY |
| `hypixel-mod` | 26 | yes | - | ROW-ONLY |
| `hypixel-stats` | 1 | yes | - | ROW-ONLY |
| `inventory-mod` | 4 | yes | - | ROW-ONLY |
| `item-counter` | 9 | yes | yes | PARTIAL |
| `item-customizer` | 1 | yes | - | ROW-ONLY |
| `item-physics` | 2 | yes | - | ROW-ONLY |
| `item-tracker` | 5 | yes | - | ROW-ONLY |
| `keystrokes` | 26 | yes | yes | PARTIAL |
| `kill-sounds` | 1 | yes | - | ROW-ONLY |
| `knockback-trainer` | 5 | yes | - | ROW-ONLY |
| `light-overlay` | 14 | yes | - | ROW-ONLY |
| `lighting` | 3 | yes | - | ROW-ONLY |
| `locator-bar` | 24 | yes | - | ROW-ONLY |
| `markers` | 23 | yes | - | ROW-ONLY |
| `memory` | 19 | yes | yes | PARTIAL |
| `menu-blur` | 8 | yes | - | ROW-ONLY |
| `minimap` | 26 | yes | - | ROW-ONLY |
| `mob-size` | 5 | yes | - | ROW-ONLY |
| `momentum` | 18 | yes | - | ROW-ONLY |
| `motion-blur` | 3 | yes | - | ROW-ONLY |
| `mumble-link` | 1 | yes | - | ROW-ONLY |
| `nametag` | 10 | yes | - | ROW-ONLY |
| `neu` | 1 | - | - | MISSING |
| `nick-hider` | 9 | yes | - | ROW-ONLY |
| `one-seven-visuals` | 3 | yes | - | ROW-ONLY |
| `overlay-mod` | 64 | yes | - | ROW-ONLY |
| `pack-display` | 26 | yes | - | ROW-ONLY |
| `pack-organizer` | 2 | yes | - | ROW-ONLY |
| `particle-changer` | 16 | yes | - | ROW-ONLY |
| `ping` | 31 | yes | yes | PARTIAL |
| `playtime` | 15 | yes | yes | PARTIAL |
| `potion-counter` | 15 | yes | yes | PARTIAL |
| `potion-effects` | 72 | yes | yes | PARTIAL |
| `pvp-info` | 2 | yes | - | ROW-ONLY |
| `quickplay` | 1 | yes | - | ROW-ONLY |
| `radio` | 24 | yes | - | ROW-ONLY |
| `reach-display` | 19 | yes | - | ROW-ONLY |
| `replaymod` | 17 | yes | - | ROW-ONLY |
| `rewind` | 1 | yes | - | ROW-ONLY |
| `saturation` | 7 | yes | yes | PARTIAL |
| `sba` | 90 | - | - | MISSING |
| `scoreboard` | 12 | yes | yes | PARTIAL |
| `screenshot` | 7 | yes | - | ROW-ONLY |
| `scrollable-tooltips` | 8 | yes | - | ROW-ONLY |
| `server-address` | 16 | yes | yes | PARTIAL |
| `shields` | 9 | yes | - | ROW-ONLY |
| `shiny-pots` | 4 | yes | - | ROW-ONLY |
| `shulker-preview` | 3 | yes | - | ROW-ONLY |
| `skyblock` | 80 | yes | - | ROW-ONLY |
| `snaplook` | 3 | yes | - | ROW-ONLY |
| `sound-changer` | 1 | yes | - | ROW-ONLY |
| `stopwatch` | 16 | yes | - | ROW-ONLY |
| `tab` | 27 | yes | - | ROW-ONLY |
| `team-view` | 5 | yes | - | ROW-ONLY |
| `tier-tagger` | 24 | yes | - | ROW-ONLY |
| `time-changer` | 6 | yes | - | ROW-ONLY |
| `titles` | 10 | yes | - | ROW-ONLY |
| `tnt-countdown` | 7 | yes | - | ROW-ONLY |
| `toggle-sneak` | 11 | yes | - | ROW-ONLY |
| `totem-counter` | 10 | yes | - | ROW-ONLY |
| `uhc-overlay` | 6 | - | - | MISSING |
| `view-angles` | 29 | yes | - | ROW-ONLY |
| `waila` | 24 | yes | - | ROW-ONLY |
| `waypoints` | 18 | yes | - | ROW-ONLY |
| `weather-changer` | 8 | yes | - | ROW-ONLY |
| `worldedit-cui` | 4 | yes | - | ROW-ONLY |
| `zoom` | 8 | yes | - | ROW-ONLY |

### 2.1 The 23 drawing rows

16 with a Lunar twin: `armorstatus`, `clock`, `coordinates`, `cps`, `day-counter`, `fps`, `item-counter`,
`keystrokes`, `memory`, `ping`, `playtime`, `potion-counter`, `potion-effects`, `saturation`, `scoreboard`,
`server-address`. 7 our-only HUD rows (no Lunar twin, per doc 57): `watermark`, `direction`, `velocity`, `reach`,
`staff_list`, `xp_bar`, `food_bar`.

All 16 twins are **PARTIAL on options**: 288 Lunar options across those 16 modules versus 17 registry option
pairs (doc 57's count on the 14 catalog rows), and `cps`/`keystrokes` carry 46 Lunar options with none of ours.

### 2.2 The wider union (176 ids)

The Reversal harvest's other 74 ids are internal classes, handlers, child HUD rows and debug mods. Of the 176-id
union, **98 are ROW-ONLY, 16 PARTIAL, 62 MISSING**; the 62 missing are 59 internal/debug children plus
`sba`, `uhc-overlay`, `neu`. `modules.rs` deliberately skips the internal classes (its
`REVERSAL_INTERNAL_CLASSES` list), so those are not parity gaps - the 3 player-facing ones are.

---

## 3. Totals by category

Lunar side: category from the Reversal harvest (`hud`, `combat`, `render`, `movement`, `player`, `misc`),
folded to Hud / Gameplay / Misc; the 10 installed ids absent from that harvest are classified from name and
description **[INFERRED]**. Ours: `Category` in the registry.

| category | Lunar modules | Lunar options | ours drawn | ours row-only | ours missing | parity (drawn / total) |
|---|---:|---:|---:|---:|---:|---:|
| Hud | 30 | 592 | 12 | 15 | 3 | 40.0% |
| Gameplay | 58 | 818 | 4 | 54 | 0 | 6.9% |
| Misc | 14 | 143 | 0 | 14 | 0 | 0% |
| **total** | **102** | **1,553** | **16** | **83** | **3** | **15.7%** |

Our registry: 23 implemented rows, all `Category::Hud`; 98 inert rows split 45 Hud / 53 Gameplay.

Parity read three ways:

- **Name coverage** - 99/102 modules registered = **97.1%**.
- **Module parity** - 16/102 draw = **15.7%**; 23/121 registry rows draw = **19.0%**.
- **Option parity** - 25 option pairs declared against 1,553 Lunar options = **1.6%**; 334/1,553 options
  (21.5%) live inside a module that draws anything.

---

## 4. Option type mapping (all 1,484 / 1,553 options)

Our model today: `OptionKind` in `mods_spec.rs` (Boolean, Integer, Float, String, Enum, Color, Keybind, List,
Unknown) plus the Java bridge whitelist `boolean|int|float|enum|color` (`sanitizeOptionSpec`). Doc 69 §4 proposes
the full Lunar model (28 semantic kinds). "Representable" below = has an `OptionKind` and a bridge widget.

### 4.1 Installed jar (1,553 options)

| Lunar Java type | Count | `OptionKind` | Bridge today | Doc-69 model |
|---|---:|---|---|---|
| Boolean | 998 | Boolean | yes | yes |
| Color | 289 | Color | yes (`TYPE_COLOR` exists in `OjbsScreen`) | yes (needs chroma children) |
| Float | 176 | Float | **no** - type string is `number`, falls to boolean | yes |
| Integer | 85 | Integer | **no** - same | yes |
| Double | 4 | Float | **no** - same | yes |
| Long | 1 | Integer | **no** - same | yes |
| **total** | **1,553** | | **1,287 (82.9%)** | **1,553 (100%)** |

Unrepresentable today by module: every module with numeric options - all **266** numbers. Largest: `hitbox`
(numerics among 124), `sba` (90), `potion-effects` (72), `overlay-mod` (64). One bridge change
(`number` -> `int`/`float` by `java_type`, or pass `number` through) closes all 266.

### 4.2 Reversal harvest (1,484 options)

| Reversal type | Count | Doc-69 kind | Bridge today |
|---|---:|---|---|
| toggle | 766 | Toggle | yes |
| color | 250 | Color | yes |
| float | 138 | Number(Float) | yes |
| enum | 92 | Enum | yes |
| int | 66 | Number(Int) | yes |
| modifierKeybind | 55 | ModifierKeybind | **no** |
| button | 46 | Button | **no** |
| text | 29 | Text | **no** |
| keybind | 16 | Keybind | **no** |
| multiSelect | 8 | MultiSelect | **no** |
| double | 7 | Number(Double) | yes |
| itemSelect | 4 | ItemSelect | **no** |
| dynamicDropdown | 2 | DynamicDropdown | **no** |
| dropdown / label / list / long / triState | 1 each | Dropdown / Label / List / Number(Long) / TriState | long yes, rest **no** |
| **total** | **1,484** | all covered | **1,320 (88.9%)** |

Unrepresentable today: 164 options - keybinds 71, buttons 46, text 29, multiSelect 8, itemSelect 4,
dynamicDropdown 2, dropdown 1, label 1, list 1, triState 1. By module, the heaviest are `hitbox` (40 colours +
numerics), `auto-text-hotkey` (keybind pairs), `crosshair` (style/draw buttons), `team-view`/`tab` (text and
multiSelect), and every module with a `modifierKeybind`.

---

## 5. Next 30 to finish (ranked by option surface)

Blocker = the one thing that must exist first; effort S (< 1 day), M (1-3), L (3+).
Rank follows the option count of Lunar modules that do not draw.

| # | module | opts | blocker | effort | first concrete step |
|---:|---|---:|---|---|---|
| 1 | `hitbox` | 124 | agent hook | L | world-space F3+B box pass; colour options after the entity hook |
| 2 | `sba` | 90 | option type | L | add the row first (it is MISSING), then colour + keybind widgets |
| 3 | `skyblock` | 80 | agent hook | L | Hypixel scoreboard/API state feed, then HUD rows |
| 4 | `overlay-mod` | 64 | helper draw | M | draw the overlay elements with the existing HUD primitives |
| 5 | `chat` | 43 | UI | L | chat tab strip + filter screen in `OjbsScreen` |
| 6 | `attack-indicator` | 32 | helper draw | M | crosshair indicator overlay + 5 colour options |
| 7 | `view-angles` | 29 | helper draw | S | one HUD element from yaw/pitch |
| 8 | `tab` | 27 | UI | M | tab-list editor screen |
| 9 | `pack-display` | 26 | helper draw | S | HUD text element (active pack name) |
| 10 | `minimap` | 26 | agent hook | L | offscreen map render target |
| 11 | `hypixel-mod` | 26 | agent hook | L | server integration per Hypixel game |
| 12 | `fov` | 25 | agent hook | M | FOV override hook |
| 13 | `waila` | 24 | agent hook | M | raycast + tooltip HUD |
| 14 | `tier-tagger` | 24 | agent hook | M | tier lookup + nametag suffix |
| 15 | `radio` | 24 | agent hook | M | audio stream playback |
| 16 | `locator-bar` | 24 | helper draw | S | player-direction row |
| 17 | `markers` | 23 | agent hook | L | world marker billboards |
| 18 | `block-outline` | 20 | agent hook | S | outline colour override in the render hook |
| 19 | `reach-display` | 19 | helper draw | S | HUD element from last attack distance |
| 20 | `direction-hud` | 19 | helper draw | S | HUD element from yaw |
| 21 | `waypoints` | 18 | UI | M | waypoint manager screen |
| 22 | `momentum` | 18 | helper draw | S | HUD element from motion |
| 23 | `replaymod` | 17 | agent hook | L | recording hook (defer; `rewind` covers the same gap) |
| 24 | `stopwatch` | 16 | helper draw | S | timer list HUD |
| 25 | `particle-changer` | 16 | agent hook | M | particle spawn hook |
| 26 | `3d-skins` | 16 | agent hook | M | model depth pass |
| 27 | `height-limit` | 15 | agent hook | S | world plane + HUD text |
| 28 | `combo` | 15 | helper draw | S | HUD element from hit timestamps |
| 29 | `light-overlay` | 14 | agent hook | M | block light scan pass |
| 30 | `crosshair` | 13 | helper draw | S | custom crosshair draw + style enum |

Grouped by blocker:

- **helper draw (11)**: `overlay-mod`, `attack-indicator`, `view-angles`, `pack-display`, `locator-bar`,
  `reach-display`, `direction-hud`, `momentum`, `stopwatch`, `combo`, `crosshair` - all reachable with the
  existing `hudDrawElementBody` primitives plus option specs.
- **agent hook (15)**: `hitbox`, `skyblock`, `minimap`, `hypixel-mod`, `fov`, `waila`, `tier-tagger`, `radio`,
  `markers`, `block-outline`, `replaymod`, `particle-changer`, `3d-skins`, `height-limit`, `light-overlay`.
- **UI (3)**: `chat`, `tab`, `waypoints`.
- **option type (1)**: `sba` (row first, then 90 options).

Two cross-cutting fixes raise parity more than any single module: the bridge `number` type (unblocks 266
options) and the colour picker already present in `OjbsScreen` (unblocks 289).

---

## 6. Machine-readable matrix

Fields: `lunar_id`, `status`, `lunar_options`, `hud_draw` (1/0), `registry_row` (1/0). The 102 installed modules.

```json
{
 "source": "research/81-module-parity-matrix.md",
 "lunar": {"installed_modules": 102, "installed_options": 1553, "reversal_modules": 176, "reversal_options": 1484},
 "ours": {"registry_rows": 121, "implemented": 23, "inert": 98, "registry_option_pairs": 25},
 "buckets": {
  "Gameplay": {"total": 58, "options": 818, "row_only": 54, "drawn": 4, "drawn_options": 125},
  "Hud": {"total": 30, "options": 592, "row_only": 15, "drawn": 12, "drawn_options": 209, "missing": 3},
  "Misc": {"total": 14, "options": 143, "row_only": 14}
 },
 "matrix_fields": ["lunar_id", "status", "lunar_options", "hud_draw", "registry_row"],
 "matrix": [
 ["2d-items","ROW-ONLY",1,0,1],
 ["3d-skins","ROW-ONLY",16,0,1],
 ["action-bar","ROW-ONLY",3,0,1],
 ["armorstatus","PARTIAL",31,1,1],
 ["attack-indicator","ROW-ONLY",32,0,1],
 ["audio-subtitles","ROW-ONLY",10,0,1],
 ["auto-text-actions","ROW-ONLY",1,0,1],
 ["auto-text-hotkey","ROW-ONLY",2,0,1],
 ["block-outline","ROW-ONLY",20,0,1],
 ["bossbar","ROW-ONLY",8,0,1],
 ["chat","ROW-ONLY",43,0,1],
 ["chunk-borders","ROW-ONLY",11,0,1],
 ["clock","PARTIAL",17,1,1],
 ["color-saturation","ROW-ONLY",6,0,1],
 ["combo","ROW-ONLY",15,0,1],
 ["cooldowns","ROW-ONLY",6,0,1],
 ["coordinates","PARTIAL",12,1,1],
 ["cps","PARTIAL",20,1,1],
 ["crosshair","ROW-ONLY",13,0,1],
 ["damage-tint","ROW-ONLY",6,0,1],
 ["day-counter","PARTIAL",16,1,1],
 ["direction-hud","ROW-ONLY",19,0,1],
 ["f3-display","ROW-ONLY",9,0,1],
 ["fog","ROW-ONLY",11,0,1],
 ["fov","ROW-ONLY",25,0,1],
 ["fps","PARTIAL",16,1,1],
 ["freelook","ROW-ONLY",5,0,1],
 ["glint-colorizer","ROW-ONLY",10,0,1],
 ["gui-scale","ROW-ONLY",3,0,1],
 ["height-limit","ROW-ONLY",15,0,1],
 ["hit-color","ROW-ONLY",3,0,1],
 ["hitbox","ROW-ONLY",124,0,1],
 ["horse-stats","ROW-ONLY",5,0,1],
 ["hurt-cam","ROW-ONLY",4,0,1],
 ["hypixel-bedwars","ROW-ONLY",10,0,1],
 ["hypixel-mod","ROW-ONLY",26,0,1],
 ["hypixel-stats","ROW-ONLY",1,0,1],
 ["inventory-mod","ROW-ONLY",4,0,1],
 ["item-counter","PARTIAL",9,1,1],
 ["item-customizer","ROW-ONLY",1,0,1],
 ["item-physics","ROW-ONLY",2,0,1],
 ["item-tracker","ROW-ONLY",5,0,1],
 ["keystrokes","PARTIAL",26,1,1],
 ["kill-sounds","ROW-ONLY",1,0,1],
 ["knockback-trainer","ROW-ONLY",5,0,1],
 ["light-overlay","ROW-ONLY",14,0,1],
 ["lighting","ROW-ONLY",3,0,1],
 ["locator-bar","ROW-ONLY",24,0,1],
 ["markers","ROW-ONLY",23,0,1],
 ["memory","PARTIAL",19,1,1],
 ["menu-blur","ROW-ONLY",8,0,1],
 ["minimap","ROW-ONLY",26,0,1],
 ["mob-size","ROW-ONLY",5,0,1],
 ["momentum","ROW-ONLY",18,0,1],
 ["motion-blur","ROW-ONLY",3,0,1],
 ["mumble-link","ROW-ONLY",1,0,1],
 ["nametag","ROW-ONLY",10,0,1],
 ["neu","MISSING",1,0,0],
 ["nick-hider","ROW-ONLY",9,0,1],
 ["one-seven-visuals","ROW-ONLY",3,0,1],
 ["overlay-mod","ROW-ONLY",64,0,1],
 ["pack-display","ROW-ONLY",26,0,1],
 ["pack-organizer","ROW-ONLY",2,0,1],
 ["particle-changer","ROW-ONLY",16,0,1],
 ["ping","PARTIAL",31,1,1],
 ["playtime","PARTIAL",15,1,1],
 ["potion-counter","PARTIAL",15,1,1],
 ["potion-effects","PARTIAL",72,1,1],
 ["pvp-info","ROW-ONLY",2,0,1],
 ["quickplay","ROW-ONLY",1,0,1],
 ["radio","ROW-ONLY",24,0,1],
 ["reach-display","ROW-ONLY",19,0,1],
 ["replaymod","ROW-ONLY",17,0,1],
 ["rewind","ROW-ONLY",1,0,1],
 ["saturation","PARTIAL",7,1,1],
 ["sba","MISSING",90,0,0],
 ["scoreboard","PARTIAL",12,1,1],
 ["screenshot","ROW-ONLY",7,0,1],
 ["scrollable-tooltips","ROW-ONLY",8,0,1],
 ["server-address","PARTIAL",16,1,1],
 ["shields","ROW-ONLY",9,0,1],
 ["shiny-pots","ROW-ONLY",4,0,1],
 ["shulker-preview","ROW-ONLY",3,0,1],
 ["skyblock","ROW-ONLY",80,0,1],
 ["snaplook","ROW-ONLY",3,0,1],
 ["sound-changer","ROW-ONLY",1,0,1],
 ["stopwatch","ROW-ONLY",16,0,1],
 ["tab","ROW-ONLY",27,0,1],
 ["team-view","ROW-ONLY",5,0,1],
 ["tier-tagger","ROW-ONLY",24,0,1],
 ["time-changer","ROW-ONLY",6,0,1],
 ["titles","ROW-ONLY",10,0,1],
 ["tnt-countdown","ROW-ONLY",7,0,1],
 ["toggle-sneak","ROW-ONLY",11,0,1],
 ["totem-counter","ROW-ONLY",10,0,1],
 ["uhc-overlay","MISSING",6,0,0],
 ["view-angles","ROW-ONLY",29,0,1],
 ["waila","ROW-ONLY",24,0,1],
 ["waypoints","ROW-ONLY",18,0,1],
 ["weather-changer","ROW-ONLY",8,0,1],
 ["worldedit-cui","ROW-ONLY",4,0,1],
 ["zoom","ROW-ONLY",8,0,1]
 ]
}
```

---

## 7. Notes and caveats

- `modules.rs` has **121 rows** today (23 + 98). Doc 57 still says 106 (23 + 83) and doc 46 says 46 - both predate
  the registry regeneration; this file is the current count **[LOCAL]**.
- `research/69` §0 says the bridge drops colour; the current `sanitizeOptionSpec` accepts `color` (and folds
  `colour`). The remaining bridge gap is the numeric `number` type, not colour **[LOCAL]**.
- No Lunar option is wired end to end: `default_options` in the registry holds 25 string pairs, and option specs
  are pushed per module at runtime, so a module's Lunar option set is only as complete as the Rust side that
  pushes it.
- The agent's Apollo module state (`apollo_modules.rs`) covers 8 display families and is not attached to any
  registry row; `render_scene.rs` draws cosmetics only, no module HUD. Both are why the handler column is
  helper-only.
- Category grouping for the 10 installed modules absent from the Reversal harvest is inferred; the totals move
  by at most 10 modules if a different split is chosen.
