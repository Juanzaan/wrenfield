# 117 - Lunar HUD defaults table

**Status:** shipped. Every value below is read from a local artifact; anything unreadable is `null` with a note, never a guess.
**Machine-readable twin:** `research/data/lunar-hud-defaults.json` (112 elements, 1213 option specs, three shipped profiles).
**Tags:** `[LOCAL]` = read from a local artifact (source tree, jar tree, lang file, profile JSON). `[INFERRED]` = derived by a named rule (package path, id matching); it is a classification, never a value.

## 1. What this is

One row per HUD-bearing class in the Lunar Client reversal source, with the exact constructor defaults Lunar ships: enabled state, anchor, `dx`/`dy`, scale, panel and border style, text shadow, chroma, text format and every option with its default/min/max.

It exists for one reason: `crates/ojbs-core/src/modules.rs` and `java/ojbs-helper/src/OjbsHelper.java` both hand-write HUD defaults today, and the helper's comment says its numbers mirror `modules.rs` while `modules.rs` mirrors nothing. That is a closed loop that cannot correct itself. This table is the outside reference that breaks the loop.

## 2. Sources and method

| Source | Path | What it gave | Tag |
|---|---|---|---|
| Lunar lang | `.../lang/lunar/en_US.json` | display names, `info` text variants | `[LOCAL]` |
| Reversal source | `%TEMP%\swarm\web\Lunar-Client-Reversal\src` | `HudElementBase`, `HudAnchor`, `TypedHudRenderer`, `HudRowLayout`, `ColorOption`, element constructors and option fields | `[LOCAL]` |
| Installed jar | `%TEMP%\lunar-re` | class inventory cross-check | `[LOCAL]` |
| Shipped profiles | `assets/profiles/{Arena PvP,Hypixel Skyblock,UHC}/mods.json` | per-element overrides | `[LOCAL]` |
| Existing repo data | `research/data/lunar-modules-options.json` | option names/defaults cross-check | `[LOCAL]` |

Method: every `.java` under the source tree was scanned for a `HudElementBase`/`TypedHudRenderer` construction with a literal anchor; the owning module id came from `getId()`, the directory, or both. Options were parsed from their field declarations (`OptionFactory.methodN("name")` plus the default/range calls on the same statement). The three shipped profile JSONs were then matched to the rows by exact id, module id, or suffix-stripped id `[INFERRED]`.

**Negative findings**

- `TypedHudRowLayout` does not exist in either artifact. The layout type is `HudRowLayout` (`HudRowLayout.java`), and typed rendering is `TypedHudRenderer`. Nothing was invented for the name. `[LOCAL]`
- There is no per-element rounded-corners flag in the HUD framework. `Armorstatus` alone declares a `roundedCorners` option (default `true`); the helper draws 4 px rounded panels as a constant. Every other row is `rounded: null`. `[LOCAL]`
- `HudSize.method1(a,b,c,d,e,f)` is `minHeight, height, maxHeight, minWidth, width, maxWidth` in that order (`HudSize.java:13-14,120-132,136-143`). `[LOCAL]`
- The profile copies already in `research/data/lunar-reversal-profiles/` are byte-identical to the shipped files (SHA256 verified for all three). `[LOCAL]`

## 3. Counts

| Metric | Value |
|---|---:|
| HUD elements / modules | 112 |
| Categories | 11 |
| Option specs (including inherited) | 1213 |
| Rows matched to a shipped profile | 32 |
| `enabled` default known: on | 20 |
| `enabled` default known: off | 81 |
| `enabled` default unknown | 11 |
| Anchor known / unknown | 111 / 1 |
| Scale default 1.0 | 112 |

Anchor distribution `[LOCAL]`: topLeft 31, middleLeft 29, topCenter 19, topRight 13, bottomRight 9, middleCenter 4, middleRight 2, bottomLeft 2, bottomCenterLeft 1, bottomCenterRight 1, unknown 1.

