# 07 — Lunar Client Mod Option Spec

> Machine-readable companion: `research/apollo/mod-options-full.json` (99 mods, 1,312 options).
> Source: `LunarClient/Apollo` @ `6aea5f9`, `docs/developers/mods/*.mdx`, rendered at `https://lunarclient.dev/apollo/developers/mods/<slug>`.
> Extracted 2026-12-17. Supersedes the names-only appendix in `01-protocol-dossier.md` §7 for option detail.

## 1. Validation summary

| Check | Result |
|---|---|
| `.mdx` pages in Apollo `docs/developers/mods` | **99** |
| Mods in `mod-options-full.json` | **99** (slug set identical to the 99 pages and to `mod-options.docs.json`) |
| Options in `mod-options-full.json` | **1,312** |
| Diff vs `01-protocol-dossier.md` §7 count (99 pages / 1,312 keys) | **0** |
| Diff vs `mod-options.docs.json` (title, mod/option order, configKey, type, default) | **0** across 99 mods / 1,312 options |
| Mods with 0 options | **0** |
| Parse anomalies / duplicate config keys within a mod / duplicate constants across mods | **0 / 0 / 0** |
| Duplicate removal needed | none (the same key names repeat across mods by design, e.g. `enabled` x99; 899 distinct keys for 1,312 options) |
| Options with `min` + `max` | 240 across 66 mods (always paired; never min-only or max-only) |
| Options with a description | 263 of 1312 (20.0%); the other 1049 are `null` |
| Mods with `enabled` as first option | 99 / 99 |
| `enabled` default | `true`: 29 mods; `false`: 70 mods |
| JSON file size | 378,296 bytes |

**Type distribution (exact doc strings):**

| Type | Count | Share | Java suffix on default/min/max |
|---|---:|---:|---|
| `Boolean` | 805 | 61.4% | none (`true` / `false`) |
| `String` | 267 | 20.4% | none — every one is a hex color (see §3 item 2) |
| `Float` | 159 | 12.1% | `F` (e.g. `1.0F`, `0.5F`) |
| `Integer` | 76 | 5.8% | none |
| `Double` | 4 | 0.3% | `D` (e.g. `0.25D`, `30.0D`) |
| `Long` | 1 | 0.1% | `L` (e.g. `75L`) |

**Top mods by option count:** `hitbox` 120, `potioneffects` 70, `overlaymod` 62, `chat` 42, `armorstatus` 31, `attackindicator` 30, `viewangles` 29, `tab` 26, `minimap` 26, `keystrokes` 26, `hypixelmod` 26, `fov` 25, `waila` 24, `radio` 24; 10 mods have only `enabled`.

**Diff vs `research/apollo/mod-options.json` (Java source mirror, 102 classes / 1,553 options):**

| Category | Classes | Options | Detail |
|---|---:|---:|---|
| Documented mods, option key sets | 79 | 1,312 | every doc key exists in raw (0 docs-only keys); types match after Java `.class` suffix strip, except all 267 `String` docs options are `Color.class` in raw |
| Documented mods with extra source-only options | 20 | +144 | present in raw JSON, absent from the docs page |
| Undocumented raw classes | 3 | +97 | `ModNeu` (mod_id `neu`, 1), `ModSba` (`sba`, 90), `ModUhcOverlay` (`uhc-overlay`, 6) — no `.mdx` page |
| **Total raw** | **102** | **1,553** | 1,312 + 144 + 97 = 1,553 |

The docs pages are therefore a strict subset of the Java source option inventory: 1,312 documented vs 1,553 source paths. For 1:1 parity, the documented 1,312 are authoritative for the 99 pages; the 241 source-only paths should be verified against live Mod Status output before implementing.

Raw-only options in documented mods (20 mods):

| Mod | +Options | Examples (raw Java key) |
|---|---:|---|
| `skyblock` | 67 | `auto-copy-rare-drops`, `burrow-beam`, `burrow-estimate-beam`, `burrow-estimate-color`, `burrow-estimate-line` … |
| `stopwatch` | 15 | `background`, `background-color`, `background-height`, `background-width`, `border` … |
| `ping` | 14 | `background`, `background-color`, `background-height`, `background-width`, `border` … |
| `crosshair` | 11 | `color`, `crosshair-dot`, `crosshair-gap`, `crosshair-outline`, `crosshair-size` … |
| `particlechanger` | 6 | `affect-enchanted-weapons`, `blood-multiplier`, `entity-blood-particles`, `play-blood-sound`, `player-blood-particles` … |
| `tiertagger` | 6 | `mc-tiers-format`, `separate-nametag`, `show-gm-icons`, `show-region`, `show-retired` … |
| `hitbox` | 4 | `hitbox-mob-line-color`, `hitbox-mob-line-width`, `hitbox-mob-look-vector`, `hitbox-mob-show` |
| `packdisplay` | 3 | `background-width`, `static-background-height`, `static-background-width` |
| `attackindicator` | 2 | `attack-indicator-play-sound-custom`, `attack-indicator-play-sound-vanilla` |
| `damagetint` | 2 | `heartbeat-audio`, `heartbeat-audio-volume` |
| `knockbacktrainer` | 2 | `falling-hit-sound`, `falling-hit-sound-volume` |
| `overlaymod` | 2 | `held-item-scale`, `totem-scale` |
| `potioneffects` | 2 | `duration-color`, `minimal-mode` |
| `scrollabletooltips` | 2 | `text-shadow`, `wrap-text` |
| `chat` | 1 | `chat-ping-sound` |
| `directionhud` | 1 | `use-legacy-style` |
| `motionblur` | 1 | `old-blur` |
| `nametag` | 1 | `nametag-logo` |
| `tab` | 1 | `tab-logo` |
| `waypoints` | 1 | `add-from-chat` |

Other raw-vs-docs differences:
- All 267 `String` docs options map to raw `Color.class`; docs defaults are canonical hex strings, raw defaults are `new Color(r, g, b[, a])` (some truncated in the existing raw JSON). No non-color default differs.
- `waypoints`: docs `add-waypoints-from-chat` vs raw `ADD_FROM_CHAT` / `add-from-chat` (same option, renamed on the docs page); raw lacks nothing else there.
- Raw defaults missing (`null`) for many source-only options (e.g. `ping`, `crosshair`, `nametag-logo`, `waypoints.add-from-chat`); the docs never list those options, so there is no doc default to fall back on.

## 2. Schema & extraction rules

```json
{
  "source": "LunarClient/Apollo docs/developers/mods @ 6aea5f9",
  "extracted": "2026-12-17",
  "mods": {
    "<slug>": {
      "displayName": "Armor Status",
      "description": "Displays information about the armor you have equipped ...",
      "docsUrl": "https://lunarclient.dev/apollo/developers/mods/armorstatus",
      "classPrefix": "ModArmorstatus",
      "options": [
        { "constant": "ModArmorstatus.ENABLED", "configKey": "enabled",
          "type": "Boolean", "default": "true", "min": null, "max": null, "description": null }
      ]
    }
  }
}
```

- `slug` = `.mdx` filename without extension; mods are sorted alphabetically by slug; options keep page order.
- `displayName` = `# ` heading; `description` = paragraph between the heading and `## Integration` (`null` for `colorsaturation`, the only page without one).
- `docsUrl` = `https://lunarclient.dev/apollo/developers/mods/<slug>` (format confirmed in dossier §7.2 and rendered docs URLs).
- `classPrefix` = the `Mod*` class named in the page's integration snippet (`ModArmorstatus.ENABLED`, etc.); `constant` = `<classPrefix>.<CONSTANT>` from the `- __`CONST`__` bullet. Kept verbatim (e.g. `ModArmorstatus` has a lowercase `s`).
- Option fields: `configKey` from `Config Key:`, `type` from `Type:`, `default` from `Default:`, `min`/`max` from `Minimum:`/`Maximum:` (`null` when absent — docs always give both or neither), `description` from the indented bullet under the option (`null` when absent).
- Exact doc strings kept for `type`, `default`, `min`, `max` including Java suffixes (`F`, `D`, `L`) and hex colors; numbers are **strings**, not parsed numbers, to avoid losing precision/suffixes.
- Descriptions: leading markdown bullet `- ` stripped; continuation lines preserved verbatim and joined with `\n` (7 options); `§` formatting codes kept as-is. No HTML entities or HTML tags exist in prose outside code blocks, so nothing needed decoding.
- Pages contain no other tables or enum-value blocks: each page is exactly `# Title`, description, `## Integration` (one `java` code block), `## Available options` (flat bullet list). All 99 pages parsed with zero leftover lines.

## 3. Anomalies & documentation quirks

