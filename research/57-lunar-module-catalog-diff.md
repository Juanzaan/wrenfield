# 57 - Lunar 2.23.41 module catalog vs the ojbs registry

Generated 2026-12-18 from the installed Lunar jar's class tree (`%TEMP%\lunar-re`, decompiled Apollo mod classes in `%TEMP%\swarm\modules\vf_all`) and `crates/ojbs-core/src/modules.rs`.

## Summary

- Lunar: **102 modules, 1553 options**.
- Option types: boolean 998, color 289, number 266.
- Registry: **23 rows** (23 implemented, 0 inert catalog rows).
- Matched module ids: **16**; Lunar modules missing from the registry: **86**; registry rows with no Lunar twin: **7**.

## Modules in Lunar missing from our registry

| Lunar id | Name | Options | Priority to add |
|---|---|---:|---|
| `2d-items` | 2D Items | 1 | P3 |
| `3d-skins` | 3D Skins | 16 | P2 |
| `action-bar` | Action Bar | 3 | P3 |
| `attack-indicator` | Attack Indicator | 32 | P1 |
| `audio-subtitles` | Audio Subtitles | 10 | P2 |
| `auto-text-actions` | Auto Text Actions | 1 | P3 |
| `auto-text-hotkey` | Auto Text Hot Key | 2 | P3 |
| `block-outline` | Block Outline | 20 | P2 |
| `bossbar` | Boss Bar | 8 | P3 |
| `chat` | Chat | 43 | P1 |
| `chunk-borders` | Chunk Borders | 11 | P2 |
| `color-saturation` | Color Saturation | 6 | P3 |
| `combo` | Combo Counter | 15 | P2 |
| `cooldowns` | Cooldowns | 6 | P3 |
| `crosshair` | Crosshair | 13 | P2 |
| `damage-tint` | Damage Tint | 6 | P3 |
| `direction-hud` | Direction HUD | 19 | P2 |
| `f3-display` | F3 Display | 9 | P3 |
| `fog` | Fog Customizer | 11 | P2 |
| `fov` | FOV Changer | 25 | P2 |
| `freelook` | Freelook | 5 | P3 |
| `glint-colorizer` | Glint Colorizer | 10 | P2 |
| `gui-scale` | GUI Scale | 3 | P3 |
| `height-limit` | Height Limit | 15 | P2 |
| `hit-color` | Hit Color | 3 | P3 |
| `hitbox` | Hitbox | 124 | P1 |
| `horse-stats` | Horse Stats | 5 | P3 |
| `hurt-cam` | Hurt Cam | 4 | P3 |
| `hypixel-bedwars` | Hypixel Bedwars | 10 | P2 |
| `hypixel-mod` | Hypixel Mods | 26 | P2 |
| `hypixel-stats` | Hypixel Stats | 1 | P3 |
| `inventory-mod` | Inventory | 4 | P3 |
| `item-customizer` | Item Customizer | 1 | P3 |
| `item-physics` | Item Physics | 2 | P3 |
| `item-tracker` | Item Tracker | 5 | P3 |
| `kill-sounds` | Kill Sounds | 1 | P3 |
| `knockback-trainer` | Knockback Trainer | 5 | P3 |
| `light-overlay` | Light Overlay | 14 | P2 |
| `lighting` | Lighting | 3 | P3 |
| `locator-bar` | Locator Bar | 24 | P2 |
| `markers` | Markers | 23 | P2 |
| `menu-blur` | Menu Blur | 8 | P3 |
| `minimap` | Minimap | 26 | P2 |
| `mob-size` | Mob Size | 5 | P3 |
| `momentum` | Momentum | 18 | P2 |
| `motion-blur` | Motion Blur | 3 | P3 |
| `mumble-link` | Mumble Link | 1 | P3 |
| `nametag` | Nametags | 10 | P2 |
| `neu` | Neu | 1 | P3 |
| `nick-hider` | Nick Hider | 9 | P3 |
| `one-seven-visuals` | 1.7 Visuals | 3 | P3 |
| `overlay-mod` | Overlay | 64 | P1 |
| `pack-display` | Pack Display | 26 | P2 |
| `pack-organizer` | Pack Organizer | 2 | P3 |
| `particle-changer` | Particle Changer | 16 | P2 |
| `pvp-info` | PvP Info | 2 | P3 |
| `quickplay` | Hypixel Quickplay | 1 | P3 |
| `radio` | Radio | 24 | P2 |
| `reach-display` | Reach Display | 19 | P2 |
| `replaymod` | ReplayMod | 17 | P2 |
| `rewind` | Rewind | 1 | P3 |
| `sba` | Sba | 90 | P1 |
| `screenshot` | Screenshot Uploader | 7 | P3 |
| `scrollable-tooltips` | Scrollable Tooltips | 8 | P3 |
| `shields` | Shields | 9 | P3 |
| `shiny-pots` | Shiny Pots | 4 | P3 |
| `shulker-preview` | Shulker Preview | 3 | P3 |
| `skyblock` | Hypixel Skyblock | 80 | P1 |
| `snaplook` | Snaplook | 3 | P3 |
| `sound-changer` | Better Sounds | 1 | P3 |
| `stopwatch` | Stopwatch | 16 | P2 |
| `tab` | Tab Editor | 27 | P2 |
| `team-view` | Team View | 5 | P3 |
| `tier-tagger` | Tier Tagger | 24 | P2 |
| `time-changer` | Time Changer | 6 | P3 |
| `titles` | Titles | 10 | P2 |
| `tnt-countdown` | TNT Countdown | 7 | P3 |
| `toggle-sneak` | Toggle Sneak/Sprint | 11 | P2 |
| `totem-counter` | Totem Counter | 10 | P2 |
| `uhc-overlay` | UHC Overlay | 6 | P3 |
| `view-angles` | View Angles | 29 | P2 |
| `waila` | WAILA | 24 | P2 |
| `waypoints` | Waypoints | 18 | P2 |
| `weather-changer` | Weather Changer | 8 | P3 |
| `worldedit-cui` | WorldEdit CUI | 4 | P3 |
| `zoom` | Zoom | 8 | P3 |