Category distribution `[INFERRED]` from the Java package: skyblock 51, hud 21, misc 14, combat 8, render 5, armorstatus 4, mod 3, keystrokes 2, movement 2, potioneffects 1, pvpinfo 1.

## 4. Framework defaults (all `[LOCAL]`)

| Fact | Value | Evidence |
|---|---|---|
| Screen-edge pad | 2.0 | `HudAnchor.PAD` |
| Bottom-centre reach | 30.0 | `HudAnchor.BOTTOM_CENTER_REACH` |
| Scale default | 1.0 | `HudElementBase.java:35` |
| Background default | on | `TypedHudRenderer.method17()` returns true |
| Border default | off | `TypedHudRenderer.java:240` |
| Border thickness | 0.5, range 0.5..3.0 | `TypedHudRenderer.java:258-263` |
| Text shadow default | on | `TypedHudRenderer.java:241-244` |
| Text colour default | -1 (white) | `TypedHudRenderer.java:245-248` |
| Bracket colour default | -1 | `TypedHudRenderer.java:249-251` |
| Panel colour default | 1862270976 (`0x6F000000`) | `TypedHudRenderer.java:252-254` |
| Border colour default | -1627389952 (`0x9F000000`) | `TypedHudRenderer.java:255-257` |
| Chroma default | off | `ColorOption.Data.field19` (no default call) |
| Chroma speed | 40, range 1..100 | `ColorOption.java:309-311` |
| Chroma type | `wave` (also `shift`) | `ColorOption.java:312-314`, `Gui2Extension.java:9-22` |

The anchor maths are not symmetric, and that is easy to get wrong: `bottomCenterLeft` is declared with RIGHT horizontal alignment and its origin is `W/2 - w + 30`, while `bottomCenterRight` is LEFT-aligned at `W/2 - 30`. The vertical origin is the same for both. `[LOCAL]` `HudAnchor.java:7-16,74-82`.

## 5. Per-category tables

`anchor` is Lunar's persisted id (`topLeft` ... `bottomRight`); `enabled` is the module's default; `profile overrides` lists the profiles that change at least one value for that row. Distances are raw Lunar offsets in GUI units, not inward-positive.

### hud (21)

| id | name | anchor | dx | dy | enabled | profile overrides |
|---|---|---|---:|---:|---|---|
| `ACTION_BAR` | Action Bar | bottomCenterRight | 0 | -61 | off | - |
| `AUDIO_SUBTITLES` | Audio Subtitles | bottomRight | 0 | 0 | off | - |
| `BOSSBAR` | Boss Bar | topCenter | 0 | 1 | on | arena-pvp, uhc |
| `CLOCK` | Clock | topRight | 0 | 0 | off | arena-pvp, hypixel-skyblock, uhc |
| `COORDINATES` | Coordinates | topLeft | 0 | 0 | on | arena-pvp, hypixel-skyblock, uhc |
| `CPS` | CPS | topLeft | 0 | 0 | off | arena-pvp, hypixel-skyblock, uhc |
| `DAY_COUNTER` | Day Counter | topCenter | 0 | 0 | off | - |
| `DIRECTION_HUD` | Direction HUD | topCenter | 0 | 0 | on | arena-pvp, hypixel-skyblock, uhc |
| `FPS` | FPS | topLeft | 0 | 0 | off | arena-pvp, hypixel-skyblock, uhc |
| `INVENTORY_HUD` | Inventory Hud | topLeft | 0 | 0 | off | - |
| `ITEM_COUNTER` | Item Counter | topLeft | 0 | 0 | off | - |
| `KEYSTROKES` | Key Strokes | topLeft | 0 | 0 | off | arena-pvp, hypixel-skyblock, uhc |
| `MEMORY` | Memory Usage | topRight | 0 | 0 | off | arena-pvp, hypixel-skyblock, uhc |
| `PACK_DISPLAY` | Pack Display | topRight | 0 | 0 | off | - |
| `PING_HUD` | Ping Hud | topLeft | 0 | 0 | on | arena-pvp, hypixel-skyblock, uhc |
| `PLAYTIME` | Playtime | topLeft | 0 | 0 | off | hypixel-skyblock |
| `SCOREBOARD` | Scoreboard | middleRight | 0 | 0 | on | arena-pvp, uhc |
| `SERVER_ADDRESS` | Server Address | topLeft | 0 | 0 | off | arena-pvp, hypixel-skyblock, uhc |
| `SHADER_PACK_DISPLAY` | Shader Pack Display | topRight | 0 | 0 | off | - |
| `WAILA` | WAILA | topLeft | 0 | 0 | off | - |
| `class:ItemCounterElement` | - | topCenter | 0 | 0 | - | - |