1. **`colorsaturation` has no description** (page jumps from `# Color Saturation` to `## Integration`). Stored as `"description": null`.
2. **`String` means "color" in these docs, with four non-standard defaults.** 263 of 267 String defaults are 8-digit `#AARRGGBB` (alpha first). Exceptions: `fog.render-distance-fog-color=#C0D8FF`, `fog.atmospheric-fog-color=#C0D0FF`, `fog.dimension-fog-color=#C0D0FF` (6-digit `#RRGGBB`, no alpha) and `menublur.blur-lunar-background=#0` (single digit; raw source is `new Color(0, 0, 0, 0)`, i.e. transparent black — treat docs `#0` as a doc typo).
3. **No enum type exists in the docs.** Types are only Boolean / Integer / Float / Double / Long / String(color). Mode/choice behaviour is expressed as booleans or bounded numbers (e.g. potion effect modes, F3 animation durations, `timechanger.time-changer-time 0..24000`).
4. **No keybind/keycode fields.** Hotkey behaviour is only boolean switches: `zoom.toggle-key-zoom`, `freelook.toggle-key-freelook`, `tab.toggle-key-tab`, `togglesneak.sneak-keybind-override`, `togglesneak.sprint-keybind-override`, `scrollabletooltips.vertical-keybind` (plus `autotexthotkey` mod options which only hold `enabled`, `notify-on-blocked-input`). Actual key codes are not part of mod config options.
5. **Config keys that look like typos must be used verbatim** (auto letter-splitting from Java constants): `bossbar`/`potioneffects`/`titles.use-minecraft-g-u-i-scale`; `fov.static-f-o-v`, `fov.speed-f-o-v`, `fov.speed-two-f-o-v`, `fov.slowness-f-o-v`, `fov.sprinting-f-o-v`; `cps.show-c-p-s-text`; `keystrokes.left-c-p-s`, `keystrokes.right-c-p-s`; `hypixelmod.auto-g-g`, `hypixelmod.anti-g-g`; `nickhider.hide-lobby-i-d`; `overlaymod.headless-l-lamas`; `replaymod.lunar-u-i`; `tab.hide-n-p-c`; `tab.hide-ping-if-over500`; `shields.ignore5-ticks`; `crosshair.show-in-f5`; `f3display.only-movers-in-f3`; `nametag.hide-nametags-in-f1`, `nametag.hide-nametag-f5-passengers`; `weatherchanger.lightning-radius-x-z`, `lightning-offset-y`; `timechanger.horizon-y-level`; `tiertagger.color-{h,m,l}-t{1..5}` (15 keys).
6. **Multi-line descriptions (7) preserved with `\n`:** `chat.chat-ping-exact-match`, `chat.hover-image-preview`, `chat.stop-profane-messages`, `lightoverlay.fast-updates`, `lightoverlay.culling`, `lightoverlay.show-light-value`, `minimap.minimap-save-as-picture-file`.
7. **Legacy color codes (`§`) in 3 descriptions:** `chat.stop-profane-messages` (`§a`/`§f`/`§4`), `lightoverlay.render-range-limit` (`§e`), `lightoverlay.fast-updates` (`§e`); retained verbatim. (One other description contains `&`: `attackindicator.consumables` = `Foods & Potions`.)
8. **Descriptions are sparse:** only 263 / 1,312 options have one (20.0%); 34 mods have no option descriptions at all. All 99 have a mod-level description except `colorsaturation`.
9. **Type outliers:** the only `Long` option is `keystrokes.key-fade-delay` (`75L`, `0L..500L`); the 4 `Double` options are `chat.min-image-size` (`0.0D`), `chat.max-image-size` (`30.0D`), `f3display.enter-animation-duration` (`0.25D`), `f3display.exit-animation-duration` (`0.05D`).
10. **Doc pages lag the Java source at the same commit** (see §1): 241 source option paths have no docs page, and `ModNeu` / `ModSba` (90 options) / `ModUhcOverlay` (6) are entirely undocumented. Not errors in this extraction — docs simply do not cover them.
11. **`classPrefix` vs slug:** class names are not derivable from slug by a rule (`Mod2dItems`, `Mod3dSkins`, `ModArmorstatus`, `ModAutoTextHotkey`, `ModOneSevenVisuals`, `ModReplaymod`, `ModWorldeditCui`, `ModPotionEffects`, `ModToggleSneak`). Use `classPrefix` / `constant` from the JSON as-is.

## 4. Full catalogue — 99 mods

`Enabled` = default of the `enabled` option. Notable options show `configKey=default`; full option detail (type, min/max, description, constant) is in `research/apollo/mod-options-full.json`.

