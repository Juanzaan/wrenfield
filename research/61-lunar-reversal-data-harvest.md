# 61. Lunar Reversal data harvest

Source: `Lunar-Client-Reversal` (sparse checkout) 2.22.35-2637, decompiled/remapped readable source under `src/reference/java`, plus `src/main/resources`, `libs/lunar-assets`.

## 1. Module catalogue (`research/data/lunar-reversal-modules.json`)

- Top-level modules (classes extending `AbstractFeature` in `client/mod/{combat,hud,misc,movement,player,render}`): **176**
  - `combat`: 19
  - `hud`: 33
  - `misc`: 57
  - `movement`: 6
  - `player`: 6
  - `render`: 55
- Total parsed options: **1484**
- Schema: `{"source", "modules":[{"id","name","category","class","description","modCategories","relatedMods","options":[{"id","type","default","min","max","enumClass"}]}]}`
- `id` comes from `getId()` (e.g. `ATTACK_INDICATOR`); display `name`/`description` resolved from `lang/lunar/en_US.json` `features.<ID>.details`.
- `category` is the on-disk category directory; `modCategories` are Lunar's `ModCategory` values (new/hud/server/mechanic/dev/none).
- Option `type` is derived from `OptionFactory.methodN` number (see table below). Defaults/ranges extracted from the chained builder calls (`.method4`, `.method8`).

OptionFactory method -> type:

| method | type |
|---|---|
| method1 | double |
| method2 | float |
| method3 | long |
| method4 | int |
| method5 | short |
| method6 | byte |
| method7 | toggle |
| method8 | color |
| method9 | enum |
| method10 | enum (default) |
| method11 | triState |
| method12 | text |
| method13 | sound |
| method14 | button |
| method15 | label |
| method16 | autoTextHotkey |
| method17 | keybind |
| method18 | modifierKeybind |
| method19 | dynamicDropdown |
| method20 | multiNumber |
| method21 | multiNumber |
| method22 | multiNumber |
| method23 | dropdown |
| method24 | dropdown (default) |
| method25 | namedDropdown |
| method26 | namedDropdown (default) |
| method27 | multiSelect |
| method28 | itemSelect |
| method29 | list |
| method30 | list |
| method31 | list |
| method32 | list |
| method33 | set |
| method34 | set |
| method35 | set |
| method36 | map |
| method37 | map |
| method38 | map |
| method39 | unknown |
| method40 | simple |
| method41 | simple |
| method42 | simple |

Sample module entry:

```json
{
  "id": "ATTACK_INDICATOR",
  "name": "Attack Indicator",
  "category": "combat",
  "class": "AttackIndicator",
  "description": "Allows you to customize the crosshair attack indicator",
  "modCategories": [
    "new",
    "hud"
  ],
  "relatedMods": [
    "Crosshair"
  ],
  "options": [
    {
      "id": "attackIndicatorDisplayMode",
      "type": "enum",
      "default": "AttackIndicatorMode.VANILLA",
      "enumClass": "AttackIndicatorMode"
    },
    {
      "id": "horizontal",
      "type": "toggle",
      "default": "true)"
    },
    {
      "id": "renderIcon",
      "type": "toggle",
      "default": "true)"
    },
    {
      "id": "showInHudEditor",
      "type": "toggle",
      "default": "true)"
    },
    {
      "id": "alwaysShow",
      "type": "toggle",
      "default": "true)"
    },
    {
      "id": "attackIndicatorPlaySoundVanilla",
      "type": "toggle",
      "default": "false)"
    },
    {
      "id": "attackIndicatorPlaySoundCustom",
      "type": "toggle",
      "default": "false)"
    },
    {
      "id": "background",
      "type": "toggle",
      "default": "false)"
    },
    {
      "id": "backgroundColor",
      "type": "color",
      "default": "
```

## 2. Stock profiles (`research/data/lunar-reversal-profiles/`)

Copies of the three stock `mods.json` (HUD layout + enabled modules + per-module option overrides).

### Arena PvP (36 modules)

Active module ids: `ARMORSTATUS`, `BLOCK_OUTLINE`, `BOSSBAR`, `CLOCK`, `COMBO`, `COOLDOWNS`, `COORDINATES`, `CPS`, `CROSSHAIR`, `DIRECTION_HUD`, `FOV`, `FPS`, `FREELOOK`, `HYPIXEL_MOD`, `ITEM_PHYSICS`, `ITEM_TRACKER`, `KEYSTROKES`, `MEMORY`, `MOTION_BLUR`, `MUMBLE_LINK`, `ONE_SEVEN_VISUALS`, `PING`, `POTION_EFFECTS`, `REACH_DISPLAY`, `SCOREBOARD`, `SCREENSHOT`, `SCROLLABLE_TOOLTIPS`, `SERVER_ADDRESS`, `SHINY_POTS`, `STOPWATCH`, `TEAM_VIEW`, `TIME_CHANGER`, `TOGGLE_SNEAK`, `UHC_OVERLAY`, `WAYPOINTS`, `WORLDEDIT_CUI`