### skyblock (51)

| id | name | anchor | dx | dy | enabled | profile overrides |
|---|---|---|---:|---:|---|---|
| `DEBUG_TIMER_HUD` | Debug Timer HUD | middleLeft | 0 | 0 | off | - |
| `SKYBLOCK_ANGLE_HUD` | Angle HUD | bottomRight | 0 | 0 | off | - |
| `SKYBLOCK_ARROW_POISON_HUD` | Arrow Poison HUD | middleLeft | 0 | 0 | off | - |
| `SKYBLOCK_BLAZE_SLAYER` | Blaze Slayer Features | middleCenter | 0 | 0 | off | - |
| `SKYBLOCK_CAUGHT_CRITTERS_HUD` | Caught Critters | middleLeft | 0 | 0 | off | - |
| `SKYBLOCK_COMPOSTER_HUD` | Composter Display HUD | middleLeft | 0 | 0 | off | - |
| `SKYBLOCK_CROP_TRACKER_HUD` | Crop Drops HUD | topRight | 0 | 0 | off | - |
| `SKYBLOCK_CRYSTAL_HOLLOWS_MAP` | Crystal Hollows Map HUD | topLeft | 0 | 0 | off | - |
| `SKYBLOCK_DEATH_COUNTER_HUD` | Death Counter HUD | topCenter | 0 | 0 | off | - |
| `SKYBLOCK_DIANA_MOB_HUD` | Diana Mob HUD | topCenter | 0 | 0 | on | - |
| `SKYBLOCK_DRAGON_FEATURES` | Master 7 Dragon Features | middleLeft | 0 | 0 | off | - |
| `SKYBLOCK_DUNGEON_BLESSING_HUD` | Dungeon Blessing HUD | topCenter | 0 | 0 | off | - |
| `SKYBLOCK_DUNGEON_BREAKER` | Dungeonbreaker HUD | middleLeft | 0 | 0 | on | - |
| `SKYBLOCK_DUNGEON_MILESTONE_HUD` | Dungeon Milestone HUD | topCenter | 0 | 0 | off | - |
| `SKYBLOCK_DUNGEON_TIMER` | Split Timers | topLeft | 0 | 0 | off | - |
| `SKYBLOCK_ENDERMAN_SLAYER` | Voidgloom Slayer Features | middleLeft | 0 | 0 | off | - |
| `SKYBLOCK_FARMING_HUD` | Farming HUD | topLeft | 0 | 0 | off | - |
| `SKYBLOCK_FISHING_BAIT_HUD` | Fishing Bait HUD | topCenter | 0 | 0 | off | - |
| `SKYBLOCK_FISHING_INFO_HUD` | Fishing Info HUD | topCenter | 0 | 0 | off | - |
| `SKYBLOCK_FISHING_REEL_TIMER_HUD` | Reel Timer HUD | topCenter | 0 | 0 | off | - |
| `SKYBLOCK_FLOOR_FOUR` | Floor 4 Features | topCenter | 0 | 0 | off | - |
| `SKYBLOCK_GARDEN_PESTS` | Garden Pests | topLeft | 0 | 0 | off | - |
| `SKYBLOCK_GEMSTONE_PROFIT` | Gemstone Profit Hud | middleLeft | 0 | 0 | off | - |
| `SKYBLOCK_HARVEST_FEAST_TRACKER_HUD` | Harvest Feast HUD | topRight | 0 | 0 | off | - |
| `SKYBLOCK_HOPPITY_EGG_HUD` | Hoppity's Egg Hunt | topLeft | 0 | 0 | off | - |
| `SKYBLOCK_INVINCIBILITY_HUD` | Invincibility HUD | middleLeft | 0 | 0 | off | - |
| `SKYBLOCK_LIVID_SOLVER_HUD` | Correct Livid Solver | middleLeft | 0 | 0 | off | - |
| `SKYBLOCK_LOCK_MOUSE` | Lock Mouse Movement | bottomLeft | 0 | 0 | on | - |
| `SKYBLOCK_NETHER_BOSS_HUD` | Nether Boss Respawn HUD | middleLeft | 0 | 0 | off | - |
| `SKYBLOCK_POWDER_TRACKER_HUD` | Powder Tracker HUD | middleLeft | 0 | 0 | off | - |
| `SKYBLOCK_QUIVER_HUD` | Quiver HUD | middleLeft | 0 | 0 | off | - |
| `SKYBLOCK_RAFFLE_TASKS_HUD` | Raffle Tasks HUD | topLeft | 0 | 0 | on | - |
| `SKYBLOCK_REVIVE_HUD` | Revive HUD | topCenter | 0 | 0 | off | - |
| `SKYBLOCK_SCATHA_TRACKER_HUD` | Scatha Tracker Hud | middleLeft | 0 | 0 | off | - |
| `SKYBLOCK_SKELETON_HELMET_HUD` | Skeleton Helmet HUD | middleLeft | 0 | 0 | off | - |
| `SKYBLOCK_SKILL_GLOBE_HUD` | Skill Globe HUD | topLeft | 0 | 0 | off | - |
| `SKYBLOCK_SKILL_PROGRESS_BAR_HUD` | Skill Progress Bar | bottomLeft | 0 | 0 | off | - |
| `SKYBLOCK_SKILL_PROGRESS_HUD` | Skill Progress HUD | middleCenter | 0 | 0 | off | - |
| `SKYBLOCK_SKILL_XP_TRACKER_HUD` | Skill XP Tracker | middleLeft | 0 | 0 | off | - |
| `SKYBLOCK_SPEED_HUD` | Speed Stat HUD | middleLeft | 0 | 0 | on | - |
| `SKYBLOCK_SPIDER_DEN_RAIN_HUD` | Rain Tracker HUD | middleLeft | 0 | 0 | off | - |
| `SKYBLOCK_STORM_HUD` | Floor 7 Storm | middleLeft | 0 | 0 | off | - |
| `SKYBLOCK_TERMINAL_STATUS` | Terminal Status HUD | middleRight | 0 | 0 | off | - |
| `SKYBLOCK_TICK_TIMER_HUD` | Tick Timer HUD | middleLeft | 0 | 0 | off | - |
| `SKYBLOCK_TROPHY_FISH_EXCHANGE_RATE` | Trophy Exchange Rate | topCenter | 0 | 0 | off | - |
| `SKYBLOCK_VISITOR_HUD` | Garden Visitor HUD | middleLeft | 0 | 0 | on | - |
| `SKYBLOCK_VISITOR_SHOPPING_LIST_HUD` | Visitor Shopping List HUD | middleLeft | 0 | 0 | off | - |
| `SKYBLOCK_VISITOR_TRACKER_HUD` | Visitor Tracker HUD | topRight | 0 | 0 | off | - |
| `SKYBLOCK_WHISPER_TRACKER_HUD` | Whisper Tracker | middleLeft | 0 | 0 | off | - |
| `SKYBLOCK_WITHER_HEALTH_HUD` | Floor 7 Withers | topCenter | 0 | 0 | off | - |
| `class:SkyBlockTabWidgetHud` | - | middleLeft | 0 | 0 | on | - |