| # | Slug | Display name | Options | Enabled | Notable options (default) |
|---:|---|---|---:|---|---|
| 1 | `2ditems` | 2D Items | 1 | `false` | `enabled`=false |
| 2 | `3dskins` | 3D Skins | 16 | `false` | `render-distance-lod`=14, `base-voxel-size`=1.15F, `enable-skulls`=true, `show-others`=true |
| 3 | `actionbar` | Action Bar | 3 | `false` | `scale`=1.0F, `lock-to-vanilla-position`=false |
| 4 | `armorstatus` | Armor Status | 31 | `true` | `low-durability-threshold`=10, `damage-overlay`=true, `hotbar-anchor`=true, `hide-unbreakable-durability`=true |
| 5 | `attackindicator` | Attack Indicator | 30 | `false` | `horizontal`=true, `always-show`=true, `swords`=true, `color-low`=#FFFF0000, `color-high`=#FF00FF00 |
| 6 | `audiosubtitles` | Audio Subtitles | 10 | `false` | `text-shadow`=false, `background-color`=#CC000000, `text-color`=#FFFFFFFF, `lock-to-vanilla-position`=false |
| 7 | `autotextactions` | Auto Text Actions | 1 | `false` | `enabled`=false |
| 8 | `autotexthotkey` | Auto Text Hot Key | 2 | `false` | `notify-on-blocked-input`=true |
| 9 | `blockoutline` | Block Outline | 20 | `false` | `block-outline`=true, `block-outline-width`=2.0F, `block-outline-accurate`=true, `block-overlay`=false, `block-outline-traversal`=false |
| 10 | `bossbar` | Boss Bar | 8 | `true` | `render-bar`=true, `render-boss-text`=true, `custom-boss-bar`=false, `bar-color`=#FFF249F2, `use-minecraft-g-u-i-scale`=true |
| 11 | `chat` | Chat | 42 | `true` | `unlimited-chat`=true, `stack-messages`=false, `chat-emoji`=true, `chat-heads`=false, `chat-timestamps`=false, `stop-profane-messages`=false |
| 12 | `chunkborders` | Chunk Borders | 11 | `false` | `grid`=true, `grid-size`=1.0F, `inner-corners`=true, `outer-corners`=true, `grid-color`=#FFFFFF00 |
| 13 | `clock` | Clock | 17 | `false` | `military-time`=false, `show-am-pm`=true |
| 14 | `colorsaturation` | Color Saturation | 6 | `false` | `color-saturation-hue`=0.0F, `color-saturation-saturation`=5.0F, `grayscale`=false |
| 15 | `combo` | Combo Counter | 15 | `false` | `brackets`=true, `background-width`=56, `background-height`=18 |
| 16 | `cooldowns` | Cooldowns | 6 | `true` | `cooldown-circle-start-color`=#99595959, `cooldown-circle-end-color`=#FFE5E5E5, `cooldown-edge-color`=#FF404040 |
| 17 | `coordinates` | Coordinates | 12 | `true` | `decimal-coordinates`=false, `decimal-places`=2, `move-children-individually`=false |
| 18 | `cps` | CPS | 20 | `false` | `right-click`=false, `show-c-p-s-text`=true, `ignore-cancelled-clicks`=false, `background-width`=56 |
| 19 | `crosshair` | Crosshair | 2 | `false` | `show-in-f5`=true |
| 20 | `damagetint` | Damage Tint | 4 | `false` | `vignette-color`=#FFFF0000, `vignette-intensity`=1.0F, `show-vignette-below`=100 |
| 21 | `daycounter` | Day Counter | 16 | `false` | `use-world-type`=false |
| 22 | `directionhud` | Direction HUD | 18 | `true` | `width`=280.0F, `bold-directions`=false, `show-marker`=true, `show-waypoints`=true, `show-external-markers`=true |
| 23 | `f3display` | F3 Display | 9 | `false` | `enter-animation-duration`=0.25D, `exit-animation-duration`=0.05D, `only-movers-in-f3`=true, `label-color`=#FFFFFFFF |
| 24 | `fog` | Fog Customizer | 11 | `false` | `water-fog-density`=1.0F, `render-distance-fog-density`=1.0F, `render-distance-fog-color-toggle`=false, `render-distance-fog-color`=#C0D8FF |
| 25 | `fov` | FOV Changer | 25 | `false` | `default-fov`=70, `smooth-fov`=true, `dynamic-bow`=true, `speed-f-o-v`=70, `flying-fov`=70 |
| 26 | `fps` | FPS | 16 | `false` | `reverse-order`=false, `background-width`=56, `background-height`=18 |
| 27 | `freelook` | Freelook | 5 | `true` | `invert-pitch`=false, `invert-yaw`=false, `toggle-key-freelook`=false, `smooth-camera`=true |
| 28 | `glintcolorizer` | Glint Colorizer | 10 | `false` | `show-glint`=true, `use-lunar-equation`=true, `item-glint-lunar-color`=#CC6419FF, `glint-color`=#FF8040CC |
| 29 | `guiscale` | GUI Scale | 3 | `false` | `hotbar-scale`=1.0F, `inventory-scale`=0 |
| 30 | `heightlimit` | Height Limit | 15 | `false` | `render-range`=4, `height-limit-overlay`=true, `auto-align`=true, `auto-color-distance`=true |
| 31 | `hitbox` | Hitbox | 120 | `false` | `max-distance`=64, `hitbox-player-show`=true, `hitbox-player-line-width`=1.0F, `hitbox-player-show-hittable-color`=false |
| 32 | `hitcolor` | Hit Color | 3 | `false` | `hit-armor-color`=#66990000, `should-color-armor`=true |
| 33 | `horsestats` | Horse Stats | 5 | `true` | `speed-color`=#FF2D68CF, `jump-color`=#FF12AF0D, `health-color`=#FFCF2D2D |
| 34 | `hurtcam` | Hurt Cam | 4 | `false` | `disable-hurt-cam`=false, `hurt-shaking-intensity`=1.0F, `old-camera-tilt`=false |
| 35 | `hypixelbedwars` | Hypixel Bedwars | 10 | `true` | `colored-beds`=true, `bw-hardcore-hearts`=true, `custom-trap-alert`=false, `alert-primary-color`=#FFFFFFFF |
| 36 | `hypixelmod` | Hypixel Mods | 26 | `true` | `remove-guild-on-tab`=true, `short-channel-names`=false, `auto-tip`=false, `level-head`=false, `hypixel-autocomplete`=true |
| 37 | `hypixelstats` | Hypixel Stats | 1 | `false` | `enabled`=false |
| 38 | `inventorymod` | Inventory | 4 | `false` | `dont-reset-cursor`=false, `reset-cursor-timeout`=0.3F, `cursor-reset-chest-screens-only`=true |
| 39 | `itemcounter` | Item Counter | 9 | `false` | `child-scale`=1.0F, `item-counter-grouped`=false, `background`=true, `border-thickness`=0.5F |
| 40 | `itemcustomizer` | Item Customizer | 1 | `false` | `enabled`=false |
| 41 | `itemphysics` | Item Physics | 2 | `false` | `rotation-speed`=0.5F |
| 42 | `itemtracker` | Item Tracker | 5 | `false` | `skyblock-only`=false, `popup-duration-sec`=5.0F |
| 43 | `keystrokes` | Key Strokes | 26 | `false` | `key-strokes-clicks`=true, `left-c-p-s`=false, `right-c-p-s`=false, `box-size`=18.0F, `key-fade-delay`=75L |
| 44 | `killsounds` | Kill Sounds | 1 | `false` | `enabled`=false |
| 45 | `knockbacktrainer` | Knockback Trainer | 3 | `false` | `target-ticks`=0, `window-ticks`=5 |
| 46 | `lighting` | Lighting | 3 | `true` | `full-bright`=true, `brightness-boost`=1.0F |
| 47 | `lightoverlay` | Light Overlay | 14 | `false` | `render-range-limit`=2, `fast-updates`=false, `culling`=true, `threshold`=15, `cross-thickness`=2.0F |
| 48 | `locatorbar` | Locator Bar | 24 | `false` | `use-player-heads`=true, `player-head-display-range`=100, `show-player-name`=false, `use-xp-bar`=false, `locator-bar-peek`=false |
| 49 | `markers` | Markers | 23 | `true` | `visible-duration`=20, `middle-click-remove`=true, `ding-volume-self`=0.5F, `apollo-teams`=true, `marker-color`=#BEAEE1FC |
| 50 | `memory` | Memory Usage | 19 | `false` | `color-based-on-usage`=false, `low-mem-color`=#FFFF0000, `high-mem-color`=#FF00FF00 |
| 51 | `menublur` | Menu Blur | 8 | `true` | `blur-strength`=4, `blur-lunar-toggle`=true, `blur-lunar-background`=#0, `blur-inventory-background`=#6F000000 |
| 52 | `minimap` | Minimap | 26 | `false` | `map-width`=8, `map-height`=8, `map-zoom`=1.0F, `rotate-with-player`=true, `show-coordinates`=true, `show-biome`=false |
| 53 | `mobsize` | Mob Size | 5 | `false` | `player-size`=1.0F, `other-player-size`=1.0F, `change-npc-size`=false |
| 54 | `momentum` | Momentum | 18 | `false` | `use-ground-speed`=false, `use-average-velocity`=false, `averaging-period`=8 |
| 55 | `motionblur` | Motion Blur | 2 | `false` | `value`=5 |
| 56 | `mumblelink` | Mumble Link | 1 | `false` | `enabled`=false |
| 57 | `nametag` | Nametags | 9 | `true` | `nametag-shadow`=false, `nametag`=true, `toggle-nametags`=true, `hide-nametags-in-f1`=false, `nametag-background-opacity`=1.0F, `own-nametag-color`=#FFFFFFFF |
| 58 | `nickhider` | Nick Hider | 9 | `false` | `hide-name`=true, `hide-real-name`=true, `hide-others-names`=false, `use-real-skin`=true |
| 59 | `onesevenvisuals` | 1.7 Visuals | 3 | `true` | `use-item-while-digging`=true, `always-swing`=true |
| 60 | `overlaymod` | Overlay | 62 | `false` | `fire-height`=1.0F, `clear-glass`=false, `ore-outlines`=false, `custom-gui-colors`=false, `headless-horses`=false, `self-only`=true |
| 61 | `packdisplay` | Pack Display | 23 | `false` | `pack-icon`=true, `pack-description`=false, `pack-extension`=false, `move-title-down`=true, `ignore-server-pack`=false |
| 62 | `packorganizer` | Pack Organizer | 2 | `true` | `show-incompatible`=true |
| 63 | `particlechanger` | Particle Changer | 10 | `false` | `always-enchant-strikes`=false, `hide-all-particles`=false, `particle-multiplier`=1.0F |
| 64 | `ping` | Ping | 17 | `false` | `update-interval-sec`=5, `average-samples`=3, `ping-spike-detection`=false, `dynamic-ping-color`=true, `ping-show-ms`=true |
| 65 | `playtime` | Playtime | 15 | `false` | `brackets`=true, `background-width`=80, `background-height`=18 |
| 66 | `potioncounter` | Potion Counter | 15 | `false` | `brackets`=true, `background-width`=56, `background-height`=18 |
| 67 | `potioneffects` | Potion Effects | 70 | `true` | `vanilla-group-effects`=true, `vanilla-mode-tiles-per-line`=10, `effect-name`=true, `effect-bars`=false, `potion-blink`=true, `blink-duration`=10, `exclude-perm`=false |
| 68 | `pvpinfo` | PvP Info | 2 | `false` | `reset-on-world-change`=false |
| 69 | `quickplay` | Hypixel Quickplay | 1 | `false` | `enabled`=false |
| 70 | `radio` | Radio | 24 | `true` | `volume`=50, `show-cover-art`=true, `show-progress`=true, `song-scroll-animation`=true |
| 71 | `reachdisplay` | Reach Display | 19 | `false` | `hide-zero`=false, `highlight-attackable-players`=false, `highlight-color`=#4D00FF00, `background-width`=65, `background-height`=18 |
| 72 | `replaymod` | ReplayMod | 17 | `false` | `indicator`=true, `auto-post-process`=true, `timeline-length`=1800, `auto-start-recording`=false |
| 73 | `rewind` | Rewind | 1 | `true` | `enabled`=true |
| 74 | `saturation` | Saturation | 7 | `true` | `show-saturation-overlay`=true, `show-held-item-hunger`=true, `use-inverse-color`=false, `saturation-color`=#FFFFC600 |
| 75 | `scoreboard` | Scoreboard | 12 | `true` | `numbers`=false, `hide-scoreboard`=false, `text-shadow`=false, `display-toggle-message`=true, `background-color`=#50000000, `header-color`=#50000000 |
| 76 | `screenshot` | Screenshot Uploader | 7 | `true` | `copy-automatically`=false, `upload-option`=true, `tweet-option`=true, `copy-option`=true, `world-details`=true |
| 77 | `scrollabletooltips` | Scrollable Tooltips | 6 | `false` | `start-at-top`=true, `vertical-keybind`=false, `tooltip-scale`=1.0F, `tooltip-free-scroll`=false |
| 78 | `serveraddress` | Server Address | 16 | `false` | `server-icon`=true |
| 79 | `shields` | Shields | 9 | `false` | `enable-shield-colors`=true, `shield-active-color`=#FF00FF00, `shield-inactive-color`=#FFFF0000, `ignore5-ticks`=true, `better-blocking`=true |
| 80 | `shinypots` | Shiny Pots | 4 | `false` | `colored-potions`=false, `render-glint-behind-potion`=false, `render-entire-slot`=false |
| 81 | `shulkerpreview` | Shulker Preview | 3 | `true` | `always-preview`=false, `colored-shulker-preview`=true |
| 82 | `skyblock` | Hypixel Skyblock | 13 | `false` | `skyblock-alert-scale`=1.0F, `middle-click-armor-fix`=true, `skyblock-hide-hearts`=false, `skyblock-hide-absorb`=false, `fix-lava-bobber`=false |
| 83 | `snaplook` | Snaplook | 3 | `false` | `smooth-camera`=true, `snaplook-toggle-mode`=false |
| 84 | `soundchanger` | Better Sounds | 1 | `false` | `enabled`=false |
| 85 | `stopwatch` | Stopwatch | 1 | `false` | `enabled`=false |
| 86 | `tab` | Tab Editor | 26 | `true` | `toggle-key-tab`=false, `disable-header`=false, `display-player-head`=true, `hide-n-p-c`=false, `ping-row`=false, `hide-ping-if-over500`=true |
| 87 | `teamview` | Team View | 5 | `true` | `apollo-teams`=true, `teamview-hypixel`=true, `hypixel-team-color`=#FF2BFF41, `hypixel-party-color`=#FFF6C634 |
| 88 | `tiertagger` | Tier Tagger | 18 | `false` | `switch-order`=false, `combine-separate-nametags`=false, `color-h-t1`=#FFFFCF4A |
| 89 | `timechanger` | Time Changer | 6 | `false` | `time-changer-time`=12000, `horizon-y-level`=63, `use-real-time`=false, `time-passage`=false, `speed`=1 |
| 90 | `titles` | Titles | 10 | `true` | `show-in-hud-editor`=false, `title-color`=#FFFF5555, `subtitle-color`=#FFFFFFFF, `keep-title-centered`=true, `use-minecraft-g-u-i-scale`=true |
| 91 | `tntcountdown` | TNT Countdown | 7 | `false` | `adjust-fuse-time`=0, `static-countdown-color`=false, `color`=#FF00FF00, `prefix-color`=#FFFFFFFF |
| 92 | `togglesneak` | Toggle Sneak/Sprint | 11 | `true` | `toggle-sprint`=true, `always-sprint`=false, `toggle-sneak`=false, `double-tap`=true, `fly-boost`=true, `fly-boost-amount`=4, `restrict-fly-boost`=true |
| 93 | `totemcounter` | Totem Counter | 10 | `false` | `show-for-self`=true, `show-tab-list`=true, `flip`=false, `count-color`=true, `show-nametag`=true, `prefix-color`=#FFFFFF55 |
| 94 | `viewangles` | View Angles | 29 | `false` | `decimal-places`=2, `show-yaw`=true, `show-pitch`=true, `optimal-pitch-indicator`=true, `ascend-target`=-40.0F, `descend-target`=40.0F, `show-speed`=false |
| 95 | `waila` | WAILA | 24 | `false` | `always-show`=false, `show-entities`=true, `show-block-coords`=true, `show-correct-tool`=true, `show-break-time`=false, `show-light-level`=false, `vertical-spacing`=3 |
| 96 | `waypoints` | Waypoints | 17 | `true` | `add-waypoints-from-chat`=true, `confirm-delete`=true, `death-waypoint`=true, `max-death-waypoints`=3, `waypoint-beams`=true, `waypoint-show-distance`=true |
| 97 | `weatherchanger` | Weather Changer | 8 | `false` | `rain-strength`=1.0F, `rain-color`=#FFFFFFFF, `thunder-storm`=false, `lightning-freq`=1.0F, `lightning-radius-x-z`=128.0F |
| 98 | `worldeditcui` | WorldEdit CUI | 4 | `false` | `position-one-color`=#FF0000FF, `position-two-color`=#FFFF0000, `outline-color`=#FF00FF00 |
| 99 | `zoom` | Zoom | 8 | `true` | `toggle-key-zoom`=false, `smooth-camera`=true, `smooth-zoom`=true, `variable-zoom`=false, `zoom-divisor`=4, `camera-sensitivity`=1.0F |

