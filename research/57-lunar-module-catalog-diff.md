# 57 - Lunar 2.23.41 module catalog vs the ojbs registry

Generated 2026-12-18 from the installed Lunar jar's class tree (`%TEMP%\lunar-re`, decompiled Apollo mod classes in `%TEMP%\swarm\modules\vf_all`) and `crates/ojbs-core/src/modules.rs`.

## Summary

- Lunar: **102 modules, 1553 options** (241 deprecated, 29 without a default).
- Option types (Java -> JSON): Boolean 998, Color 289, Float 176, Integer 85, Double 4, Long 1 -> boolean 998, color 289, number 266.
- Registry: **106 rows** (23 implemented, 83 inert catalog rows).
- Matched module ids: **99**; Lunar modules missing from the registry: **3**; registry rows with no Lunar twin: **7**.

## Modules in Lunar missing from our registry

| Lunar id | Name | Options | Priority to add | Why |
|---|---|---:|---|---|
| `sba` | Sba | 90 | P1 | largest unrepresented option surface |
| `uhc-overlay` | UHC Overlay | 6 | P3 | small HUD/gameplay mod |
| `neu` | Neu | 1 | P3 | single option |

Priority follows the option surface (P1 >= 30 options, P2 >= 10, P3 otherwise): an inert row with no options renders nothing useful, so the module with the most options buys the most coverage.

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

The registry stores options as untyped string pairs (`default_options: &[(&str, &str)]`, `crates/ojbs-core/src/modules.rs`), while Lunar ships typed options. `inferred` is the type the string value implies; type agreement compares it with Lunar's declared type for that key.

| Lunar module | Lunar options | Ours | Matched keys | Type agreement | Ours-only keys | Lunar-only keys (first 8) |
|---|---:|---:|---|---|---|---|
| `armorstatus` | 31 | 1 | background | 1/1 | - | enabled, move-armor-individually, vanilla-mode, hotbar-anchor, rounded-corners, hide-empty-slots, item-name, item-count ... |
| `clock` | 17 | 1 | - | 0/0 | use24h | enabled, scale, military-time, show-am-pm, text-shadow, brackets, bracket-color, background ... |
| `coordinates` | 12 | 2 | background | 1/1 | labels | enabled, scale, text-shadow, show-while-typing, border, border-thickness, decimal-coordinates, decimal-places ... |
| `day-counter` | 16 | 1 | background | 1/1 | - | enabled, scale, use-world-type, text-shadow, brackets, bracket-color, static-background-width, static-background-height ... |
| `fps` | 16 | 1 | background | 1/1 | - | enabled, scale, reverse-order, text-shadow, brackets, bracket-color, static-background-width, static-background-height ... |
| `item-counter` | 9 | 1 | background | 1/1 | - | enabled, scale, child-scale, item-counter-grouped, border, background-color, border-color, border-thickness |
| `memory` | 19 | 1 | background | 1/1 | - | enabled, scale, color-based-on-usage, low-mem-color, med-mem-color, high-mem-color, text-color, text-shadow ... |
| `ping` | 31 | 1 | background | 1/1 | - | enabled, update-interval-sec, average-samples, ping-spike-detection, medium-spike-threshold, medium-spike-color, large-spike-threshold, large-spike-color ... |
| `playtime` | 15 | 1 | background | 1/1 | - | enabled, scale, text-shadow, brackets, bracket-color, static-background-width, static-background-height, background-width ... |
| `potion-counter` | 15 | 1 | background | 1/1 | - | enabled, scale, text-shadow, brackets, bracket-color, static-background-width, static-background-height, background-width ... |
| `potion-effects` | 72 | 2 | background, textShadow | 2/2 | - | enabled, hide-ambient-duration, vanilla-group-effects, vanilla-mode-horizontal, vanilla-mode-tiles-per-line, vanilla-spacing, minimal-mode-horizontal, minimal-mode-tiles-per-line ... |
| `saturation` | 7 | 1 | - | 0/0 | background | enabled, show-saturation-overlay, show-held-item-hunger, show-held-item-saturation, show-appleskin-tooltip, use-inverse-color, saturation-color |
| `scoreboard` | 12 | 2 | textShadow | 1/1 | background | enabled, scale, numbers, hide-scoreboard, border-thickness, border, lock-to-vanilla-position, display-toggle-message ... |
| `server-address` | 16 | 1 | background | 1/1 | - | enabled, scale, server-icon, text-shadow, brackets, bracket-color, static-background-width, static-background-height ... |