### misc (14)

| id | name | anchor | dx | dy | enabled | profile overrides |
|---|---|---|---:|---:|---|---|
| `COMPANION_DEBUG` | Companion Debug Mod | topLeft | 0 | 0 | off | - |
| `COSMETIC_DEBUG_MOD` | - | topLeft | 0 | 0 | off | - |
| `GECKOLIB_DEBUG_MOD` | Geckolib Debug Mod | topLeft | 0 | 0 | off | - |
| `HUD_DEBUG` | - | bottomRight | 0 | 0 | off | - |
| `HYPIXEL_BEDWARS_TEAM_DISPLAY_CHILD` | Team Display | topRight | 0 | 0 | on | - |
| `HYPIXEL_BEDWARS_TIMERS_CHILD_HUD` | Timers | topLeft | 0 | 0 | off | - |
| `HYPIXEL_BEDWARS_UPGRADE_DISPLAY_CHILD` | Upgrade Display | topLeft | 0 | 0 | on | - |
| `HYPIXEL_TPS` | TPS Hud | - | - | - | off | - |
| `ITEM_TRACKER` | Item Tracker | middleLeft | 0 | 0 | off | arena-pvp, hypixel-skyblock, uhc |
| `RADIO` | Radio | topLeft | 0 | 0 | on | hypixel-skyblock |
| `REPLAYMOD_RECORDING_INDICATOR_CHILD` | Recording Indicator | topLeft | 0 | 0 | on | - |
| `TICK_DEBUG` | Tick Debug | topLeft | 0 | 0 | off | - |
| `TURBO_GROUP_REBUILDS_CHILD_HUD_MOD` | - | middleLeft | 0 | 0 | off | - |
| `TURBO_RENDERING_DEBUG_MOD` | - | middleLeft | 0 | 0 | off | - |