## 5. High-value mods for Week 2 HUD / mod-framework parity

### 5.1 Priority HUD, chat, camera and input mods

### `armorstatus` — Armor Status (31 options)

**Week 2 — core HUD widget.** 31 keys; defaults ON. Displays equipped armor + held item durability/name/count. All colors are `#AARRGGBB` (alpha first).

| Config Key | Type | Default | Min..Max | Doc description |
|---|---|---|---|---|
| `enabled` | Boolean | `true` | — | — |
| `move-armor-individually` | Boolean | `false` | — | — |
| `vanilla-mode` | Boolean | `false` | — | — |
| `hotbar-anchor` | Boolean | `true` | — | — |
| `rounded-corners` | Boolean | `true` | — | — |
| `hide-empty-slots` | Boolean | `false` | — | — |
| `item-name` | Boolean | `false` | — | — |
| `item-count` | Boolean | `true` | — | — |
| `show-while-typing` | Boolean | `false` | — | — |
| `text-shadow` | Boolean | `true` | — | Adds a shadow to text |
| `background` | Boolean | `false` | — | — |
| `background-color` | String | `#6F000000` | — | — |
| `border` | Boolean | `false` | — | — |
| `border-thickness` | Float | `0.5F` | 0.5F..3.0F | — |
| `border-color` | String | `#9F000000` | — | — |
| `scale` | Float | `1.0F` | 0.25F..5.0F | — |
| `damage-overlay` | Boolean | `true` | — | — |
| `low-durability-indicator` | Boolean | `true` | — | — |
| `low-durability-threshold` | Integer | `10` | 1..100 | — |
| `item-damage` | Boolean | `true` | — | — |
| `armor-damage` | Boolean | `true` | — | — |
| `max-damage` | Boolean | `false` | — | — |
| `hide-unbreakable-durability` | Boolean | `true` | — | Don't show damage value on items that are unbreakable |
| `static-damage-colors` | Boolean | `false` | — | — |
| `highest-color` | String | `#FFFFFFFF` | — | — |
| `high-color` | String | `#FF55FF55` | — | — |
| `medium-color` | String | `#FFFFFF55` | — | — |
| `medium-low-color` | String | `#FFFFAA00` | — | — |
| `low-color` | String | `#FFFF5555` | — | — |
| `lowest-color` | String | `#FFAA0000` | — | — |
| `name-text-color` | String | `#FFFFFFFF` | — | — |


### `potioneffects` — Potion Effects (70 options)

**Week 2 — core HUD widget.** 70 keys; defaults ON. Vanilla vs minimal layouts, effect bars, blinking, inventory display, and 24 `exclude-<effect>` filters (all default `false`).

| Config Key | Type | Default | Min..Max | Doc description |
|---|---|---|---|---|
| `enabled` | Boolean | `true` | — | — |
| `hide-ambient-duration` | Boolean | `false` | — | — |
| `vanilla-group-effects` | Boolean | `true` | — | Put the good effects and the bad effects on separate lines |
| `vanilla-mode-horizontal` | Boolean | `true` | — | — |
| `vanilla-mode-tiles-per-line` | Integer | `10` | 1..10 | — |
| `vanilla-spacing` | Boolean | `false` | — | Use the vanilla spacing between each effect tile |
| `minimal-mode-horizontal` | Boolean | `false` | — | — |
| `minimal-mode-tiles-per-line` | Integer | `4` | 1..10 | — |
| `effect-name` | Boolean | `true` | — | — |
| `effect-duration` | Boolean | `true` | — | — |
| `effect-amplifier` | Boolean | `true` | — | — |
| `formatted-durations` | Boolean | `false` | — | — |
| `uppercase-potion-names` | Boolean | `false` | — | — |
| `reversed-text` | Boolean | `false` | — | — |
| `potion-blink` | Boolean | `true` | — | — |
| `potion-blink-icon` | Boolean | `false` | — | With this enabled, the potion effect icon blinks as well |
| `blink-duration` | Integer | `10` | 2..20 | — |
| `show-in-inventory` | Boolean | `true` | — | — |
| `hide-modern-icons` | Boolean | `true` | — | — |
| `hide-potion-status` | Boolean | `false` | — | Completely hide the potion effects mod HUD |
| `effect-bars` | Boolean | `false` | — | Show effect duration with a progress bar in the inventory/hud |
| `effect-bar-vanilla-hud` | Boolean | `true` | — | — |
| `effect-bar-inventory` | Boolean | `true` | — | — |
| `effect-bar-lunar-hud` | Boolean | `false` | — | Show the duration bars on Lunar potion effect status huds |
| `effect-bar-hide-ambient` | Boolean | `true` | — | — |
| `effect-bar-gradient` | Boolean | `true` | — | Do a gradient animation on the bar color |
| `effect-bar-custom-color` | Boolean | `false` | — | — |
| `effect-bar-color` | String | `#FFFFFFFF` | — | — |
| `color-name-based-on-effect` | Boolean | `false` | — | — |
| `color-info-based-on-effect` | Boolean | `false` | — | — |
| `show-effect-background` | Boolean | `true` | — | — |
| `background` | Boolean | `true` | — | — |
| `background-color` | String | `#6F000000` | — | — |
| `border` | Boolean | `false` | — | — |
| `border-thickness` | Float | `0.5F` | 0.5F..3.0F | — |
| `border-color` | String | `#9F000000` | — | — |
| `text-shadow` | Boolean | `true` | — | Adds a shadow to text |
| `text-color` | String | `#FFFFFFFF` | — | — |
| `info-color` | String | `#FFFFFFFF` | — | — |
| `scale` | Float | `1.0F` | 0.25F..5.0F | — |
| `lock-to-vanilla-position` | Boolean | `false` | — | Keeps the mod at the vanilla position and scale. It can't be moved or scaled in the HUD editor while this is on. |
| `use-minecraft-g-u-i-scale` | Boolean | `false` | — | On always uses the Minecraft GUI scale for this mod, and Off always uses the Lunar UI scale. |
| `exclude-perm` | Boolean | `false` | — | — |
| `exclude-invis` | Boolean | `false` | — | — |