Priority is by option surface (P1 >= 30 options, P2 >= 10, P3 otherwise), because an inert row with no options renders nothing useful.

## Registry rows absent from Lunar

These are our own HUD modules or catalog rows whose id/name has no Lunar twin (our-only HUD ids are expected; the rest would be stale catalog rows):

| Registry id | Name | Implemented | Category |
|---|---|---|---|
| `direction` | Direction | yes | Hud |
| `food_bar` | Food Bar | yes | Hud |
| `reach` | Reach | yes | Hud |
| `staff_list` | Staff List | yes | Hud |
| `velocity` | Velocity | yes | Hud |
| `watermark` | Watermark | yes | Hud |
| `xp_bar` | XP Bar | yes | Hud |

## Per-module option gaps (modules present on both sides with registry options)

The registry stores options as untyped string pairs (`default_options: &[(&str, &str)]`, `crates/ojbs-core/src/modules.rs`), while Lunar ships typed options. `inferred` is the type the string value implies; `same` means it agrees with Lunar's declared type for that key.

| Lunar module | Lunar options | Ours | Matched keys | Type agreement | Lunar-only keys (first 8) |
|---|---:|---:|---|---|---|
| `armorstatus` | 31 | 1 | background | 1/1 | enabled, move-armor-individually, vanilla-mode, hotbar-anchor, rounded-corners, hide-empty-slots, item-name, item-count ... |
| `clock` | 17 | 1 | - | 0/0 | enabled, scale, military-time, show-am-pm, text-shadow, brackets, bracket-color, background ... |
| `coordinates` | 12 | 2 | background | 1/1 | enabled, scale, text-shadow, show-while-typing, border, border-thickness, decimal-coordinates, decimal-places ... |
| `day-counter` | 16 | 1 | background | 1/1 | enabled, scale, use-world-type, text-shadow, brackets, bracket-color, static-background-width, static-background-height ... |
| `fps` | 16 | 1 | background | 1/1 | enabled, scale, reverse-order, text-shadow, brackets, bracket-color, static-background-width, static-background-height ... |
| `item-counter` | 9 | 1 | background | 1/1 | enabled, scale, child-scale, item-counter-grouped, border, background-color, border-color, border-thickness |
| `memory` | 19 | 1 | background | 1/1 | enabled, scale, color-based-on-usage, low-mem-color, med-mem-color, high-mem-color, text-color, text-shadow ... |
| `ping` | 31 | 1 | background | 1/1 | enabled, update-interval-sec, average-samples, ping-spike-detection, medium-spike-threshold, medium-spike-color, large-spike-threshold, large-spike-color ... |
| `playtime` | 15 | 1 | background | 1/1 | enabled, scale, text-shadow, brackets, bracket-color, static-background-width, static-background-height, background-width ... |
| `potion-counter` | 15 | 1 | background | 1/1 | enabled, scale, text-shadow, brackets, bracket-color, static-background-width, static-background-height, background-width ... |
| `potion-effects` | 72 | 2 | background, textShadow | 2/2 | enabled, hide-ambient-duration, vanilla-group-effects, vanilla-mode-horizontal, vanilla-mode-tiles-per-line, vanilla-spacing, minimal-mode-horizontal, minimal-mode-tiles-per-line ... |
| `saturation` | 7 | 1 | - | 0/0 | enabled, show-saturation-overlay, show-held-item-hunger, show-held-item-saturation, show-appleskin-tooltip, use-inverse-color, saturation-color |
| `scoreboard` | 12 | 2 | textShadow | 1/1 | enabled, scale, numbers, hide-scoreboard, border-thickness, border, lock-to-vanilla-position, display-toggle-message ... |
| `server-address` | 16 | 1 | background | 1/1 | enabled, scale, server-icon, text-shadow, brackets, bracket-color, static-background-width, static-background-height ... |