### combat (8)

| id | name | anchor | dx | dy | enabled | profile overrides |
|---|---|---|---:|---:|---|---|
| `ATTACK_INDICATOR` | Attack Indicator | middleCenter | 0 | 0 | off | - |
| `COMBO` | Combo Counter | topRight | 0 | 0 | off | arena-pvp, hypixel-skyblock, uhc |
| `COOLDOWNS` | Cooldowns | bottomCenterLeft | 0 | 0 | on | arena-pvp, hypixel-skyblock, uhc |
| `KNOCKBACK_GROUND_GRAPH` | Ground Distance Graph | topLeft | 70 | 70 | off | - |
| `KNOCKBACK_STATS` | Knockback Stats | middleLeft | 70 | 110 | off | - |
| `POTION_COUNTER` | Potion Counter | topCenter | 0 | 62 | off | - |
| `REACH_DISPLAY` | Reach Display | topLeft | 0 | 0 | off | arena-pvp, hypixel-skyblock, uhc |
| `TOTEM_COUNTER_HUD_CHILD` | HUD | bottomRight | 0 | 0 | on | - |

### render (5)

| id | name | anchor | dx | dy | enabled | profile overrides |
|---|---|---|---:|---:|---|---|
| `ARMORSTATUS_PROTECTION_CHILD` | Protection | bottomRight | 0 | 0 | off | arena-pvp, hypixel-skyblock, uhc |
| `MINIMAP` | Minimap | topRight | 0 | 0 | off | - |
| `SATURATION_HUD_CHILD` | Saturation HUD | topRight | 0 | 0 | off | hypixel-skyblock |
| `TITLES` | Titles | middleCenter | 0 | 0 | on | - |
| `TOTEM_ANIMATION_OVERLAY_CHILD` | Custom Totem Animation | topCenter | 0 | 0 | off | - |