### Hypixel Skyblock (83 modules)

Active module ids: `2D_ITEMS`, `3D_SKINS`, `ARMORSTATUS`, `AUTO_TEXT_ACTIONS`, `AUTO_TEXT_HOTKEY`, `BLOCK_OUTLINE`, `BOSSBAR`, `CHAT`, `CHUNK_BORDERS`, `CLOCK`, `COLOR_SATURATION`, `COMBO`, `COOLDOWNS`, `COORDINATES`, `CPS`, `CROSSHAIR`, `DAMAGE_TINT`, `DAY_COUNTER`, `DIRECTION_HUD`, `FOG`, `FOV`, `FPS`, `FREELOOK`, `GLINT_COLORIZER`, `HITBOX`, `HIT_COLOR`, `HORSE_STATS`, `HURT_CAM`, `HYPIXEL_BEDWARS`, `HYPIXEL_MOD`, `INVENTORY_MOD`, `ITEM_COUNTER`, `ITEM_PHYSICS`, `ITEM_TRACKER`, `KEYSTROKES`, `KILL_SOUNDS`, `LIGHTING`, `MEMORY`, `MENU_BLUR`, `MINIMAP`, `MOMENTUM`, `MOTION_BLUR`, `MUMBLE_LINK`, `NAMETAG`, `NICK_HIDER`, `ONE_SEVEN_VISUALS`, `PACK_DISPLAY`, `PACK_ORGANIZER`, `PANORAMA_MAKER`, `PARTICLE_CHANGER`, `PING`, `PLAYTIME`, `POTION_EFFECTS`, `PVP_INFO`, `QUICKPLAY`, `RADIO`, `REACH_DISPLAY`, `SATURATION`, `SCOREBOARD`, `SCREENSHOT`, `SCROLLABLE_TOOLTIPS`, `SERVER_ADDRESS`, `SHINY_POTS`, `SHULKER_PREVIEW`, `SKYBLOCK`, `SNAPLOOK`, `SOUND_CHANGER`, `STOPWATCH`, `TAB`, `TEAM_VIEW`, `TIER_TAGGER`, `TIME_CHANGER`, `TITLES`, `TNT_COUNTDOWN`, `TOGGLE_SNEAK`, `TOTEM_COUNTER`, `UHC_OVERLAY`, `WAILA`, `WAYPOINTS`, `WEATHER_CHANGER`, `WORLDEDIT_CUI`, `ZOOM`, `version`

### UHC (36 modules)

Active module ids: `ARMORSTATUS`, `BLOCK_OUTLINE`, `BOSSBAR`, `CLOCK`, `COMBO`, `COOLDOWNS`, `COORDINATES`, `CPS`, `CROSSHAIR`, `DIRECTION_HUD`, `FOV`, `FPS`, `FREELOOK`, `HYPIXEL_MOD`, `ITEM_PHYSICS`, `ITEM_TRACKER`, `KEYSTROKES`, `MEMORY`, `MOTION_BLUR`, `MUMBLE_LINK`, `ONE_SEVEN_VISUALS`, `PING`, `POTION_EFFECTS`, `REACH_DISPLAY`, `SCOREBOARD`, `SCREENSHOT`, `SCROLLABLE_TOOLTIPS`, `SERVER_ADDRESS`, `SHINY_POTS`, `STOPWATCH`, `TEAM_VIEW`, `TIME_CHANGER`, `TOGGLE_SNEAK`, `UHC_OVERLAY`, `WAYPOINTS`, `WORLDEDIT_CUI`

Profile schema: top-level keys are module ids (uppercase). Each value may include `x`,`y`,`enabled`,`panelIndex`,`seen`,`position`,`options` (map option id -> value or `{value, chroma}`). HUD modules carry coordinates; non-HUD carry only `panelIndex`/`seen`/`options`.

## 3. Cosmetics (`research/data/lunar-reversal-cosmetics-summary.json`)

- Total entries: **5582** (reversal snapshot; local installed catalog has 5,866, reversal is subset by numeric id)
- Fields: id, name, resource, category, indexType, morph, morphDuration, geckolibCosmetic, special, animated, hideOnProfileExternal, colors, tags, releasedAt, scalable
- Category counts:
  - `auras`: 66
  - `backpack`: 159
  - `bandanna`: 449
  - `belts`: 40
  - `bodywear`: 101
  - `cloak`: 2660
  - `companion`: 31
  - `dragon_wings`: 415
  - `glasses`: 39
  - `hand`: 1
  - `hat`: 491
  - `mask`: 255
  - `neckwear`: 61
  - `pet`: 449
  - `shields`: 43
  - `shoes`: 97
  - `shovel`: 3
  - `suits`: 210
  - `sword`: 2
  - `wristwear`: 10