Other keys: `show-while-typing`, `vanilla-blink-color`, `vanilla-icon-scale`, `vanilla-text-scale`.
Other `exclude-*` filters (22; all Boolean, default `false`): `exclude-absorption`, `exclude-blindness`, `exclude-fire-res`, `exclude-haste`, `exclude-health-boost`, `exclude-hunger`, `exclude-instant-damage`, `exclude-instant-health`, `exclude-jump-boost`, `exclude-mining-fatigue`, `exclude-nausea`, `exclude-night-vision`, `exclude-poison`, `exclude-regen`, `exclude-resistance`, `exclude-saturation`, `exclude-slowness`, `exclude-speed`, `exclude-strength`, `exclude-water-breathing`, `exclude-weakness`, `exclude-wither`.

### `reachdisplay` — Reach Display (19 options)

**Week 2 — HUD text widget.** 19 keys; default OFF. Last attack reach; all 19 keys listed.

| Config Key | Type | Default | Min..Max | Doc description |
|---|---|---|---|---|
| `enabled` | Boolean | `false` | — | — |
| `scale` | Float | `1.0F` | 0.25F..5.0F | — |
| `reverse-order` | Boolean | `false` | — | — |
| `hide-zero` | Boolean | `false` | — | — |
| `highlight-attackable-players` | Boolean | `false` | — | — |
| `highlight-color` | String | `#4D00FF00` | — | — |
| `text-shadow` | Boolean | `true` | — | Adds a shadow to text |
| `brackets` | Boolean | `true` | — | — |
| `bracket-color` | String | `#FFFFFFFF` | — | — |
| `background` | Boolean | `true` | — | — |
| `static-background-width` | Boolean | `true` | — | If this is disabled the background will change size with the text. |
| `static-background-height` | Boolean | `true` | — | If this is disabled the background will change size with the text. |
| `background-width` | Integer | `65` | 40..72 | — |
| `background-height` | Integer | `18` | 10..22 | — |
| `border` | Boolean | `false` | — | — |
| `border-thickness` | Float | `0.5F` | 0.5F..3.0F | — |
| `border-color` | String | `#9F000000` | — | — |
| `background-color` | String | `#6F000000` | — | — |
| `text-color` | String | `#FFFFFFFF` | — | — |


### `scoreboard` — Scoreboard (12 options)

**Week 2 — vanilla HUD replacement.** 12 keys; default ON. All 12 keys listed.

| Config Key | Type | Default | Min..Max | Doc description |
|---|---|---|---|---|
| `enabled` | Boolean | `true` | — | — |
| `scale` | Float | `1.0F` | 0.25F..5.0F | — |
| `numbers` | Boolean | `false` | — | — |
| `hide-scoreboard` | Boolean | `false` | — | — |
| `text-shadow` | Boolean | `false` | — | Adds a shadow to text |
| `border-thickness` | Float | `0.5F` | 0.5F..3.0F | — |
| `border` | Boolean | `false` | — | — |
| `lock-to-vanilla-position` | Boolean | `false` | — | Keeps the mod at the vanilla position and scale. It can't be moved or scaled in the HUD editor while this is on. |
| `display-toggle-message` | Boolean | `true` | — | — |
| `background-color` | String | `#50000000` | — | — |
| `header-color` | String | `#50000000` | — | — |
| `border-color` | String | `#9F000000` | — | — |


### `itemcounter` — Item Counter (9 options)

**Week 2 — HUD widget.** 9 keys; default OFF. All 9 keys listed.

| Config Key | Type | Default | Min..Max | Doc description |
|---|---|---|---|---|
| `enabled` | Boolean | `false` | — | — |
| `scale` | Float | `1.0F` | 0.25F..5.0F | — |
| `child-scale` | Float | `1.0F` | 0.5F..1.5F | — |
| `item-counter-grouped` | Boolean | `false` | — | Grouped mode takes the existing item counters and groups them together into a single box |
| `background` | Boolean | `true` | — | — |
| `border` | Boolean | `false` | — | — |
| `background-color` | String | `#6F000000` | — | — |
| `border-color` | String | `#6F000000` | — | — |
| `border-thickness` | Float | `0.5F` | 0.5F..3.0F | — |


### `cps` — CPS (20 options)

**Week 2 — HUD text widget.** 20 keys; default OFF. Click speed, optional right-click and CPS label.

| Config Key | Type | Default | Min..Max | Doc description |
|---|---|---|---|---|
| `enabled` | Boolean | `false` | — | — |
| `scale` | Float | `1.0F` | 0.25F..5.0F | — |
| `right-click` | Boolean | `false` | — | — |
| `line-color` | String | `#FF202020` | — | — |
| `show-c-p-s-text` | Boolean | `true` | — | — |
| `reverse-text` | Boolean | `false` | — | — |
| `ignore-cancelled-clicks` | Boolean | `false` | — | — |
| `text-shadow` | Boolean | `true` | — | Adds a shadow to text |
| `brackets` | Boolean | `true` | — | — |
| `bracket-color` | String | `#FFFFFFFF` | — | — |
| `background` | Boolean | `true` | — | — |
| `static-background-width` | Boolean | `true` | — | If this is disabled the background will change size with the text. |
| `static-background-height` | Boolean | `true` | — | If this is disabled the background will change size with the text. |
| `background-width` | Integer | `56` | 40..62 | — |
| `background-height` | Integer | `18` | 10..22 | — |
| `border` | Boolean | `false` | — | — |
| `border-thickness` | Float | `0.5F` | 0.5F..3.0F | — |
| `border-color` | String | `#9F000000` | — | — |
| `background-color` | String | `#6F000000` | — | — |
| `text-color` | String | `#FFFFFFFF` | — | — |


### `keystrokes` — Key Strokes (26 options)

**Week 2 — HUD widget.** 26 keys; default OFF. WASD/spacebar/mouse boxes; animation + fade timing.

| Config Key | Type | Default | Min..Max | Doc description |
|---|---|---|---|---|
| `enabled` | Boolean | `false` | — | — |
| `scale` | Float | `1.0F` | 0.25F..5.0F | — |
| `key-strokes-clicks` | Boolean | `true` | — | — |
| `left-c-p-s` | Boolean | `false` | — | — |
| `right-c-p-s` | Boolean | `false` | — | — |
| `use-arrows` | Boolean | `false` | — | — |
| `key-strokes-movement` | Boolean | `true` | — | — |
| `key-strokes-spacebar` | Boolean | `true` | — | — |
| `text-shadow` | Boolean | `false` | — | Adds a shadow to text |
| `border` | Boolean | `false` | — | — |
| `inner-border` | Boolean | `false` | — | — |
| `animate` | Boolean | `false` | — | — |
| `duration` | Float | `0.5F` | 0.1F..1.0F | — |
| `animate-color` | Boolean | `false` | — | — |
| `animation-start-color` | String | `#C0FFFFFF` | — | — |
| `animation-center-color` | String | `#6FFFFFFF` | — | — |
| `animation-end-color` | String | `#6FFFFFFF` | — | — |
| `border-thickness` | Float | `1.0F` | 0.5F..3.0F | — |
| `box-size` | Float | `18.0F` | 10.0F..32.0F | — |
| `border-color` | String | `#FFFFFFFF` | — | — |
| `text-color` | String | `#FFFFFFFF` | — | — |
| `text-pressed-color` | String | `#FF000000` | — | — |
| `background-color` | String | `#6F000000` | — | — |
| `background-pressed-color` | String | `#6FFFFFFF` | — | — |
| `key-fade-delay` | Long | `75L` | 0L..500L | — |
| `spacebar-thickness` | Float | `1.0F` | 1.0F..4.25F | — |


### `togglesneak` — Toggle Sneak/Sprint (11 options)

**Week 2 — input behaviour mod.** 11 keys; default ON. Toggle sprint/sneak, fly boost. All 11 keys listed.

| Config Key | Type | Default | Min..Max | Doc description |
|---|---|---|---|---|
| `enabled` | Boolean | `true` | — | — |
| `toggle-sprint` | Boolean | `true` | — | — |
| `always-sprint` | Boolean | `false` | — | — |
| `sprint-keybind-override` | Boolean | `false` | — | — |
| `toggle-sneak` | Boolean | `false` | — | — |
| `sneak-keybind-override` | Boolean | `false` | — | — |
| `toggle-sneak-container` | Boolean | `false` | — | — |
| `double-tap` | Boolean | `true` | — | — |
| `fly-boost` | Boolean | `true` | — | — |
| `fly-boost-amount` | Integer | `4` | 2..8 | — |
| `restrict-fly-boost` | Boolean | `true` | — | Limits fly boost to Creative and Spectator. Turn off to use it in any mode where you can fly. |


### `zoom` — Zoom (8 options)

**Week 2 — camera mod.** 8 keys; default ON. All 8 keys listed.

| Config Key | Type | Default | Min..Max | Doc description |
|---|---|---|---|---|
| `enabled` | Boolean | `true` | — | — |
| `toggle-key-zoom` | Boolean | `false` | — | Quickly pressing and releasing the key will toggle zoom |
| `smooth-camera` | Boolean | `true` | — | When zoomed in the camera movement will move smoothly (cinematic camera) |
| `smooth-zoom` | Boolean | `true` | — | Add a transition when zooming in and out. |
| `variable-zoom` | Boolean | `false` | — | Adjust the zoom depth using Mouse Scroll Wheel |
| `zoom-scroll-speed` | Float | `1.0F` | 0.25F..5.0F | — |
| `zoom-divisor` | Integer | `4` | 2..10 | Change the initial zoom depth. |
| `camera-sensitivity` | Float | `1.0F` | 0.1F..2.0F | Change the camera sensitivity when zoomed in. |