### armorstatus (4)

| id | name | anchor | dx | dy | enabled | profile overrides |
|---|---|---|---:|---:|---|---|
| `class:ArmorStatusElementHud` | - | bottomRight | 0 | 0 | - | - |
| `class:ArmorStatusHud` | - | bottomRight | 0 | 0 | - | - |
| `class:Nameplate` | - | bottomRight | 0 | 0 | - | - |
| `class:Nameplate5` | - | bottomRight | 0 | 0 | - | - |

### mod (3)

| id | name | anchor | dx | dy | enabled | profile overrides |
|---|---|---|---:|---:|---|---|
| `class:BettermapHud` | - | topLeft | 0 | 0 | - | - |
| `class:DungeonWaypointHudSettings` | - | topCenter | 0 | 30 | - | - |
| `class:Gui` | - | topCenter | 0 | 30 | - | - |

### keystrokes (2)

| id | name | anchor | dx | dy | enabled | profile overrides |
|---|---|---|---:|---:|---|---|
| `class:Framework7Extension2` | - | topLeft | 0 | 0 | - | - |
| `class:KeystrokeKey` | - | topLeft | 0 | 0 | - | - |

### movement (2)

| id | name | anchor | dx | dy | enabled | profile overrides |
|---|---|---|---:|---:|---|---|
| `MOMENTUM` | Momentum | topLeft | 0 | 0 | off | hypixel-skyblock |
| `TOGGLE_SNEAK_HUD_CHILD` | Toggle Sneak/Sprint HUD | topRight | 0 | 0 | on | arena-pvp, hypixel-skyblock, uhc |

### potioneffects (1)

| id | name | anchor | dx | dy | enabled | profile overrides |
|---|---|---|---:|---:|---|---|
| `class:Potioneffects4` | - | middleLeft | 0 | 0 | - | - |

### pvpinfo (1)

| id | name | anchor | dx | dy | enabled | profile overrides |
|---|---|---|---:|---:|---|---|
| `class:PvpInfoStatHud` | - | topRight | 0 | 0 | off | - |

## 6. Shipped profiles

A profile file is a sparse override set: a missing key means "keep the default". `panelIndex` and `seen` are editor bookkeeping, not layout.

| Profile | File | Rows covered | Rows with overrides |
|---|---|---:|---:|
| `arena-pvp` | `assets/profiles/Arena PvP/mods.json` | 17 | 17 |
| `hypixel-skyblock` | `assets/profiles/Hypixel Skyblock/mods.json` | 32 | 19 |
| `uhc` | `assets/profiles/UHC/mods.json` | 17 | 17 |

What the profiles actually change `[LOCAL]`:

- **FPS** - default is off at `topLeft` 0,0. Hypixel Skyblock turns it on, moves it to `topLeft` 7,7 and sets `background: false`. UHC turns it on at `topCenter` 2,1. Arena PvP leaves the default.
- **COORDINATES** - default is on at `topLeft` 0,0. All three profiles move it and two turn it off (Arena PvP 37,95 off, Skyblock 160,6 off, UHC -1,0 on).
- **Background chroma** - all three profiles write `backgroundColor.value = 1543767044` (`0x5C040404`) with `"chroma": true` on many elements (FPS, CPS, KEYSTROKES, SCOREBOARD, ...). The framework default is chroma off, so this is a profile-only change.
- **Nested child** - Skyblock's `PING` entry carries a nested `PING_HUD` object (`background: false`, x 7, y 19, `position: topLeft`). The table merges it into the `PING_HUD` row and keeps the raw object under `values`.
- **Anchor spellings** - Skyblock writes `"topLeft"`, UHC's FPS writes `"top_center"`. Lunar's own `HudAnchor.fromId` is exact and would not accept the underscored form; `hud_model::HudAnchor::from_lunar_name` is the loose parser that does. Values are stored verbatim.
- **x/y quirk** - `HudElementBase.method4()` saves `getX() * 2` / `getY() * 2`, but `load()` reads the values raw (`HudElementBase.java:171-173,201-203`). Profile x/y are recorded unnormalized on purpose.