Totals: the 14 modules above declare **17 registry options against 288 Lunar options**; 83 matched catalog rows are inert (`lunar_mod(...)`) and carry **1122 Lunar options** with none of ours; 2 implemented HUD rows (`cps`, `keystrokes`) have zero registry options against **46 Lunar options**.

Key-level mismatches worth naming: `clock` is ours `use24h` vs Lunar `military-time` (same behaviour, different key); `saturation` is ours `background` vs Lunar `saturation-color`/`show-saturation-overlay` (no shared key); camelCase keys (`textShadow`) only match after case/separator folding.

## Type-model gap (G-03 and the option spec)

- Lunar declares **289 colour options** across 60 modules (e.g. `armorstatus.background-color`, `armorstatus.border-color`, `armorstatus.name-text-color`, `armorstatus.highest-color`, `armorstatus.high-color`).
- Our option spec carries no colour type: the helper reads `key|type|value|default|min|max|label` (`OjbsHelper.getOptionSpec`, `java/ojbs-helper/src/OjbsHelper.java:337`) and only knows `int`, `float`, `enum`; any other type string falls through to boolean (`java/ojbs-helper/src/OjbsScreen.java:2224-2226`, parse starts at 2217). A colour option therefore loads and behaves as a boolean toggle - research/49 G-03, still open.
- `crates/ojbs-core/src/modules.rs` types option values only as strings (`default_options: &[(&'static str, &'static str)]`); min/max/type live on the Java side and are pushed per module, so a numeric option without a spec is a string the consumer must parse.
- Lunar numeric options: **266** (Integer 85, Float 176, Double 4, Long 1); 266 carry an explicit min and 266 a max - every one of them.
- The helper caps a module at `MAX_OPTION_SPECS = 256` (`java/ojbs-helper/src/OjbsHelper.java:223`); the largest Lunar module is `hitbox` with 124 options, so the cap does not truncate this catalog.

## Method + evidence

- Jar: Lunar 2.23.41 class tree extracted at `%TEMP%\lunar-re` (Apollo mod classes under `com/lunarclient/apollo/mods/impl`, the client's obfuscated packages beside them).
- Decompiled sources: `%TEMP%\swarm\modules\vf_all\Mod*.java` (102 files, Vineflower). Every option is a static `SimpleOption`/`NumberOption` field; the parser reads `.node(...)`, `.type(...)`, `.defaultValue(...)`, `.min(...)`, `.max(...)` and `.comment(...)`.
- Output: `research/data/lunar-modules-options.json` (102 modules, 1553 options; 29 options have no default because they are `@Deprecated` fields with no `defaultValue` call - `default: null` plus `deprecated: true`).
- Display names/descriptions: matched from the 2.22.35 reversal tree's `src/main/resources/lang/lunar/en_US.json` `features.<ID>.details` (the extracted 2.23.41 class tree carries no lang resources), falling back to the Apollo docs catalog `research/apollo/mod-options-full.json`. Categories are not carried by either source, so they are omitted from the JSON; `neu` and `sba` have no display-name evidence and are titled from their class names.
- Registry side: parsed from `crates/ojbs-core/src/modules.rs` (23 implemented HUD rows + 83 inert catalog rows from the Apollo docs catalog, 106 total).