### `freelook` — Freelook (5 options)

**Week 2 — camera mod.** 5 keys; default ON. All 5 keys listed.

| Config Key | Type | Default | Min..Max | Doc description |
|---|---|---|---|---|
| `enabled` | Boolean | `true` | — | — |
| `invert-pitch` | Boolean | `false` | — | — |
| `invert-yaw` | Boolean | `false` | — | — |
| `toggle-key-freelook` | Boolean | `false` | — | Quickly pressing and releasing the key will toggle freelook |
| `smooth-camera` | Boolean | `true` | — | When zoomed in the camera movement will move smoothly (cinematic camera) |


### `chat` — Chat (42 options)

**Week 2 — chat framework.** 42 keys; default ON. History length, stacking, emoji, heads, images, copy, opacity, timestamps, name styling.

| Config Key | Type | Default | Min..Max | Doc description |
|---|---|---|---|---|
| `enabled` | Boolean | `true` | — | — |
| `unlimited-chat` | Boolean | `true` | — | Choose whether or not you want to increase the message history in chat |
| `modern-chat-length-hypixel` | Boolean | `false` | — | — |
| `long-chat-singleplayer` | Boolean | `false` | — | — |
| `stack-messages` | Boolean | `false` | — | Choose whether or not you want to stack multiple of the same messages in chat |
| `stack-messages-time-based` | Boolean | `true` | — | Choose whether or not you want to stack multiple of the same messages in chat within a timeframe |
| `time-based-stack-messages-timeframe` | Integer | `10` | 1..60 | — |
| `chat-stack-ignore-blank` | Boolean | `false` | — | — |
| `chat-stack-ignore-break` | Boolean | `false` | — | — |
| `chat-height` | Boolean | `false` | — | Moves the chat up 12 pixels so it doesn't block health bar |
| `chat-shadow` | Boolean | `true` | — | Show text shadow on chat lines |
| `disable-chat` | Boolean | `false` | — | — |
| `no-close-my-chat` | Boolean | `true` | — | Prevents your chat history from being cleared when disconnecting from or switching between servers. |
| `chat-ping-exact-match` | Boolean | `false` | — | Requires the ping message to exactly contain your name.<br>For example, if your name is Notch, this will ping on Notch but not Notch123. |
| `chat-heads` | Boolean | `false` | — | Displays the player's Minecraft head before their message in chat. |
| `chat-heads-fetch-unknown` | Boolean | `false` | — | Looks up skins for chat senders that aren't in the tab list, like players on other servers of a network. Head detection may be less accurate. |
| `chat-emoji` | Boolean | `true` | — | Adds emojis to chat. Shortcodes like :smile: autocomplete as you type, and emojis in messages show as colorful Twemoji. |
| `chat-emoji-unicode-only` | Boolean | `false` | — | Shows emojis with Minecraft's built-in font instead of Twemoji images. Shortcodes the game font can't display are left as text. |
| `chat-emoji-convert-shortcodes` | Boolean | `true` | — | Turns shortcodes like :skull: in other players' messages into emojis. When disabled, only emojis sent as actual characters are shown. |
| `copy-chat` | Boolean | `false` | — | Copies the hovered chat message when holding the keybind and clicking. |
| `copy-chat-right-click` | Boolean | `true` | — | Allows you to simply right click a chat message to copy it, no keybind |
| `hover-image-preview` | Boolean | `false` | — | Displays a preview of an image when hovering over it.<br>If a single message has more than one image, press CTRL to cycle through them. |
| `min-image-size` | Double | `0.0D` | 0.0D..100.0D | The minimum size for an image to be displayed, as a percentage of your screen. |
| `max-image-size` | Double | `30.0D` | 0.0D..100.0D | The maximum size for an image to be displayed, as a percentage of your screen. |
| `fullscreen-image` | Boolean | `true` | — | When your max image size is set to e.g. 50%, when you press shift, the image will expand to 100% |
| `smooth-chat` | Boolean | `true` | — | — |
| `smooth-chat-speed` | Integer | `3` | 1..10 | — |
| `chat-background-opacity` | Float | `1.0F` | 0.0F..1.0F | — |
| `input-field-opacity` | Float | `5.0F` | 0.0F..10.0F | — |
| `stop-profane-messages` | Boolean | `false` | — | §aENABLED: §fCompletely hides filtered messages<br>§4DISABLED: §fReplaces filtered words with asterisks |
| `chat-timestamps` | Boolean | `false` | — | — |
| `timestamp-italics` | Boolean | `true` | — | Makes the timestamp italics |
| `timestamp-bold` | Boolean | `false` | — | Makes the timestamp bold |
| `twelve-hour-clock` | Boolean | `true` | — | Use a 12-hour clock, or a 24-hour clock if disabled |
| `show-am-pm` | Boolean | `false` | — | — |
| `show-seconds` | Boolean | `false` | — | — |
| `show-brackets` | Boolean | `true` | — | Adds square brackets around the timestamp |

Remaining 5: `chat-name-bold`, `chat-name-italic`, `chat-name-underline`, `chat-name-strikethrough`, `chat-name-obfuscated`.

### `nametag` — Nametags (9 options)

**Week 2 — world render.** 9 keys; default ON. All 9 keys listed.

| Config Key | Type | Default | Min..Max | Doc description |
|---|---|---|---|---|
| `enabled` | Boolean | `true` | — | — |
| `nametag-shadow` | Boolean | `false` | — | — |
| `nametag` | Boolean | `true` | — | An option to see your own nametag in third person |
| `toggle-nametags` | Boolean | `true` | — | Determines if we should send the message when nametags are toggled. |
| `hide-nametags-in-f1` | Boolean | `false` | — | — |
| `nametag-background-opacity` | Float | `1.0F` | 0.0F..1.0F | — |
| `hide-nametag-f5-passengers` | Boolean | `false` | — | With this option enabled, your nametag will be hidden in third person when there is a passenger attached to you. |
| `replace-own-nametag-color` | Boolean | `false` | — | — |
| `own-nametag-color` | String | `#FFFFFFFF` | — | — |


### `waypoints` — Waypoints (17 options)

**Week 2 — world render + UI.** 17 keys; default ON. Death waypoints, beams, world labels, block highlight.

| Config Key | Type | Default | Min..Max | Doc description |
|---|---|---|---|---|
| `enabled` | Boolean | `true` | — | — |
| `add-waypoints-from-chat` | Boolean | `true` | — | Allows you to click coordinates in chat and create a new waypoint from them |
| `confirm-delete` | Boolean | `true` | — | Ask for confirmation before deleting a waypoint through the UI |
| `death-waypoint` | Boolean | `true` | — | Automatically create a waypoint when you die |
| `limit-death-waypoints` | Boolean | `true` | — | Limit the amount of waypoints that can be created, removing the oldest one when going over the limit |
| `max-death-waypoints` | Integer | `3` | 1..20 | Maximum amount of Death Waypoints you will see at one time |
| `waypoint-beams` | Boolean | `true` | — | Enables beams for waypoints in the world |
| `box-border` | Boolean | `true` | — | Adds a box around the waypoint label in the world |
| `text-shadow` | Boolean | `false` | — | Adds a shadow to text |
| `box-padding` | Float | `4.0F` | 1.0F..8.0F | Increase the size of the labels box |
| `show-icons` | Boolean | `false` | — | Show simpler text icons above each waypoint |
| `label-scale` | Float | `1.0F` | 0.1F..2.0F | Scale the box containing the waypoints name in the world |
| `icon-scale` | Float | `1.5F` | 0.1F..3.0F | Scale the box containing the waypoints icon in the world |
| `highlight-waypoint-block` | Boolean | `true` | — | Show an outline around the block the waypoint is positioned on |
| `highlight-waypoint-block-line-width` | Float | `4.0F` | 1.5F..7.5F | The width of the outline around the block being highlighted |
| `waypoint-show-distance` | Boolean | `true` | — | Show the distance of a waypoint in the world |
| `only-show-when-looking-near` | Boolean | `false` | — | Waypoints will only be displayed when your camera is facing towards their general direction |


### `minimap` — Minimap (26 options)

**Week 2 — HUD/world render (heavy).** 26 keys; default OFF. Map size/zoom, markers, compass, info text.