## 7. Most surprising defaults

1. **FPS and CPS ship off.** So do MEMORY, CLOCK, KEYSTROKES, SERVER_ADDRESS, PLAY TIME and most Skyblock HUDs. Only 20 of 112 rows default to on (81 off, 11 unknown), including COORDINATES, PING, SCOREBOARD, DIRECTION_HUD, COOLDOWNS, BOSSBAR, TITLES and RADIO. `[LOCAL]`
2. **Most HUDs sit at 0,0.** Only seven rows have a non-zero default offset: BOSSBAR (0,1), POTION_COUNTER (0,62), ACTION_BAR (0,-61), KNOCKBACK_GROUND_GRAPH (70,70), KNOCKBACK_STATS (70,110) and two unnamed editor helpers at (0,30). `[LOCAL]`
3. **The scoreboard is the only `middleRight` default**, and it overrides two framework defaults: text shadow off and panel `0x50000000` instead of `0x6F000000`. `[LOCAL]`
4. **ACTION_BAR is bottom-centre-right at y -61** - it floats above the hotbar rather than sitting on an edge. `[LOCAL]`
5. **BOSSBAR defaults to y +1**, a one-unit nudge below the top-centre origin. `[LOCAL]`
6. **KEYSTROKES has text shadow off** while `TypedHudRenderer` defaults it on - it redeclares the option. `[LOCAL]`
7. **Scale is always 1.0.** No element overrides it; the editor range in the repo's own model is 0.25..5.0. `[LOCAL]` for 1.0, `[LOCAL]` repo for the range (`hud_model.rs:27-31`).
8. **Background on, border off** is the typed default, with a 0.5 px border available up to 3.0. The region is `0x6F000000` fill and `0x9F000000` border. `[LOCAL]`
9. **The two bottom-centre anchors are not mirrors.** `bottomCenterLeft` is right-aligned at `W/2 - w + 30`; `bottomCenterRight` is left-aligned at `W/2 - 30`. `[LOCAL]`
10. **Profiles disagree with each other more than with the defaults.** 17 of 17 covered rows in Arena PvP and UHC carry at least one override; in Skyblock 19 of 32 do. `[LOCAL]`

## 8. Driving `modules.rs` and `OjbsHelper.java` without drift

**Today:** 15 modules exist on both sides (Rust registry and this table), and **all 15 differ from Lunar** - 11 in `default_enabled`, 13 in anchor, 15 in offset. `[LOCAL]` from `modules.rs` vs this table:

| Rust id | Lunar row | modules.rs (enabled / anchor / dx,dy) | Lunar (enabled / anchor / dx,dy) | Differ |
|---|---|---|---|---|
| `fps` | `FPS` | true / TopRight / 14,14 | false / topLeft / 0,0 | enabled, anchor, dx, dy |
| `cps` | `CPS` | true / BottomLeft / 20,20 | false / topLeft / 0,0 | enabled, anchor, dx, dy |
| `keystrokes` | `KEYSTROKES` | true / BottomRight / 24,24 | false / topLeft / 0,0 | enabled, anchor, dx, dy |
| `ping` | `PING_HUD` | true / TopRight / 14,50 | true / topLeft / 0,0 | anchor, dx, dy |
| `scoreboard` | `SCOREBOARD` | true / TopRight / 14,194 | true / middleRight / 0,0 | anchor, dx, dy |
| `memory` | `MEMORY` | true / TopRight / 14,122 | false / topRight / 0,0 | enabled, dx, dy |

The helper repeats the same numbers by hand in its `hudApplyDefaults(...)` block, and its comment says they mirror `modules.rs`. Neither side cites a Lunar constructor. `[LOCAL]` `OjbsHelper.java:960-1030`.