- indexType counts: 273 distinct values
- animated: {'false': 2136, 'true': 3446}
- special: 302, geckolib: 1342, scalable: 37, morph: 5
- id range: [1, 9712]
- Sample entry:
```json
{
  "id": 9557,
  "name": "Neon Aura",
  "resource": "lunar:cosmetics/models/gek/auras/neon_aura/neon_aura.gek.json",
  "category": "auras",
  "indexType": "NONE",
  "morph": "",
  "morphDuration": null,
  "geckolibCosmetic": true,
  "special": false,
  "animated": true,
  "hideOnProfileExternal": false,
  "colors": [
    "BLUE"
  ],
  "tags": [
    "AESTHETIC"
  ],
  "releasedAt": "2026-07-29T14:47:26.000Z",
  "scalable": false
}
```

## 4. Emotes (`research/data/lunar-reversal-emotes-summary.json`)

- Total emotes: **182**
- Mesh definitions: 54; props files: 12; actions files: 9
- Emotes with meshes: 39; with morph: 40; stopOnMove: 24
- Authors: {'McHorse': 179, 'LostHer': 1, 'Acacia': 2}
- Looping: {'true': 88, 'false': 94}
- id range: [7, 640]; duration range: [11, 1195]
- Sample emote:
```json
{
  "id": 7,
  "name": "fresh",
  "duration": 101,
  "looping": true,
  "author": "McHorse"
}
```

## 5. Lang/UI strings (`en_US.json`)

- Top-level keys: ['language', 'features', 'shared_info', 'main_menu', 'time', 'settings', 'gui', 'polling_rate', 'live_experience', 'rewind', 'messages', 'popups', 'safety', 'user', 'date']
- `features` entries: 381
- Schema: `features.<MODULE_ID>.details.{name, description}`. Other sections: `shared_info`, `main_menu`, `time`, `settings`, `gui`, `polling_rate`, `live_experience`, `rewind`, `messages`, `popups`, `safety`, `user`, `date`.
- Module display names come from `features.<ID>.details.name`; descriptions from `.description`.

## 6. Merge with local installed-jar catalogue (5,866 entries)

Local file: `C:\Users\jpzan\.lunarclient\textures\assets\lunar\cosmetics.json` (5,866 entries, snapshot 2026-12-17).

- Reversal snapshot contains 5,582 entries; all reversal ids are present in the local catalog (subset, 0 reversal-only).
- Local has 284 additional entries (ids up to 10022) not in reversal.
- **Merge rule: by numeric `id`, never by array position.** Array order is not stable across snapshots; ids are the identity key.
- Recommended merge: load local as base (newer), overlay reversal fields only where local missing a field; or union by id keeping local's newer metadata. Do not concatenate arrays.
- Emotes: reversal `emotes.json` has 182 entries; local emotes directory has models/textures; merge emotes by `id` as well.

## 7. Mapping stock profile / reversal ids to `crates/ojbs-core/src/modules.rs`

Our registry uses lowercase ids (`attackindicator`, `fps`, `cps`, ...); reversal/profiles use uppercase (`ATTACK_INDICATOR`, `FPS`, `CPS`). Mapping is case-fold to lowercase with category heuristic from `catalog_category`.

Examples:
- `ATTACK_INDICATOR` -> `attackindicator` (Hud)
- `FPS` -> `fps` (Hud)
- `CPS` -> `cps` (Hud)
- `COORDINATES` -> `coordinates` (Hud)
- `CROSSHAIR` -> `crosshair` (Hud)
- `COMBO` -> `combo` (Gameplay)
- `REACH_DISPLAY` -> `reachdisplay` (Hud)

Profile active ids map directly via lowercasing; option overrides in profile `options` map to our `default_options` entries by option id (camelCase preserved, e.g. `backgroundColor`, `rightClick`).

## 8. Files produced

- `research/data/lunar-reversal-modules.json`
- `research/data/lunar-reversal-profiles/Arena PvP-mods.json` (copy)
- `research/data/lunar-reversal-profiles/Hypixel Skyblock-mods.json` (copy)
- `research/data/lunar-reversal-profiles/UHC-mods.json` (copy)
- `research/data/lunar-reversal-cosmetics-summary.json`
- `research/data/lunar-reversal-emotes-summary.json`
- `research/61-lunar-reversal-data-harvest.md`