| Config Key | Type | Default | Min..Max | Doc description |
|---|---|---|---|---|
| `enabled` | Boolean | `false` | — | — |
| `scale` | Float | `1.0F` | 0.25F..5.0F | — |
| `minimap-save-as-picture-file` | Boolean | `false` | — | Create a viewable image file on your pc of the discovered map areas.<br>For singleplayer, it's saved in the world folder<br>For Multiplayer, it's saved in the .minecraft folder |
| `map-width` | Integer | `8` | 1..16 | — |
| `map-height` | Integer | `8` | 1..16 | — |
| `map-zoom` | Float | `1.0F` | 1.0F..2.0F | — |
| `rotate-with-player` | Boolean | `true` | — | — |
| `fit-text-to-width` | Boolean | `true` | — | With this enabled, the info text is scaled down to the width of the minimap |
| `border` | Boolean | `true` | — | — |
| `border-color` | String | `#9F000000` | — | — |
| `border-thickness` | Float | `1.0F` | 1.0F..5.0F | — |
| `compass` | Boolean | `true` | — | — |
| `compass-color` | String | `#FFFFFFFF` | — | — |
| `compass-shadow` | Boolean | `true` | — | — |
| `player-marker-color` | String | `#FF0000FF` | — | — |
| `player-marker-size` | Float | `5.0F` | 1.0F..10.0F | — |
| `entity-marker-opacity` | Float | `1.0F` | 0.0F..1.0F | — |
| `entity-marker-size` | Float | `1.0F` | 1.0F..10.0F | — |
| `entity-marker-shadow` | Boolean | `true` | — | — |
| `show-coordinates` | Boolean | `true` | — | — |
| `show-biome` | Boolean | `false` | — | — |
| `preset-biome-color` | Boolean | `true` | — | — |
| `show-clock` | Boolean | `false` | — | — |
| `show-am-pm` | Boolean | `true` | — | — |
| `military-time` | Boolean | `false` | — | — |
| `show-distant-waypoints` | Boolean | `true` | — | — |


### `damagetint` — Damage Tint (4 options)

**Week 2 — screen effect.** 4 keys; default OFF. All 4 keys listed.

| Config Key | Type | Default | Min..Max | Doc description |
|---|---|---|---|---|
| `enabled` | Boolean | `false` | — | — |
| `vignette-color` | String | `#FFFF0000` | — | — |
| `vignette-intensity` | Float | `1.0F` | 0.0F..1.0F | Intensity of the tint. |
| `show-vignette-below` | Integer | `100` | 0..100 | Show the tint when you have less than this amount of health as a percentage. |


### 5.2 Other HUD staples (compact)

| Mod | Options | Enabled | Core keys = default |
|---|---:|---|---|
| `coordinates` (Coordinates) | 12 | `true` | `enabled`=true, `scale`=1.0F, `decimal-coordinates`=false, `decimal-places`=2, `move-children-individually`=false, `show-while-typing`=true |
| `fps` (FPS) | 16 | `false` | `enabled`=false, `scale`=1.0F, `reverse-order`=false, `brackets`=true, `background-width`=56, `background-height`=18 |
| `ping` (Ping) | 17 | `false` | `enabled`=false, `update-interval-sec`=5, `average-samples`=3, `ping-spike-detection`=false, `ping-show-ms`=true, `dynamic-ping-color`=true |
| `directionhud` (Direction HUD) | 18 | `true` | `enabled`=true, `scale`=1.0F, `width`=280.0F, `bold-directions`=false, `show-marker`=true, `show-waypoints`=true, `show-teammates`=true, `show-external-markers`=true |
| `clock` (Clock) | 17 | `false` | `enabled`=false, `scale`=1.0F, `military-time`=false, `show-am-pm`=true, `brackets`=true, `background-width`=56 |
| `combo` (Combo Counter) | 15 | `false` | `enabled`=false, `scale`=1.0F, `brackets`=true, `background-width`=56, `background-height`=18 |
| `potioncounter` (Potion Counter) | 15 | `false` | `enabled`=false, `scale`=1.0F, `brackets`=true, `background-width`=56, `background-height`=18 |
| `totemcounter` (Totem Counter) | 10 | `false` | `enabled`=false, `show-for-self`=true, `show-tab-list`=true, `flip`=false, `count-color`=true, `show-nametag`=true, `show-prefix`=false, `separate-nametag`=false, `render-first`=false, `prefix-color`=#FFFFFF55 |
| `actionbar` (Action Bar) | 3 | `false` | `enabled`=false, `scale`=1.0F, `lock-to-vanilla-position`=false |
| `bossbar` (Boss Bar) | 8 | `true` | `enabled`=true, `scale`=1.0F, `render-bar`=true, `render-boss-text`=true, `custom-boss-bar`=false, `bar-color`=#FFF249F2, `lock-to-vanilla-position`=false, `use-minecraft-g-u-i-scale`=true |
| `crosshair` (Crosshair) | 2 | `false` | `enabled`=false, `show-in-f5`=true |
| `hitcolor` (Hit Color) | 3 | `false` | `enabled`=false, `hit-armor-color`=#66990000, `should-color-armor`=true |
| `saturation` (Saturation) | 7 | `true` | `enabled`=true, `show-saturation-overlay`=true, `show-held-item-hunger`=true, `show-held-item-saturation`=true, `show-appleskin-tooltip`=true, `use-inverse-color`=false, `saturation-color`=#FFFFC600 |
| `itemtracker` (Item Tracker) | 5 | `false` | `enabled`=false, `scale`=1.0F, `text-shadow`=false, `skyblock-only`=false, `popup-duration-sec`=5.0F |
| `viewangles` (View Angles) | 29 | `false` | `enabled`=false, `scale`=1.0F, `decimal-places`=2, `show-yaw`=true, `show-pitch`=true, `optimal-pitch-indicator`=true, `ascend-target`=-40.0F, `descend-target`=40.0F, `show-speed`=false, `show-altitude`=false |

### 5.3 Shared HUD boilerplate (build this once in the mod framework)

Instead of 99 bespoke option structs, factor the common HUD option block. Exact frequencies across the 1,312 options:

- `enabled`: 99 mods (first option everywhere).
- `scale` Float default `1.0F` [0.25F..5.0F]: 29 mods; other ranges: [0.5F..1.5F] (`bossbar`, `locatorbar`, `titles`), [0.5F..2.0F] (`markers`), [0.25F..2.0F] (`particlechanger`); 34 mods total have `scale`.
- Text-HUD family: 13 mods share `brackets=true` + `bracket-color=#FFFFFFFF` (`clock`, `combo`, `cps`, `daycounter`, `fps`, `memory`, `momentum`, `packdisplay`, `playtime`, `potioncounter`, `reachdisplay`, `serveraddress`, `viewangles`). A 13-mod sizing block (`static-background-width`, `static-background-height`, `background-width`, `background-height`) appears on 12 of those (all except `packdisplay`) plus `radio`: static toggles default `true` except `viewangles` (`false` on both); `background-width` is `56` in 9 (`clock`, `combo`, `cps`, `daycounter`, `fps`, `memory`, `momentum`, `potioncounter`, `serveraddress`), `reachdisplay=65` [40..72], `playtime=80` [60..120], `viewangles=80` [20..200], `radio=140` [60..300]; `background-height` is `18` [10..22] in 11, `viewangles=30` [20..60], `radio=24` [22..64] (`packdisplay` has standalone `background-height=24` [12..64] with no width keys).
- `background` Boolean: 26 mods; default `true` in 21, `false` in 5 (`armorstatus`, `attackindicator`, `directionhud`, `f3display`, `markers`).
- `background-color` String: 28 mods; `#6F000000` in 22 (others: `#80000000` tab/waila, `#CC000000` audiosubtitles, `#55000000` f3display, `#40000000` markers, `#50000000` scoreboard).
- `border`: 26 mods, default `false` except `minimap=true`; `border-color` `#9F000000` in 24 (`itemcounter` `#6F000000`, `keystrokes` `#FFFFFFFF`); `border-thickness` Float `0.5F` [0.5F..3.0F] in 24 (`keystrokes` `1.0F` [0.5F..3.0F], `minimap` `1.0F` [1.0F..5.0F]).
- `text-shadow`: 28 mods, `true` 21 / `false` 7 (`audiosubtitles`, `directionhud`, `itemtracker`, `keystrokes`, `scoreboard`, `tntcountdown`, `waypoints`); `text-color` `#FFFFFFFF` in 20 of 21 mods that have it (the 21st is `horsestats.text-color=#FF404040`).
- `lock-to-vanilla-position`: 7 mods (`actionbar`, `attackindicator`, `audiosubtitles`, `bossbar`, `potioneffects`, `scoreboard`, `titles`), all `false`. `use-minecraft-g-u-i-scale`: 3 mods (`bossbar=true`, `titles=true`, `potioneffects=false`).
- 70 of 99 mods default `enabled=false`; the 29 default-on mods are: `armorstatus`, `bossbar`, `chat`, `cooldowns`, `coordinates`, `directionhud`, `freelook`, `horsestats`, `hypixelbedwars`, `hypixelmod`, `lighting`, `markers`, `menublur`, `nametag`, `onesevenvisuals`, `packorganizer`, `potioneffects`, `radio`, `rewind`, `saturation`, `scoreboard`, `screenshot`, `shulkerpreview`, `tab`, `teamview`, `titles`, `togglesneak`, `waypoints`, `zoom`.

## 6. Non-obvious behaviour to schedule later