Additionally **0 matched catalog rows are inert** (`lunar_mod(...)`): they declare the module name but zero options, so every Lunar option on them is a gap. Total Lunar options on inert matched rows: 0.

## Type-model gap (G-03 and the option spec)

- Lunar declares **289 colour options** across 60 modules (e.g. `armorstatus.background-color`, `armorstatus.border-color`, `armorstatus.name-text-color`, `armorstatus.highest-color`, `armorstatus.high-color`).
- Our option spec carries no colour type: the helper reads `key|type|value|default|min|max|label` and only knows `int`, `float`, `enum`; any other type string falls through to boolean (`java/ojbs-helper/src/OjbsScreen.java:2218-2226`). A colour option therefore loads and behaves as a boolean toggle - research/49 G-03, still open.
- `crates/ojbs-core/src/modules.rs` types option values only as strings (`default_options: &[(&'static str, &'static str)]`); min/max/type live on the Java side and are pushed per module, so a numeric option without a spec is a string the consumer must parse.
- Lunar numeric options: number 266; 266 carry an explicit min, 266 a max.

## Method + evidence

- Jar: Lunar 2.23.41 class tree extracted at `%TEMP%\lunar-re` (19,499 classes in `%TEMP%\lunar-re.jar` for the bundled libs; the Apollo mod classes live under `com/lunarclient/apollo/mods/impl`).
- Decompiled sources: `%TEMP%\swarm\modules\vf_all\Mod*.java` (102 files, Vineflower). Every option is a static `SimpleOption`/`NumberOption` field; the parser reads `.node(...)`, `.type(...)`, `.defaultValue(...)`, `.min(...)`, `.max(...)` and `.comment(...)`.
- Output: `research/data/lunar-modules-options.json` (102 modules, 1553 options; 29 options have no default because they are `@Deprecated` fields with no `defaultValue` call).
- Display names/descriptions: matched from the 2.22.35 reversal tree's `src/main/resources/lang/lunar/en_US.json` `features.<ID>.details` (jar has no lang resources), falling back to the Apollo docs catalog `research/apollo/mod-options-full.json`. Categories are not carried by either source, so they are omitted from the JSON.
- Registry side: parsed from `crates/ojbs-core/src/modules.rs` (23 implemented HUD rows + 83 inert catalog rows from the Apollo docs catalog, 106 total).