**The rule that removes the drift:** one generated table, two consumers, one staleness check.

1. **Single source.** `research/data/lunar-hud-defaults.json` is checked in and treated as read-only input. A change to a Lunar-derived default is a change to this file first.
2. **Rust consumer.** Generate `LUNAR_HUD_DEFAULTS: &[(&str, HudAnchor, i32, i32, bool)]` from the JSON and use it to fill `ModuleDef.default_anchor/dx/dy/default_enabled`. Keep the hand-written `default_options` only for repo-specific extras.
3. **Java consumer.** Generate the `hudApplyDefaults(...)` block (and the style defaults) from the same JSON. The helper already has all ten anchors and the correct style constants (`HUD_PANEL_COLOR 0x6F000000`, `HUD_BORDER_COLOR 0x9F000000`, `HUD_BORDER_THICKNESS 0.5`, `HUD_CORNER_RADIUS 4`, `HUD_PAD 2`, `HUD_BOTTOM_CENTER_REACH 30`) - those match this table `[LOCAL]`; the geometry block is what drifts.
4. **One anchor type, ten values.** `modules.rs`'s five-value `Anchor` cannot represent `topCenter`, `middleLeft`, `middleRight`, `bottomCenterLeft` or `bottomCenterRight`. `hud_model::HudAnchor` already has all ten with Lunar's ids and a loose parser - `modules.rs` should use it and the five-value enum should be retired.
5. **Store Lunar's raw offsets.** Do not convert to inward-positive. `hud_model::resolve` already applies `origin + offset` exactly like Lunar; a sign conversion is a second implementation of the same maths and the place a `bottomCenterLeft` bug hides.
6. **Staleness test on both sides.** Rust: a unit test parses the JSON with `include_str!` and asserts every registry row matches. Java: a test reads the same JSON from the repo and asserts the generated arrays match. A stale generated file fails the build instead of silently rendering a HUD two pixels off.
7. **Header stamp.** Each generated file starts with the JSON's path and SHA256; the regeneration script is checked in beside it.

## 9. Coverage and gaps

- Elements whose constructor passes variables instead of float literals have `anchor/dx/dy = null`; one row (`HYPIXEL_TPS`) is in that state.
- Thirteen rows are unnamed components (`id` is `class:<SimpleName>`) with no `getId()` and no Lunar profile id; eleven rows have no `enabled` default at all.
- `scale` min/max are dynamic in `HudElementBase` (`HudSize`) and are `null` here; the repo's `hud_model` asserts 0.25..5.0.
- Enum option defaults are the Java constant (`VERTICAL`), not the serialized id (`vertical`).
- `ColorOption` defaults without an explicit default call are `null`; the consumer falls back to its type default.
- Profile keys with no element row are either non-HUD modules or HUDs whose geometry is computed; they remain in the JSON's top-level `profiles` object. The list is in `meta.profileKeysWithoutElementRow`.
- Duplicate decompiled classes with the same id are deduplicated; the kept/skipped pairs are in `meta.skippedDuplicates`.

## 10. Sources

- `%TEMP%\swarm\web\Lunar-Client-Reversal\src` - `HudElementBase`, `HudAnchor`, `HudPlacement`, `HudRowLayout`, `TypedHudRenderer`, `HudSize`, `ColorOption`, `HudComponentStyle`, element classes.
- `%TEMP%\lunar-re` - installed jar class tree (19,499 classes); no `TypedHudRowLayout`.
- `...\lang\lunar\en_US.json` - names and text variants.
- `...\assets\profiles\Arena PvP|Hypixel Skyblock|UHC\mods.json` - shipped profile overrides.
- `research/data/lunar-modules-options.json` - installed-jar option cross-check.
- `crates/ojbs-core/src/modules.rs`, `crates/ojbs-core/src/hud_model.rs`, `java/ojbs-helper/src/OjbsHelper.java` - consumers compared in section 8.