- **Input / movement:** `togglesneak` is not just sneak/sprint toggles — `fly-boost=true` + `fly-boost-amount=4` [2..8] + `restrict-fly-boost=true` (limits boost to Creative/Spectator) + `double-tap=true` + `toggle-sneak-container=false` + keybind override booleans. `inventorymod` has cursor-reset timeout (`0.3F` [0.1F..5.0F], chest-screens-only). `snaplook` has `snaplook-toggle-mode=false` and `smooth-camera=true`.
- **Camera:** `zoom.zoom-divisor` Integer `4` [2..10] (initial FOV divisor), `camera-sensitivity=1.0F` [0.1F..2.0F], variable zoom on scroll (speed [0.25F..5.0F]), `smooth-zoom=true`, `smooth-camera=true`, `toggle-key-zoom=false`. `freelook` inverts pitch/yaw, `toggle-key-freelook=false`, `smooth-camera=true`. `viewangles` uses Float targets `ascend-target=-40.0F` [-90..0], `descend-target=40.0F` [0..90], decimal places 0..10.
- **FOV:** `fov.default-fov=70` [30..110]; per-state FOV keys and additive modifiers: `aiming-modifier=1.0F` [0..5] with `aiming-min=-10.0F` / `aiming-max=10.0F` [-200..200], same triple for movement, sprint, flying; `smooth-fov=true`, dynamic toggles (`dynamic-bow`, `dynamic-effects`, `dynamic-sprint`, `dynamic-flying`) all true.
- **Color format:** every String option is a color; store as ARGB `#AARRGGBB` (see §3 item 2 for fog RGB and menublur `#0`). Defaults like `#6F000000` = alpha `0x6F` (44%), `#9F000000` = 62%.
- **Damage tint:** threshold is a health **percentage** (`show-vignette-below=100` [0..100]) not hearts; `vignette-intensity` [0.0F..1.0F].
- **Armor status durability tiers:** `low-durability-indicator=true`, `low-durability-threshold=10` [1..100], 6-tier color scale (`highest-color`/`high-color`/`medium-color`/`medium-low-color`/`low-color`/`lowest-color`, defaults `#FFFFFFFF`, `#FF55FF55`, `#FFFFFF55`, `#FFFFAA00`, `#FFFF5555`, `#FFAA0000`), `static-damage-colors=false`; `hide-unbreakable-durability=true`, `item-damage=true`, `armor-damage=true`, `max-damage=false`.
- **Potion effects:** 24 `exclude-*` booleans (all false) filter specific effects; modes are vanilla-horizontal/tiles-per-line (default 10 [1..10]) vs minimal (horizontal false, 4 tiles per line [1..10]); `potion-blink=true` with `blink-duration=10` [2..20] (ticks? seconds not stated); `formatted-durations=false`; `effect-bars` group (default off, sub-toggles on); `show-in-inventory=true`, `hide-modern-icons=true`, `hide-potion-status=false`; `vanilla-icon-scale` [0.5F..1.25F], `vanilla-text-scale` [0.25F..2.0F]; `use-minecraft-g-u-i-scale=false`.
- **Reach display:** `background-width=65` [40..72], `background-height=18` [10..22], `highlight-attackable-players=false` with `highlight-color=#4D00FF00` (alpha 0x4D), `hide-zero=false`, `brackets=true`.
- **CPS:** `right-click=false`, `ignore-cancelled-clicks=false`, `show-c-p-s-text=true`, `reverse-text=false`, `line-color=#FF202020`, `background-width=56` [40..62].
- **Keystrokes:** `box-size=18.0F` [10.0F..32.0F], `spacebar-thickness=1.0F` [1.0F..4.25F], `duration=0.5F` [0.1F..1.0F], `key-fade-delay=75L` [0L..500L], `animate=false`, `animate-color=false`, `use-arrows=false`, `left-c-p-s`/`right-c-p-s` false, `inner-border=false`, `background-pressed-color=#6FFFFFFF`, `text-pressed-color=#FF000000`.
- **Scoreboard:** `numbers=false`, `hide-scoreboard=false`, `text-shadow=false` (differs from most HUDs), `display-toggle-message=true`, `background-color=#50000000` and `header-color=#50000000`, `border-color=#9F000000`, `border=false`, `scale=1.0F`, `lock-to-vanilla-position=false`.
- **Item counter:** `item-counter-grouped=false` (grouped mode merges counters into one box), `child-scale=1.0F` [0.5F..1.5F], `background-color=#6F000000` **and** `border-color=#6F000000` (not the usual `#9F000000`), `border=false`.
- **Chat:** `unlimited-chat=true`; message stacking (`stack-messages=false` with time-based stacking `true`, timeframe `10` [1..60]); `chat-emoji=true` (Twemoji images) + `chat-emoji-unicode-only=false` + `chat-emoji-convert-shortcodes=true`; image preview (`hover-image-preview=false`, `min-image-size=0.0D` / `max-image-size=30.0D` as screen % [0..100], `fullscreen-image=true`); `smooth-chat=true`, `smooth-chat-speed=3` [1..10]; `chat-background-opacity=1.0F` [0..1], `input-field-opacity=5.0F` [0..10]; timestamps off by default with `twelve-hour-clock=true`, `show-brackets=true`, `show-am-pm=false`, `show-seconds=false`; `no-close-my-chat=true`; `chat-heads=false`; copy via right-click default on (`copy-chat-right-click=true`), keybind copy off.
- **Waypoints:** `max-death-waypoints=3` [1..20], `limit-death-waypoints=true`, `death-waypoint=true`, `waypoint-beams=true`, `highlight-waypoint-block=true` line width `4.0F` [1.5F..7.5F], `label-scale=1.0F` [0.1F..2.0F], `icon-scale=1.5F` [0.1F..3.0F], `box-padding=4.0F` [1.0F..8.0F], `add-waypoints-from-chat=true` (click coordinates in chat), `only-show-when-looking-near=false`.
- **Minimap:** `map-width=8` / `map-height=8` [1..16], `map-zoom=1.0F` [1.0F..2.0F], `rotate-with-player=true`, `compass=true`, `show-coordinates=true`, `show-biome=false`, `preset-biome-color=true`, `show-clock=false`, `show-distant-waypoints=true`, `entity-marker-size=1.0F` [1..10], `player-marker-size=5.0F` [1..10], `minimap-save-as-picture-file=false`.
- **Ping:** measurement is sampled: `update-interval-sec=5` [1..120], `average-samples=3` [2..20], spike thresholds `medium-spike-threshold=20` [1..200] / `large-spike-threshold=50` [1..200] with colors, `dynamic-ping-color=true`, 5-tier color set; note raw source has 14 more ping options (scale/background/bracket family + `enable-ping-nametag`, `ping-above`) that the docs page omits — the docs page only lists the non-HUD options.
- **Other unusual ranges:** `timechanger.time-changer-time` [0..24000] default 12000, `speed` [0..20], `horizon-y-level` [0..63]; `tntcountdown.adjust-fuse-time` [-80..80] default 0; `knockbacktrainer.target-ticks` [0..6], `window-ticks` [0..10]; `motionblur.value` [1..10] default 5; `menublur.blur-strength` [0..20] default 4; `lighting.brightness-boost` [1.0F..10.0F]; `lightoverlay.threshold` [0..15] default 15, `render-range-limit` [1..12] default 2; `heightlimit.render-range` [1..8] default 4; `fog` densities up to 1.8F/1.95F; `3dskins` voxel sizes with min `1.001F`; `locatorbar` head/name ranges [16..332] default 100; `guiscale.inventory-scale` [0..5] default 0; `hitbox.max-distance=64` [1..128].
- **Source-only options worth knowing before we design config:** `potioneffects` raw has `minimal-mode` and `duration-color`; `nametag` raw has `nametag-logo`; `damagetint` raw has `heartbeat-audio` + volume; `crosshair` raw has 11 styling keys (`crosshair-thickness=1`, `crosshair-size=4`, `crosshair-gap=0`, `crosshair-dot=true`, `crosshair-outline=false`, `color`, friendly/enemy colors, `custom-scale=false`); `stopwatch` raw has the full 15-key HUD text boilerplate; `stopwatch`/`ping` docs pages list only 1 / 17 options because their HUD options are source-only. Do not assume a mod's docs option count is its full runtime option set.

## 7. Week 2 implementation checklist (derived from this spec)

1. **Option value model:** `Bool(bool) | Int(i32/i64) | Float(f32) | Double(f64) | Long(i64) | Color(u32 ARGB)`, preserving `min`/`max` and Java-suffix strings for round-trip JSON config. `Long` only needed for `keystrokes.key-fade-delay`; `Double` only for 4 options.
2. **Shared HUD option block:** enabled, scale (default 1.0F, 0.25..5.0), background, background-color `#6F000000`, border, border-thickness 0.5F (0.5..3.0), border-color `#9F000000`, text-shadow, text-color `#FFFFFFFF`, brackets/bracket-color, static background width/height + background-width/height, lock-to-vanilla-position, use-minecraft-g-u-i-scale.
3. **Per-mod config names are the exact slugs + config keys** from the JSON (e.g. `<mod-id>.<config-key>` per dossier §7.2); for now use the slug as prefix, and validate the 3-letter-split keys (`use-minecraft-g-u-i-scale`, `show-c-p-s-text`, `speed-f-o-v`, etc.) against live Mod Status output before freezing the schema.
4. **First parity batch (15 mods in §5.1)** totals 309 documented options; add §5.2 staples for another 177 options.
5. **Defaults snapshot:** 70/99 mods ship disabled; the 29 default-on mods are listed in §5.3 — use these for first-run config defaults.
6. **Tests:** round-trip every default/min/max string from `research/apollo/mod-options-full.json`; assert 99 mods x 1,312 options in the catalog matches our config schema; assert colors parse as ARGB (with the 4 documented exceptions normalized).
