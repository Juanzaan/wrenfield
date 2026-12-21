# 149 - Lunar Client changelog: the complete extraction

Compiled 2026-12-20. Subagent pass in `ojbs-lunarclient making`. This is the only file
written; no `crates/`, `java/` or existing `research/*.md` was touched.

Mission: every Lunar Client changelog and patch-note bullet we can recover, old to new, so the
full fix/feature history is on the record, grouped by year and marked for 1.8.9 relevance, then
cross-checked against our parity matrices 81/82/84/85/86.

Tag legend: **[LOCAL]** read from an artifact on this machine or this checkout, **[WEB]** from a
live or archived web source, **[INFERRED]** reasoned from the sources, not directly observed.

## 25-line summary

1. Recovered **391 Lunar versions, 3559 unique changelog bullets**, spanning **2023-04-21 (game v2.5.0-2313) to 2026-12-18 (game v2.23.42-2651)** [WEB].
2. Per year: **2023** 63 versions / 393 bullets; **2024** 78 / 546; **2025** 84 / 588; **2026** 166 / 2032.
3. Sources: the live changelog page and its embedded Storyblok archive (100 newest entries) plus **31 Wayback snapshots** 2023-04 to 2026-08, deduped [WEB].
4. Plus **31 Apollo library releases** (v1.0.0 2023-10-14 to v1.3.0 2026-10-14) from the LunarClient/Apollo GitHub releases [WEB].
5. The public archive has **no changelog before 2023-04-22**; Lunar shipped from 2019, so 2019-2023 notes are unreachable from the public record [WEB, negative].
6. 1.8.9 marking: **57 bullets name 1.8 explicitly**, **1809** are 1.8-family (HUD/mods/cosmetics/chat/waypoints/perf/Apollo on the game), **394** name only newer Minecraft versions, **1270** are launcher bullets [LOCAL classification over WEB text].
7. 1.8.9-explicit highlights: OptiFine Smart Animations interop fixes (2.23.40) and title-screen flicker on join (2.23.42) are the recent ones [WEB].
8. No embedded changelog data exists in `crates/ojbs-launch/assets/lunar-config/`, and the asar `changelog.js` is a renderer only - the archive comes over the network [LOCAL, negative].
9. `lunarclient.dev` docs carry no changelog; `lunarclient.com/news` is blog content, not release notes [WEB].
10. Top unmatched game families by changelog volume x parity gap: **skyblock** (600 mentions, ROW-ONLY, 80 options), **rewind** (320, ROW-ONLY, no recorder), **chat** (106, PARTIAL overlay only), **waypoints** (52, ROW-ONLY), **nametag** (31, HUD MISSING).
11. Next: **minimap** (30, MISSING), **inventory-mod** (26, MISSING), **bossbar** (26, MISSING), **waila** (20, MISSING), **nick-hider** (32, ROW-ONLY), **crosshair** (18, MISSING).
12. SkyBlock and Rewind counts aggregate many sub-features under one family name, so they lead the raw rank; per-module gaps are in the ranked table.
13. Cosmetics (88 bullets) and Emotes (18) have no 81 module id; 84 already scores both "No" on behaviour - still unmatched [LOCAL].
14. Performance (35 bullets) is continuous work, not one feature; our only perf surface is the HUD FBO [LOCAL: 84].
15. Launcher: **1270** bullets; the 85 matrix's missing items with the most changelog attention are **profiles.manage**, **settings.search**, **servers.status**, **accounts.add_ms**, **logs.mission_control** (partial), **launch.pre_post_env**, **launch.priority_gpu** [LOCAL join over WEB text].
16. Apollo: the game changelog names Apollo 129 times; the library releases add 31 dated tags, and our Apollo module behaviour is still partial per 84 [LOCAL/WEB].
17. 2.23.42 (latest) added exactly two options, Cobweb Outline and Hide Spawner Mobs, both still docs-only in our 2.23.41 artifacts [WEB vs LOCAL].
18. Every bullet is kept verbatim below, one line each, with badge and marker; nothing was summarised away.
19. Grouping is by calendar year and then by date, old to new, so game and launcher entries interleave chronologically.
20. Version headers carry date, version string, kind and entry count; module headings repeat per section as Lunar wrote them.
21. Wayback coverage is one snapshot every ~2 months against a 100-entry window, so a bullet published and later unpublished between snapshots could be missed [INFERRED].
22. Near-duplicate bullets across snapshots were deduped on exact (version, module, text); edited text appears once with its final wording.
23. All parity statuses are read at 2026-12-18 (81/82/84/85/86); the changelog continues past them to 2.23.42 and 3.8.9.
24. Nothing was run and no game was launched; every claim is from the listed sources.
25. Full archive follows: `## 2023` to `## 2026`, then Apollo, then the cross-check.

## Sources and method

| source | tag | what it gave |
|---|---|---|
| `https://www.lunarclient.com/changelog` (Next data) | [WEB] | 100 newest entries, full bullet bodies, versions 2.22.20 to 2.23.42 and 3.7.12 to 3.8.9 |
| `https://www.lunarclient.com/changelog/rss.xml` | [WEB] | entry titles and dates; confirms the same 100-entry archive depth |
| `web.archive.org` snapshots of `/changelog`, 31 between 2023-04-22 and 2026-08-03 | [WEB] | the pre-2026-07 archive, back to v2.5.0-2313 |
| `https://api.github.com/repos/LunarClient/Apollo/releases` via `gh` | [WEB] | 31 Apollo releases with notes |
| `https://lunarclient.dev/` developer docs | [WEB] | no changelog page (negative) |
| `https://www.lunarclient.com/news` | [WEB] | blog posts only, no release notes (negative) |
| `crates/ojbs-launch/assets/lunar-config/**` (138 files) | [LOCAL] | default config only; no changelog JSON (negative) |
| `%TEMP%\swarm\launcherui\asar\dist\assets\changelog.js` and `auto\launcher-net` copy | [LOCAL] | Electron renderer for the changelog; no embedded entries (negative) |
| `java/ojbs-helper/assets/lunar-lang/lang/lunar/en_US.json` | [LOCAL] | feature and setting names used to sanity-check module titles |
| `research/81`, `82`, `84`, `85`, `86` | [LOCAL] | parity status per module, HUD element and launcher feature |

Method: each source page was saved, its `__NEXT_DATA__` JSON extracted, and every `changelog`
document walked recursively (section blok -> entries -> rich text). Rows were keyed
`(version, module, text)` and deduped across snapshots. Versions are sorted by their
`published_at` date, not by number, because game and launcher version lines are incomparable.
The classification of a bullet as `1.8.9`, `1.8-family`, `newer-only`, `launcher`, `other` or
`site` is a text rule, applied locally:

- `1.8.9` - the text matches `1.8` (e.g. "1.8.9", "1.7, 1.8 and 1.12").
- `launcher` - the entry belongs to a launcher changelog.
- `newer-only` - the text names only Minecraft 1.9+ or 20.x+ and not 1.8.
- `1.8-family` - a game entry with no version gate, in a family 1.8.9 has (mods, HUD, chat, cosmetics, waypoints, performance, Apollo).
- `other` / `site` - services (Hosted Worlds, Store) or the website changelog.

`1.8-family` means the change touches a surface 1.8.9 has; it is not proof Lunar shipped it to
1.8.9 in that release. Only the `1.8.9` rows are version-explicit.

---

## Full changelog archive, 2023 to 2026

Every recovered bullet, one line each. Format:

- `marker` (badge) text - marker is `1.8.9`, `1.8-family`, `newer-only`, `launcher`, `other` or `site`; badge is `feature`, `fix`, `improvement`, `new version`, `new mod`, `new module` or `note`.

Version headers: `### DATE · VERSION · KIND · N entries`. Module headings are Lunar's own section titles.

## 2023

### 2023-04-01 00:35 · v2.5.0-2313 · game · 18 entries


**April Fools!**

- `1.8-family` (feature) Reskinned the Lunar Client main menu to look identical to Minecraft's Bedrock Edition.

**Armor Status**

- `1.8-family` (improvement) Added the ability to render the off-hand item on the HUD

**Auto Text Hotkey**

- `1.8-family` (improvement) Made it so adding hotkeys is more modular and allows for creating more hotkeys than before

**AutoGG**

- `1.8-family` (improvement) Added the ability to customize your AutoGG message to anything you want

**Coordinates Mod**

- `1.8-family` (improvement) Added new biomes and biome colors
- `1.8-family` (improvement) Added support for multiple different coordinate formats in chat to create waypoints
- `1.8-family` (feature) Added the ability to render each HUD component as it's own mod on the HUD
- `1.8-family` (feature) Added the ability to toggle individual HUD components (X:, Y:, Z:, C:, or Biome:)
- `1.8-family` (improvement) Created child mods for each HUD component and nested their options for ease of usability

**Cosmetics**

- `1.8-family` (fix) Fixed a crash caused by logging out while in the Cosmetic Menu
- `1.8-family` (fix) Fixed an issue that caused cosmetics to go translucent when wearing enchanted armor on legacy

**Crosshair Mod**

- `1.8-family` (improvement) Added back outline support for all crosshair types

**Hurt Cam**

- `1.8-family` (note) Added a new mod that allows users to adjust the camera shake when taking any form of damage.

**Item Counter**

- `1.8-family` (note) Refactored our existing "Potion Counter" mod into a new mod that can count any item in the game. This mod allows you to search for an item in-game and add it directly to your HUD.

**Mouse Polling Rate Detector**

- `1.8-family` (fix) Fixed an issue causing notifications to appear even when the user was below the threshold

**Scoreboard Mod**

- `1.8-family` (fix) Fixed an issue causing scoreboard titles to overflow out of the background on modern versions

**Support Links**

- `1.8-family` (fix) Fixed an issue causing our Lunar Support links to not work on legacy versions

**Titles Mod**

- `1.8-family` (improvement) Added the ability to adjust the mod's HUD preview to anything you want

### 2023-04-21 19:05 · v2.5.1-2316 · game · 11 entries


**Color Picker**

- `1.8-family` (fix) Fixed an issue causing chroma to stop working entirely when set to speed 100

**Cosmetics**

- `1.8-family` (fix) Fixed an issue causing animated cosmetics to be slightly out of sync at the end of their animation
- `1.8-family` (improvement) Optimized cosmetic models to be more performant for low-end machines

**Crosshair Mod**

- `1.8-family` (fix) Fixed an issue causing crosshair outline to not update smoothly in the UI

**Emotes**

- `1.8-family` (improvement) Added an option to use a simplified emote model for more performance

**General Settings**

- `1.8-family` (feature) Added an option to disable hotbar scrolling entirely

**Keybind System**

- `1.8-family` (improvement) Improved keybind conflict detection

**Language**

- `1.8-family` (improvement) Added translations for multiple languages: German Polish Swedish Lithuanian Portuguese & Portuguese BR

**Launch Times**

- `1.8-family` (improvement) Fixed authentication system slowing down launch sequence This should fix the freeze when hitting "Font Textures" on startup.

**Lunar Client**

- `1.8-family` (improvement) Started versioning the client!

**Main Menu**

- `1.8-family` (feature) Themed the main menu with poppable balloons for our 4th anniversary!

### 2023-04-30 22:45 · v2.5.2-2317 · game · 14 entries


**Main Menu**

- `1.8-family` (improvement) Added Lunar Client blog posts to the Bedrock theme
- `1.8-family` (improvement) Added Lunar, Bedrock, and Classic themes
- `1.8-family` (feature) Added a button to change the Main Menu theme
- `1.8-family` (fix) Fixed an issue causing the startup screen to not have the proper scale factor set

**Pack Display**

- `1.8-family` (improvement) Added the ability to show the resource pack's description on the HUD

**Scrollable Tooltips**

- `1.8-family` (improvement) Added an option to change the default axis to scroll on
- `1.8-family` (improvement) Added an option to make the tooltip text wrap instead of flowing off screen
- `1.8-family` (improvement) Added an option to start the tooltip at the top instead of the bottom
- `1.8-family` (improvement) Added an option to toggle text shadow
- `1.8-family` (fix) Fixed an issue causing Creative Inventory to not work (modern)
- `newer-only` (fix) Fixed an issue causing the "Bundle" GUI to not properly scroll (1.20 feature flag)

**Server Address**

- `1.8-family` (fix) Fixed an issue causing the game to crash if a server sent null icon bytes

**Sodium Module**

- `newer-only` (improvement) Added Sodium & Iris support for version 1.19.4!

**macOS**

- `1.8-family` (fix) Fixed an issue that caused really old macOS versions to have to run a compatibility version of Lunar Client

### 2023-05-01 23:59 · v2.5.3-2318 · game · 1 entries


**Sodium Module**

- `newer-only` (fix) Fixed animated cloak textures displaying the incorrect texture size/offsets for users on Version 1.19.4

### 2023-05-03 15:50 · v2.5.4-2318 · game · 2 entries


**Scrollable Tooltips**

- `1.8-family` (fix) Fixed an issue causing item tooltips to be rendered in the wrong place with the "Start at the top" option enabled

**Sodium Module**

- `newer-only` (fix) Fixed an issue causing animated wing textures to not animate properly on 1.19.4

### 2023-05-10 20:50 · v2.5.5-2319 · game · 4 entries


**Accounts**

- `1.8-family` (improvement) Added better error handling to help debug account-related issues

**Compatibility**

- `1.8-family` (improvement) Added Linux Wayland compatibility on legacy Minecraft versions
- `1.8-family` (improvement) Added macOS compatibility on OS versions 10.12 & 10.13 (Sierra and High Sierra)

**Cosmetics**

- `1.8-family` (improvement) Improved server stability for cosmetics, emotes, & friends

### 2023-05-20 22:00 · v2.6.0-2321 · game · 13 entries


**Cosmetics**

- `1.8-family` (improvement) Added the hover over effect for GeckoLib cosmetics
- `newer-only` (fix) Fixed an issue causing cosmetics to appear transparent in the locker on 1.19.4
- `1.8-family` (fix) Fixed the light up animation when hovering over cosmetics in the locker

**GeckoLib**

- `1.8-family` (fix) Fixed an issue causing animated textures to not work properly on GeckoLib models
- `1.8-family` (fix) Fixed an issue causing pets to be in the wrong position when crouching

**HUD Caching**

- `1.8-family` (feature) Added an option under Performance Settings to limit the HUD rendering to 20 frames per second

**Mod Menu**

- `1.8-family` (improvement) Redesigned the look of when a mod is disabled by the server (Disabled -> Locked)

**Motion Blur**

- `newer-only` (fix) Fixed an issue causing Motion Blur to flicker on version 1.17.1+

**OptiFine Module**

- `newer-only` (new module) Added OptiFine support for versions 1.19.3 & 1.19.4
- `newer-only` (new version) Updated to version HD U I1 on 1.19.2

**Profiles**

- `1.8-family` (feature) Added a keybind option under General Settings to switch profiles

**Skyblock Module**

- `1.8-family` (new version) Updated NotEnoughUpdates to 2.1.1-pre2
- `1.8-family` (new version) Updated SkyblockAddons to 1.7.2

### 2023-05-22 20:30 · v2.6.1-2321 · game · 6 entries


**HUD Caching**

- `1.8-family` (fix) Fixed an issue causing Fast Render to be automatically turned off
- `1.8-family` (fix) Fixed an issue causing the crosshair attack indicator to flicker

**NotEnoughUpdates**

- `1.8-family` (fix) Fixed an issue causing Scrollable Tooltips mod to not work if NEU's tooltip scale was modified
- `1.8-family` (fix) Fixed an issue causing the Pet's head to not render properly in the Pet Info Overlay HUD mod

**SkyblockAddons**

- `1.8-family` (fix) Fixed an issue causing HUD mods to render twice at certain Minecraft GUI scales
- `1.8-family` (fix) Fixed an issue causing SBA keybinds to conflict with Lunar keybinds when the mod isn't present (OptiFine Module)

### 2023-05-23 20:30 · v2.6.2-2321 · game · 5 entries


**Crosshair**

- `1.8-family` (fix) Fixed an issue causing the crosshair to always render while in 3rd person with HUD Caching enabled
- `newer-only` (fix) Fixed an issue causing the third person crosshair to not appear at all on version 1.12.2

**HUD Caching**

- `1.8-family` (fix) Fixed an issue causing NEU's background blur to not function properly

**Skyblock Module**

- `1.8-family` (fix) Fixed a crash that was caused by not generating NotEnoughUpdates' config file properly
- `1.8-family` (fix) Fixed an issue causing tooltips to not render at certain Minecraft GUI scales

### 2023-05-26 20:30 · v2.6.3-2321 · game · 9 entries


**HUD Caching**

- `1.8-family` (fix) Automatic disabling of HUD Caching when Anti Aliasing is ON
- `1.8.9` (fix) Fixed hotbar rendering while in spectator mode (1.8.9 & 1.12.2)

**Keybinds**

- `1.8-family` (improvement) Added SkyblockAddons keybinds to vanilla controls menu
- `1.8-family` (fix) Fixed an issue causing conflicts to not show for the Lunar Client section under vanilla controls
- `1.8-family` (fix) Fixed an issue causing conflicts to still appear even when 3rd party mods are disabled
- `1.8-family` (fix) Fixed an issue causing the reset button to not work as intended with the Lunar Client keybinds in vanilla controls
- `1.8-family` (fix) Fixed keybinds conflicting with 3rd party mods on modules where they aren't present
- `1.8-family` (improvement) Made it so 3rd party mods only appear in vanilla controls if they are enabled

**SkyblockAddons**

- `1.8-family` (fix) Fixed an issue causing the Hide Health and Hunger bar options to remain toggled even when the mod is disabled

### 2023-06-07 02:17 · v2.7.0-2323 · game · 16 entries


**Chat**

- `newer-only` (fix) Fixed an issue causing background opacity to not change on 1.19.3 & 1.19.4

**Freelook & Snaplook**

- `1.8-family` (feature) Added an option to use a smooth camera animation when switching between perspectives

**GeckoLib**

- `1.8-family` (fix) Fixed an issue causing shoes to slightly render in the wrong position on legacy

**HUD Caching**

- `1.8-family` (fix) Fixed an issue causing the screen to go completely black with the blindess effect on with shaders

**Minecraft 1.20**

- `newer-only` (note) Added Lunar Client support for Minecraft version 1.20

**Nick Hider & Nametags**

- `1.8-family` (fix) Fixed an issue causing Nick Hider to not actually hide your nametag if hexadecimal color codes were present
- `1.8-family` (fix) Fixed an issue causing Nick Hider to not render hexadecimal color codes
- `1.8-family` (fix) Fixed an issue causing Nick Hider to not work properly if a name had multiple color codes set
- `1.8-family` (fix) Fixed an issue causing color to be stripped from the nametag when emoting
- `1.8-family` (fix) Fixed an issue causing custom nicknames to be uncentered
- `1.8-family` (fix) Fixed an issue causing hidden nametags to render out of place with hexadecimal color codes
- `1.8-family` (fix) Fixed an issue causing nametag text shadow to disappear at certain angles
- `1.8-family` (fix) Fixed an issue causing the Lunar Client logo to disappear sometimes in the nametag
- `1.8-family` (fix) Fixed an issue causing the hidden nametag to be removed from a player is emoting

**Reach Display**

- `newer-only` (fix) Fixed an issue causing Reach Display to not function properly on 1.19.4

**TNT Countdown**

- `1.8-family` (improvement) Added the ability to color the custom prefix separate from the actual countdown color

### 2023-06-12 11:26 · v2.7.1-2324 · game · 3 entries


**Chat**

- `newer-only` (fix) Fixed an issue causing users to be unable to chat on version 1.16.5

**Minecraft 1.20.1**

- `newer-only` (note) Added Lunar Client Support for Minecraft version 1.20.1

**OptiFine Module**

- `newer-only` (note) Added support for OptiFine on version 1.20

### 2023-06-15 10:59 · v2.7.2-2324 · game · 2 entries


**Scrollable Tooltips**

- `newer-only` (fix) Fixed an issue causing tooltips to not be rendered the same as vanilla (1.20+)

**Sodium Module**

- `newer-only` (note) Added support for Sodium & Iris on 1.20.1

### 2023-07-05 11:54 · v2.16.1 · launcher · 4 entries


**Error Handling**

- `launcher` (improvement) Added the Module ID to crash logs to help us debug which module is causing issues

**Scaling**

- `launcher` (fix) Fixed an issue causing users to be unable to select or see modules or versions if their screen's resolution was small

**Servers**

- `launcher` (improvement) Added a background tint to all server tiles on the servers page for easier readability

**Uninstaller**

- `launcher` (feature) Added an uninstaller that will ask a few questions on why you are uninstalling on the Lunar Client website

### 2023-07-15 09:57 · v2.8.2-2328 · game · 19 entries


**Armor Status**

- `1.8-family` (fix) Fixed an issue causing durability to be off by one

**CPS**

- `1.8-family` (fix) Fixed an issue causing CPS to calculate while in menus

**Chat**

- `1.8-family` (feature) Added a option to show timestamps for chat messages
- `1.8-family` (fix) Fixed an issue causing chat to break if blank lines were added to the custom profanity filter

**Crosshair**

- `newer-only` (fix) Fixed an issue causing the game to crash if left click and right shift were pressed simultaneously on version 1.19.4

**Damage Tint**

- `1.8-family` (note) Added a mod that adds a tint around your screen the lower your health goes

**Item Counter**

- `1.8-family` (fix) Fixed an issue causing HUD mods in the UI to not have lang

**NotEnoughUpdates**

- `1.8-family` (note) Updated NotEnoughUpdates to version 2.1.1-pre3

**Noxesium**

- `newer-only` (note) Added an internal mod to the Sodium/Fabric module on 1.19.4+ that has visual enhancements and performance improvements for MCC Island

**OptiFine Module**

- `newer-only` (note) Added the OptiFine support to versions 1.20 and 1.20.1

**Reach Display**

- `newer-only` (fix) Fixed an issue causing reach display to not work on animals/mobs on 1.19.4+

**Replay Mod**

- `newer-only` (note) Added Replay Mod to the Fabric Module on versions 1.19.4 & 1.20.1
- `1.8.9` (note) Added Replay Mod to the Forge Module on versions 1.8.9 & 1.12.2
- `newer-only` (note) Added a Replay Mod Module on versions 1.16.5, 1.17.1, and 1.18.2

**Waypoints**

- `1.8-family` (improvement) Added a keybind option to show/hide all waypoints
- `1.8-family` (improvement) Added an "Add Waypoint" button to the Waypoints Menu
- `1.8-family` (improvement) Added an option to only show waypoints in the world when looking towards them
- `1.8-family` (improvement) Added an option to render a text icon above waypoints
- `1.8-family` (improvement) Added an option to scale waypoint labels and icons

### 2023-07-17 11:56 · v2.8.3-2329 · game · 2 entries


**NotEnoughUpdates**

- `1.8-family` (fix) Fixed an issue where NEU commands would process on non-Skyblock servers when the mod was disabled

**Replay Mod**

- `newer-only` (fix) Fixed an issue causing Replay Mod to not render camera paths on the Fabric module (1.19.4 & 1.20.1)

### 2023-07-29 11:38 · v2.9.0-2330 · game · 8 entries


**Cosmetics Menu**

- `1.8-family` (improvement) Added Suits Category
- `1.8-family` (improvement) Created a button to adjust Lunar+ colors in the bottom right of the menu
- `1.8-family` (improvement) Moved around categories and organized them based on position on the character

**Fabric Module**

- `newer-only` (note) Added the Fabric module to 1.16.5, 1.17.1, & 1.18.2

**Hosted Worlds**

- `other` (note) Added the ability to host your single player world and invite your friends For more information about Hosted Worlds , read our blog here .

**Mob Spawners**

- `1.8-family` (fix) Fixed an issue where horse mob spawners would spam logs on 1.7.10

**Replay Mod**

- `newer-only` (improvement) Added ReplayMod to the Fabric Module on 1.16.5, 1.17.1, and 1.18.2

**Text Display**

- `newer-only` (fix) Fixed an issue where Text Displays would render incorrectly (1.19.4+)

### 2023-07-29 15:37 · v2.9.1-2330 · game · 1 entries


**Language**

- `1.8-family` (fix) Fixed an issue causing the game to crash if on a language other than English

### 2023-07-29 23:20 · v2.9.2-2330 · game · 1 entries


**Hosted Worlds**

- `newer-only` (fix) Fixed an issue affecting some users not being able to join worlds on versions 1.16.5 - 1.19.2

### 2023-07-31 11:47 · v2.9.3-2331 · game · 2 entries


**Modern**

- `newer-only` (fix) Fixed an issue causing the game to crash when launching with --fullscreen set (1.16+)

**Server Address**

- `1.8-family` (improvement) Improved to display the Host's Name when in Hosted Worlds

### 2023-08-03 00:27 · v2.9.4-2331 · game · 1 entries


**Hosted Worlds**

- `other` (improvement) Improved Hosted World's server stability

### 2023-08-12 10:16 · v2.9.5-2332 · game · 6 entries


**Accounts**

- `1.8-family` (improvement) Added more error handling around logging in with Microsoft

**Boss Bar**

- `1.8-family` (fix) Fixed an issue where servers sending multiple boss bars would break spacing on HUD

**Hypixel Mods**

- `1.8-family` (fix) Fixed an issue where certain phrases would trigger AutoGG in Housing

**Modern**

- `1.8-family` (fix) Fixed an issue where enchantment glints would be disabled under certain circumstances
- `newer-only` (fix) Fixed an issue where the launcher window would close before the game window was ready (1.16.5+)

**WAILA**

- `1.8-family` (fix) Fixed an issue where baby animals weren't being detected properly

### 2023-08-12 17:20 · v2.9.6-2332 · game · 4 entries


**Cosmetics**

- `1.8-family` (fix) Fixed an issue preventing users to equip cosmetics when wearing nothing

**Keybinds**

- `1.8-family` (fix) Fixed an issue where certain mods weren't saving keybinds properly (Quickplay & AutoTextHotkey)

**Linux**

- `1.8-family` (fix) Fixed an issue where rendering was broken with the new Nvidia Driver 535.54.03

**Quickplay**

- `1.8-family` (fix) Fixed an issue where users were unable to set keybinds for gamemodes

### 2023-08-12 12:23 · v3.0.0 · launcher · 1 entries


**Launcher**

- `launcher` (note) The brand new Lunar Client Launcher is here, version 3.0 Read more about the new Launcher here !

### 2023-08-12 12:23 · v3.0.1 · launcher · 3 entries


**Authentication**

- `launcher` (fix) Fixed an issue causing accounts to not communicate with our backend correctly

**Settings**

- `launcher` (fix) Fixed an issue where some settings had the wrong defaults set

**Startup**

- `launcher` (fix) Fixed an issue caused when cold starting the launcher

### 2023-08-13 08:45 · v2.9.6-2333 · game · 1 entries


**Crash**

- `1.8-family` (fix) Fixed an issue causing user's games to go unresponsive when joining servers

### 2023-08-13 12:23 · v3.0.2 · launcher · 3 entries


**Settings**

- `launcher` (fix) Fixed an issue where certain settings were not using the correct defaults (Game Resolution & Game Branch)

**Startup**

- `launcher` (fix) Fixed an issue causing the launcher to not load anything on startup when using IPv6
- `launcher` (fix) Fixed an issue where telemetry identifiers would not load properly on startup

### 2023-08-13 21:54 · v3.0.3 · launcher · 3 entries


**Authetication**

- `launcher` (fix) Fixed reconnect task causing infinite loops and eating memory
- `launcher` (fix) Fixed reconnect task not reporting correct errors to Lunar Client services

**Settings**

- `launcher` (fix) Fixed an issue where certain settings weren't persisting (Animations, Tooltips, & New Indicators)

### 2023-08-16 01:43 · v3.0.4 · launcher · 5 entries


**Accounts**

- `launcher` (fix) Fixed an issue when trying to load accounts with invalid json

**Discord Rich Presence**

- `launcher` (improvement) Added version logos when joining servers and singleplayer
- `launcher` (improvement) Mapped more locations like Hosted Worlds, Realms, and Replay Viewer

**Double Launches**

- `launcher` (fix) Fixed an issue where users were able to double launch the same version

**Services**

- `launcher` (fix) Fixed an issue where some users weren't able to reconnect to Lunar Client Services (Friends, Cosmetics, etc.)

### 2023-08-17 18:30 · v2.9.8-2333 · game · 10 entries


**Chat**

- `newer-only` (fix) Fixed an issue where chat messages weren't being sent sometimes on 1.19.2

**Cosmetics & Emotes Menu**

- `1.8-family` (improvement) Added a + icon on cosmetics that are granted from the Lunar+ subscription
- `1.8-family` (fix) Fixed an issue where scrolling wouldn't work when viewing the Emotes Menu from the main menu
- `1.8-family` (fix) Fixed an issue where the Lunar+ Icon would render below the box for Emotes
- `1.8-family` (fix) Fixed an issue where the main menu buttons would be off centered when viewing emotes

**Hosted Worlds**

- `newer-only` (fix) Fixed an issue where the Host World button wasn't appearing in Escape Menu on 1.19.3+

**Replay Mod**

- `1.8-family` (fix) Fixed an issue where the Render Nametags option while rendering wasn't working properly

**Settings**

- `newer-only` (fix) Fixed an issue where Minecraft settings were resetting every relaunch on modern versions (1.17+)
- `1.8-family` (fix) Fixed an issue where the game would crash sometimes on startup when loading settings

**Tab**

- `1.8-family` (fix) Fixed an issue where the Lunar Client logo's color would bleed into the tab list

### 2023-08-19 14:29 · v2.10.0-2333 · game · 4 entries


**Launch Times**

- `1.8-family` (improvement) Improved the speed of Building Cache during launch by 25-50% on average

**Minimap**

- `1.8-family` (note) Added a Minimap mod that displays a miniature map of the world on your HUD

**Nametags**

- `newer-only` (fix) Fixed an issue causing third person nametags to not appear for users on versions 1.16.5+

**Pack Display**

- `1.8-family` (feature) Added a new HUD mod to Pack Display mod that will display your current active shader

### 2023-08-19 01:36 · v3.0.5 · launcher · 3 entries


**Authentication**

- `launcher` (improvement) Added more error handling around Microsoft Authentication to help debug issues

**Modules**

- `launcher` (fix) Fixed an issue where modules weren't being set properly when launching (Forge/Fabric)

**Startup**

- `launcher` (fix) Fixed an issue where the launcher wasn't being started properly on computer startup

### 2023-08-23 21:20 · v3.0.6 · launcher · 4 entries


**Error Handling**

- `launcher` (improvement) Added better error handling when there is a mismatched hash in the JRE folder

**Launch**

- `launcher` (fix) Fixed an issue where Launch Statuses weren't being reported correctly
- `launcher` (improvement) Improved performance when downloading and hashing textures
- `launcher` (improvement) Split Downloading Natives phase to better illustrate when artifacts & natives are being downloaded

### 2023-08-29 19:50 · v2.10.1-2335 · game · 6 entries


**Authentication**

- `1.8-family` (fix) Fixed an issue where logging in would show Success even when there was an error adding an account

**Chat**

- `1.8-family` (feature) Added the ability to copy chat messages when holding a keybind and clicking

**Crash**

- `1.8-family` (fix) Fixed an issue causing the game to crash when loading files with certain languages

**Nametag**

- `1.8-family` (fix) Fixed an issue where scoreboard nametags (health display) were being rendered multiple times

**Nick Hider**

- `1.8-family` (fix) Fixed an issue causing nametags to remain hidden even when Nick Hider is toggled off

**Notifications**

- `1.8-family` (improvement) Added a better detection when friends have recently come online

### 2023-08-29 17:27 · v3.0.7 · launcher · 5 entries


**Chat**

- `launcher` (feature) Added a confirmation popup when visiting a webpage that isn't whitelisted by us
- `launcher` (feature) Added the ability to click links in the chat window

**Logs**

- `launcher` (feature) Added the ability for users to upload their logs to Lunar Client servers when the game crashes
- `launcher` (fix) Fixed an issue causing the crash popup to only appear for startup related crashes not all crashes in general

**Servers**

- `launcher` (fix) Fixed an issue where server's player counts weren't being updated properly

### 2023-09-02 14:28 · v2.10.2-2335 · game · 1 entries


**Noxesium**

- `1.8-family` (fix) Fixed an issue where Scoreboard and Bossbar HUD mods would go invisible on MCC Island

### 2023-09-05 12:03 · v2.10.3-2336 · game · 4 entries


**Cosmetics**

- `1.8-family` (fix) Fixed an issue causing certain pet animations to not function properly

**Hosted Worlds**

- `other` (fix) Fixed an issue causing some user's worlds to not host properly

**Memory**

- `1.8-family` (improvement) Reduced memory allocation in various locations across the client

**Performance**

- `1.8-family` (improvement) Reworked how fonts were being rendered in Lunar Client UIs to increase performance

### 2023-09-06 15:52 · v2.10.4-2336 · game · 2 entries


**Search**

- `1.8-family` (fix) Fixed an issue where the game would freeze when using unsupported characters in the search box

**Server API**

- `newer-only` (fix) Fixed an issue where the Server API wasn't working properly on 1.19.4+

### 2023-09-08 17:01 · v2.10.5-2336 · game · 4 entries


**1.7 Visuals**

- `1.8-family` (fix) Fixed an issue causing the third person arm animation to not play when 1.7 Visuals is toggled off

**Modern**

- `newer-only` (fix) Fixed an issue causing some users to crash on 1.16.5-1.18.2 on startup

**Server API**

- `1.8.9` (fix) Fixed an issue causing the legacy Bukkit API to not work at all on 1.7.10 & 1.8.9

**WAILA**

- `1.8.9` (fix) Fixed an issue causing WAILA to not function properly on Forge Module (1.8.9 & 1.12.2)

### 2023-09-08 15:16 · v3.0.9 · launcher · 6 entries


**Branches**

- `launcher` (fix) Fixed an issue where resetting your branch wouldn't update the contents of the text box

**Error Handling**

- `launcher` (feature) Added more error handling around common issues users experience with solutions to fix them
- `launcher` (improvement) Updated the crash error modal to include the active account, info about the crash, and a button to contact support

**Launch Process**

- `launcher` (feature) Added a hover button next to Cancel Launch to show info about your current launch
- `launcher` (feature) Added the ability to cancel launches that have already been started

**Performance**

- `launcher` (improvement) Improved performance when scrolling on home screen

### 2023-09-11 10:16 · v2.10.6-2337 · game · 8 entries


**3rd Party Mods**

- `newer-only` (new version) Bumped Indium to 1.0.25 on 1.20.1
- `newer-only` (new version) Bumped Iris to 1.6.7 on 1.20.1
- `newer-only` (new version) Bumped Noxesium to 1.0.3 on 1.20.1
- `newer-only` (new version) Bumped Sodium to 0.5.1 on 1.20.1

**Fabric Module**

- `1.8-family` (fix) Fixed an issue causing custom payload handling to not function as expected

**Forge Module**

- `1.8-family` (fix) Fixed an issue causing Bedwars Mod to not function at all
- `1.8-family` (fix) Fixed an issue causing the /locraw command to appear in chat every few seconds on Hypixel when NEU is enabled

**Version 1.12**

- `1.8-family` (fix) Fixed an issue causing arrows to not deal damage to entities in singleplayer

### 2023-09-12 18:06 · v2.10.7-2337 · game · 4 entries


**3rd Party Mods**

- `newer-only` (new version) Bumped Iris to 1.6.8 on 1.20.1
- `newer-only` (new version) Bumped Sodium to 0.5.2 on 1.20.1

**Cosmetics**

- `1.8-family` (fix) Fixed an issue causing cosmetics to not be removed on the character while in the preview

**Launch Speed**

- `1.8-family` (improvement) Re-enabled the Building Cache step of the launch process and sped it up by roughly four times

### 2023-09-13 19:49 · v3.0.10 · launcher · 6 entries


**Downloads**

- `launcher` (improvement) Added progress events as individual files download, instead of just when one finishes downloading
- `launcher` (fix) Fixed an issue causing differential downloads to fail 100% of the time
- `launcher` (fix) Fixed an issue causing differential downloads to hang when the user experiences a 404/network issue

**Error Handling**

- `launcher` (improvement) Added more error handling around when a differential download fails

**Launch Canceling**

- `launcher` (fix) Fixed an issue causing the error modal to appear after canceling a launch that had just started

**Log Uploading**

- `launcher` (fix) Fixed an issue causing the hs_err log to not upload sometimes under certain circumstances

### 2023-09-18 12:54 · v3.1.0 · launcher · 4 entries


**Launch Optimizations**

- `launcher` (fix) Fixed an issue causing files to be re-hashed when they shouldn't have
- `launcher` (improvement) Improved launch stages to run in parallel to speed up overall time to get in game
- `launcher` (improvement) Improved the speed it takes to prune  directories when launching
- `launcher` (improvement) Started caching the assets index file on disk to reduce time having to retrieve and save each launch

### 2023-09-21 11:05 · v2.10.8-2338 · game · 7 entries


**Chat Mod**

- `1.8-family` (fix) Fixed an issue causing action bar messages to appear in chat when stack spam messages was enabled

**Cosmetics**

- `1.8-family` (fix) Fixed an issue causing pets to appear translucent in cosmetic locker
- `1.8-family` (improvement) Improved performance of GeckoLib cosmetics

**Hypixel Mods**

- `1.8-family` (fix) Fixed an issue causing AutoGG to not work in Duo Duels

**Minecraft 1.20.2**

- `newer-only` (note) Added Lunar Client support for Minecraft version 1.20.2

**Search**

- `1.8-family` (improvement) Improved performance when deleting long bits of text from text fields

**Waypoints**

- `1.8-family` (fix) Fixed an issue causing the color picker to move positions after setting a waypoint's color

### 2023-09-25 11:03 · v2.10.9-2339 · game · 5 entries


**Boss Bar**

- `newer-only` (fix) Fixed an issue causing the boss bar to render incorrectly on 1.20.2
- `1.8-family` (fix) Fixed an issue causing the custom color option to color the bar correctly

**Server API**

- `1.8-family` (fix) Fixed an issue causing custom payload handling to not work properly on Fabric

**Shaders**

- `newer-only` (fix) Fixed an issue causing 1.16.5 & 1.17.1 to crash when using OptiFine shaders

**Skin Changer**

- `newer-only` (fix) Fixed an issue causing Skin Changer to not function properly on 1.20.2

### 2023-10-31 14:04 · v2.10.10-2344 · game · 1 entries


**Emotes**

- `1.8-family` (fix) Fixed an issue causing emote particles to render in the wrong position

### 2023-11-08 15:25 · v2.10.11-2344 · game · 1 entries


**Pinned Servers**

- `newer-only` (fix) Fixed an issue causing users to crash on version 1.20.2 when trying to access the multiplayer server list

### 2023-11-16 12:30 · v3.1.1 · launcher · 14 entries


**Best Friends**

- `launcher` (note) You can now right-click your friends to add them as a Best Friend! This will pin them to the top of your friends list (at all times) on the home view and the friends popout.

**Discord Rich Presence**

- `launcher` (improvement) Added a setting (enabled by default) to hide Lunar Client from your status when Idle in Launcher when closed to tray

**Friends**

- `launcher` (improvement) Added more statuses to see where you friends are, including: Replay Worlds Minecraft Realms Hosted Worlds
- `launcher` (fix) Fixed an issue where friend status packets were silently being discarded before the module was ready causing friends to appear Offline when they were infact Online.
- `launcher` (feature) Within the Friends pop-out, you can now change the sort order of your Friends list! You can choose from Name (Ascending + Decending) and Last Online. Important to note that your Best Friends will always appear at the top.

**Launching**

- `launcher` (improvement) Use streaming-based hashing to improve speed of certain launch stages

**Linux**

- `launcher` (fix) Added Lunar Client icon instead of default Operating System package icon

**Log Uploading**

- `launcher` (improvement) Reworked log uploading flow to use new infrastructure and provide more details

**Misc**

- `launcher` (improvement) Added Copyright notice to bottom right of Settings page
- `launcher` (improvement) Added additional telemetry regarding system information, RAM, uptime, and notifications for better debugging
- `launcher` (improvement) Added audio entitlements for macOS builds in order for Audio-dependent mods to function correctly
- `launcher` (fix) Fixed an issue with non-license files in the licenses directory
- `launcher` (improvement) Improved internal logging and removed certain log types
- `launcher` (improvement) Improved internal workflows in regards to macOS builds

### 2023-11-18 15:25 · v2.10.12-2346 · game · 1 entries


**Text Displays**

- `newer-only` (fix) Fixed an issue causing text displays to be rendered incorrectly on version 1.20.1

### 2023-11-21 15:25 · v2.11.0-2347 · game · 39 entries


**1.20.2**

- `1.8-family` (improvement) Added support for HUD Caching
- `1.8-family` (fix) Fixed an issue causing background color options to not work correctly
- `1.8-family` (fix) Fixed an issue causing tab entries to not expand for Lunar Client logos

**Apollo**

- `1.8-family` (note) Created a brand new Server-API for server owners to integrate awesome features and interact with Lunar Client players For more information about Apollo , please take a look at our docs page !

**Bossbar**

- `newer-only` (fix) Fixed an issue causing the Bossbar to render incorrectly on version 1.20.2

**Chat**

- `newer-only` (fix) Added support for Stacked Messages on 1.19.4+
- `1.8-family` (fix) Fixed an issue causing Smooth Chat to not render correctly with HUD Caching enabled

**Cooldowns**

- `1.8-family` (fix) Fixed an issue causing the countdown timer to render beneath the item being displayed

**Cosmetics**

- `1.8-family` (fix) Fixed an issue causing cosmetic selections to reset under certain circumstances
- `1.8-family` (improvement) Implemented async model loading on cosmetics that have models such as hats, backpacks, etc. for more performance

**Fabric Module**

- `newer-only` (improvement) Added FerriteCore to versions 1.16.5, 1.17.1, 1.18.2, 1.19.2, 1.19.3, 1.19.4, 1.20, and 1.20.1.
- `newer-only` (improvement) Added Noxesium to 1.20.2

**Forge Module**

- `1.8-family` (fix) Fixed an issue causing the border around hearts and hunger to not render correctly

**Hosted Worlds**

- `newer-only` (fix) Fixed an issue causing the Back to Game button to close the world when hosting on 1.20.2
- `other` (fix) Fixed an issue where the server could lose it's connection during the closing world process, causing the client to freeze

**Hurt Cam**

- `newer-only` (feature) Added an option to use the old camera tilt on 1.19.4+

**Hypixel Bedwars**

- `1.8-family` (fix) Fixed an issue causing colored beds to not work properly
- `1.8-family` (fix) Fixed an issue causing win streaks to not be counted correctly

**Keybinds**

- `1.8-family` (fix) Fixed an issue causing 3rd-party mod keybinds to conflict with Lunar keybinds even when the mods aren't present

**Lunar+**

- `1.8-family` (fix) Fixed an issue causing the Lunar+ plus color to reset to default

**Minimap**

- `1.8-family` (fix) Fixed an issue causing player heads to appear as a null texture on singleplayer and hosted worlds
- `1.8-family` (fix) Fixed an issue causing the decoration hover detection to be slightly off in the full map view
- `1.8-family` (fix) Fixed an issue causing the game to crash when loading new map tiles extremely fast
- `1.8-family` (fix) Fixed an issue causing the minimap to display bugged tiles
- `1.8-family` (fix) Fixed an issue causing waypoints to show on minimap even when the waypoint mod is disabled
- `1.8-family` (fix) Fixed an issue with certain entity textures being displayed incorrectly

**Multiplayer**

- `1.8-family` (fix) Fixed a vanilla Minecraft issue causing the multiplayer server list to not load after refreshing a few times
- `1.8-family` (improvement) Optimized the time it takes to ping Minecraft servers on the multiplayer server list

**Particle Changer**

- `1.8.9` (fix) Fixed an issue causing block break particles to appear dark on versions 1.7.10 & 1.8.9

**Resource packs**

- `1.8.9` (fix) Fixed an issue causing certain resource packs to appear incompatible when they are compatible on version 1.8.9

**Saturation**

- `newer-only` (fix) Fixed an issue causing the saturation tooltips on items to not display correctly on version 1.20.2

**Screenshot Uploader**

- `1.8-family` (fix) Fixed an issue causing images to not upload properly to imgur

**Shulker Preview**

- `1.8-family` (note) A mod that allows you to preview your shulker box directly from your inventory

**Skin Changer**

- `1.8-family` (fix) Fixed an issue causing a crash when a skin fails to load
- `newer-only` (fix) Fixed an issue preventing users the ability to change their skins on 1.20.2

**Tab Editor**

- `1.8-family` (feature) Added an option to display the Lunar Client icon on the right side of the tab entry

**Toolchain**

- `1.8-family` (feature) Consolidated our cross version feature compatibility to allow for much faster updates  when new versions of Minecraft release

**WAILA**

- `1.8-family` (feature) Added support for displaying cosmetics on the HUD when looking at player's cosmetics

**WorldEditCUI**

- `1.8.9` (fix) Fixed an issue causing WorldEditCUI to not function properly on 1.7.10 & 1.8.9

### 2023-11-22 15:30 · V3.1.2 · launcher · 7 entries


**Discord Rich Presence**

- `launcher` (improvement) Allowed all registered servers in ServerMappings to show their Logo within Rich Presence. This functionality was previously reserved for servers with large playercounts.

**Launch**

- `launcher` (fix) Fixed several race conditions with launching and it's associated locking mechanism
- `launcher` (improvement) Improved Natives launch stage by updating individual assets instead of completely rebuilding on updates

**Launch Deeplink**

- `launcher` (note) Using our registered Deep Link you can launch directly onto servers. This will allow Server owners to implement buttons on their websites/discords to enable users to join the server with minimal effort. Below are some examples of the arguments you can provide: lunarclient://play?serverId=hypixel lunarclient://play?serverAddress=play.hypixel.net lunarclient://play?serverAddress=play.hypixel.net&serverPort=25565 In order to use a Server ID, the server must be registered on ServerMappings . You can read more about ServerMappings on our Developers website . We will slowly be adding more options that you can launch with, so keep an keen eye out for that!

**Misc**

- `launcher` (fix) Fixed an issue with the promotion remaining visible and not loading if the user had intermittent connection issues
- `launcher` (fix) Fixed an issue with the promotion where the Call to Action thumbnail was always visible if animations were disabled in the Settings
- `launcher` (improvement) Installation ID is now shown on the Settings page without having to enable Advanced Mode

### 2023-11-22 22:58 · V3.1.3 · launcher · 1 entries


**Launch**

- `launcher` (fix) Fixes an issue where the natives folder was not being generated if missing

### 2023-11-24 22:58 · v2.11.1-2347 · game · 9 entries


**Block Outline**

- `1.8-family` (fix) Fixed an issue causing block outlines to not function properly on version 1.7.10

**Bossbar**

- `1.8-family` (fix) Fixed an issue causing the boss bar to be scaled incorrectly

**Chat**

- `1.8-family` (fix) Fixed an issue where chat colors were being stripped from messages on some servers
- `1.8-family` (improvement) Reworked Chat Mod's options for easier usability

**Minimap**

- `1.8-family` (feature) Added an option to show distant waypoints on the edge of the minimap

**Nametags**

- `1.8-family` (fix) Fixed an issue causing custom nametags to render colors incorrectly when shifting
- `1.8-family` (fix) Fixed an issue causing nametag text shadow to be rendered incorrectly when players were emoting

**Scrollable Tooltips**

- `1.8-family` (fix) Fixed an issue causing colors to be stripped from text that wrapped to a new line

**UI**

- `1.8-family` (fix) Fixed an issue causing the scroll bar to not function correctly for mods that had dynamic options

### 2023-11-25 22:58 · v2.11.2-2348 · game · 2 entries


**Hit Box**

- `1.8-family` (fix) Fixed an issue causing the eye height box to render when Show Look Vector was disabled

**Nametags**

- `1.8-family` (fix) Fixed an issue causing health and Lunar Client logos to not appear in nametags

### 2023-11-27 22:58 · v2.11.3-2348 · game · 9 entries


**1.20.3**

- `newer-only` (note) Added Lunar Client support Minecraft pre-release 1.20.3-pre3

**Chat**

- `1.8.9` (fix) Fixed an issue causing smooth chat to not render properly on versions 1.7.10, 1.8.9, & 1.12.2

**Minecraft 1.20.3**

- `newer-only` (note) Added Lunar Client support Minecraft pre-release 1.20.3-pre3

**Nametags**

- `1.8-family` (fix) Fixed an issue causing NPC's to not render nametags on version 1.7.10

**Resourcepacks**

- `1.8-family` (fix) Fixed an issue causing scroll to not work properly in the resource pack list on version 1.7.10

**Shulker Preview**

- `1.8-family` (fix) Fixed an issue causing item stack counts to render through items

**Tab Editor**

- `1.8-family` (fix) Fixed an issue causing logos to not appear on servers that send custom tab entries for usernames

**Titles**

- `1.8-family` (fix) Fixed an issue causing titles to not fade in/out when rendering
- `1.8.9` (fix) Fixed an issue causing titles to render when the mod was disabled on versions 1.7.10, 1.8.9, & 1.12.2

### 2023-11-28 23:59 · v2.11.4-2348 · game · 2 entries


**Item Physics**

- `1.8.9` (fix) Fixed an issue causing the mod to not function on version 1.8.9 when using the Forge module

**Networking**

- `1.8-family` (fix) Fixed an issue causing increased latency on version 1.7.10

### 2023-12-04 15:59 · v2.11.7-2349 · game · 10 entries


**Apollo**

- `1.8-family` (feature) Added support for live chat messages
- `1.8-family` (fix) Fixed an issue causing errors with the teammate module
- `1.8-family` (fix) Fixed an issue causing server options to keep their state when leaving/switching servers

**Color Saturation**

- `1.8-family` (fix) Fixed an issue causing a delay when re-applying the Color Saturation if Menu Blur was enabled

**Fabric**

- `1.8-family` (fix) Fixed an issue causing custom payload packets to not function properly

**Friends**

- `1.8-family` (fix) Fixed an issue causing friend requests to be duplicated under certain conditions

**Main Menu**

- `newer-only` (fix) Fixed an issue causing the Main Menu music to not play on versions 1.19.3+

**Noxesium**

- `1.8-family` (fix) Fixed an issue causing Noxesium to not be detected on MCC Island

**Performance**

- `1.8.9` (fix) Fixed an issue causing Lazy Chunk Loading to not function properly on version 1.8.9

**Quick Play**

- `newer-only` (fix) Fixed an issue causing quick play from the launcher to not function properly on version 1.20.1

### 2023-12-06 15:59 · v2.12.0-2349 · game · 9 entries


**Coordinates**

- `1.8-family` (fix) Fixed an issue causing custom biomes not being detected on the HUD mod

**Forge Module**

- `1.8-family` (fix) Fixed an issue causing the client to freeze when leaving singleplayer worlds on the Forge Module

**Hosted Worlds**

- `other` (fix) Fixed an issue causing the legacy enchanting server rule to crash user's clients when enchanting
- `newer-only` (fix) Fixed an issue causing users to crash when hosting a world on version 1.20.3

**Minecraft 1.20.3**

- `newer-only` (note) Added Lunar Client support for Minecraft version 1.20.3

**Mod Loading**

- `1.8-family` (note) Added basic support for loading 3rd party Fabric mods into Lunar Client Lunar Client's mods folder is located at: C:\Users\%name%\.lunarclient\offline\multiver\mods

**Resourcepacks**

- `newer-only` (fix) Fixed an issue causing resource packs to not show up in the list on version 1.20.3

**Scoreboard**

- `newer-only` (fix) Fixed an issue causing the scoreboard to be completely empty on version 1.20.3

**Skin Changer**

- `newer-only` (fix) Fixed an issue causing the preview and profile to not refresh properly on versions 1.20.2+

### 2023-12-07 15:59 · v2.12.1-2349 · game · 11 entries


**Apollo**

- `1.8.9` (fix) Added Client Combat Module for servers to control the miss penalty on version 1.8.9

**Bossbar**

- `newer-only` (fix) Fixed an issue causing the health to not decrease properly on versions 1.20.2 & 1.20.3

**Coordinates**

- `1.8-family` (fix) Fixed an issue causing biomes to display "Unknown" when on servers with custom biomes

**Fabric Module**

- `1.8-family` (fix) Fixed an issue causing 3rd party mods that touch nametags not accounting for the Lunar Client icon
- `newer-only` (fix) Fixed an issue causing resource packs to not display properly on versions 1.20.2 & 1.20.3

**Forge Module**

- `1.8-family` (fix) Fixed an issue causing the client to crash when joining a singleplayer world

**Hit Color**

- `1.8-family` (fix) Fixed an issue causing your screen to change to the hit color when attacking someone that is emoting

**Minecraft 1.20.4**

- `newer-only` (new version) Added Lunar Client support for Minecraft version 1.20.4

**UI**

- `1.8-family` (fix) Fixed an issue causing the pixels of buttons, icons, and boxes to be slightly misaligned at small resolutions

**Weather Changer**

- `1.8-family` (fix) Fixed an issue causing weather sounds to be completely disabled even when the mod is toggled off

**macOS**

- `1.8-family` (fix) Fixed an issue causing the crash error popup to not appear on macOS

### 2023-12-11 15:59 · v2.12.2-2350 · game · 2 entries


**Fabric Module**

- `newer-only` (new version) Added support for Sodium and Iris on version 1.20.3 & 1.20.4
- `newer-only` (fix) Fixed an issue causing custom payloads to not be sent on version 1.20.2+

### 2023-12-18 15:59 · v2.12.3-2351 · game · 11 entries


**Apollo**

- `1.8-family` (improvement) Adjusted the Disabled Mod notifications into one singular notification that lists all mods that the server disabled

**Auto Text Hotkey**

- `newer-only` (fix) Fixed an issue causing commands to not send properly on 1.19+

**Chat**

- `1.8-family` (improvement) Adjusted the chat input field so it doesn't clear when going in and out of fullscreen

**Coordinates**

- `1.8-family` (improvement) Added support for custom biomes on servers to be translatable

**Entity Glow**

- `1.8-family` (feature) Backported support for Entity Glowing on version 1.7.10

**Fabric Module**

- `newer-only` (new version) Bumped Fabric API to 0.91.2 on 1.20.4
- `newer-only` (new version) Bumped Iris to 1.6.14 on 1.20.2+

**Forge Module**

- `1.8.9` (fix) Fixed an issue causing users to crash when loading a world from a different version on 1.8.9

**Main Menu**

- `1.8-family` (fix) Fixed an issue causing Christmas theme elements to not appear sometimes

**Waypoints**

- `1.8-family` (fix) Fixed an issue causing dimensions to be translated incorrectly
- `1.8-family` (fix) Fixed an issue causing waypoints to not appear in custom world dimensions

### 2023-12-31 00:00 · V3.2.0 · launcher · 13 entries


**Authentication**

- `launcher` (improvement) Added an improved reconnect mechanism when Lunar Client services are deploying updates which is intended to be more reliable and provide less strain on our own systems.
- `launcher` (improvement) Added more logging to help support staff diagnose authentication issues.

**Log Uploads**

- `launcher` (improvement) Added a loading state to the Upload button to indicate that it is in progress.
- `launcher` (fix) Prevent non-authenticated users from upload their crash logs.

**Miscellaneous**

- `launcher` (improvement) Added mechanism for certain user groups to be exempt from promotions.
- `launcher` (fix) Fixed a few race conditions with the Natives step in the Launch process.
- `launcher` (fix) Fixed handling corrupted contents in our various configuration files.
- `launcher` (fix) Fixed telemetry library flagging various antivirus' on Windows.
- `launcher` (fix) Fixed the automatic launch crash solution modal sometimes not showing up.
- `launcher` (fix) Fixed user connectivity issues causing the launch button to say "Loading..." and remain green.
- `launcher` (improvement) Improved various mechanisms within both our module system and launch processes to allow loading of third-party Modpacks through Modrinth.
- `launcher` (improvement) Update Bisect branding on Servers Page.

**Modpack Support**

- `launcher` (note) We have undertaken the initial steps to allow third-party Modpacks to be installed and played through the Lunar Client Launcher with the help of our friends over at Modrinth. Modrinth is an expansive platform for creators to publish their Mods, Plugins, Shaders, and most importantly, Modpacks. Our initial implementation will be a list of curated Modpacks which have been extensively tested and validated to work with Lunar Client. At the moment, you can play the Hoplite for Lunar Client Modpack which is a tailor-made list of popular mods to enhance your gameplay experience on the Hoplite server, including in-game proximity voice chat (using Simple Voice Chat)!

## 2024

### 2024-01-01 15:59 · v2.12.4-2401 · game · 9 entries


**Apollo**

- `1.8-family` (feature) Added support for Adventure in Apollo Notifications
- `1.8-family` (feature) Added support for Apollo's Glow Module
- `1.8-family` (feature) Added support to handle world names for Waypoints and other things

**Armor Status**

- `1.8-family` (improvement) Added all arrow types to show the amount of arrows you actually have when using a bow

**Chat**

- `1.8-family` (fix) Fixed an issue where the input field opacity slider wasn't functioning properly

**Fabric Module**

- `1.8-family` (fix) Fixed an issue causing water to behave like it's not there at all

**Pack Display**

- `1.8-family` (fix) Fixed an issue causing the game to error out when the pack icon was missing from the selected resourcepack

**Skyblock**

- `1.8-family` (new version) Bumped NEU to version 2.1.1+e576ed7

**Zoom**

- `1.8-family` (feature) Added a new option to adjust camera sensitivity while zoomed

### 2024-01-03 15:59 · v2.12.5-2401 · game · 2 entries


**Apollo**

- `1.8-family` (fix) Fixed an issue causing Mod Disabled notifications to play each time you switched servers on a network

**Block Outline**

- `1.8-family` (fix) Fixed an issue causing block outlines to affect hit box outlines on version 1.7.10

### 2024-01-12 15:59 · v2.13.0-2402 · game · 11 entries


**Apollo**

- `1.8-family` (improvement) Added support for setting the Title's scale in the Title Module
- `1.8-family` (improvement) Added the ability to mix legacy fields with the new adventure fields for notifications

**Borderless Fullscreen**

- `1.8-family` (fix) Fixed an issue causing borderless fullscreen to not function properly on modern

**Hitbox**

- `1.8-family` (improvement) Removed the Eye Height box on modern versions when the Look Vector option is toggled off

**Hosted Worlds**

- `other` (improvement) Adjusted the invite button's color to gray when a friend has already been invited to the world
- `other` (fix) Fixed an issue where players were unable to rejoin a world after cancelling mid-join
- `other` (fix) Fixed offline players not saving when you quit a hosted world
- `other` (fix) Fixed players not showing up in the hosted worlds player list when they are out of render distance

**Hypixel Skyblock**

- `1.8-family` (note) Added a brand new mod for Hypixel Skyblock that has a variety of quality of life features. Some of these features include:

**Main Menu**

- `1.8-family` (fix) Fixed an issue causing the splash screen to be misaligned on modern
- `1.8-family` (fix) Removed the startup Mojang resource loading screen on modern versions

### 2024-01-13 15:59 · v2.13.1-2402 · game · 4 entries


**Hypixel Skyblock**

- `1.8-family` (fix) Fixed a crash when loading a Dungeon map that is empty

**Main Menu**

- `1.8-family` (fix) Fixed a crash caused by loading the Bedrock theme before Minecraft is done loading
- `1.8-family` (fix) Fixed an issue where the loading splash screen wasn't using the set theme
- `1.8-family` (fix) Fixed an issue where the text for Store button in the Bedrock theme was empty

### 2024-01-13 15:59 · v2.13.2-2402 · game · 1 entries


**Toolchain**

- `newer-only` (fix) Fixed an issue preventing version 1.18.2 from launching

### 2024-01-16 15:59 · v2.13.3-2403 · game · 9 entries


**Apollo**

- `1.8-family` (feature) Added a new module called Packet Enrichment, this module provides servers with additional information about already existing packets and/or adds additional packets to provide extra information about a player. More information can be found here .
- `1.8-family` (feature) Added support for custom model data for cooldowns mod
- `1.8-family` (feature) Added support to interpolate the scale of titles
- `newer-only` (fix) Fixed an issue preventing Apollo from functioning on versions 1.19.1-1.20.1
- `1.8-family` (fix) Fixed an issue where beams sent by Apollo were being rendered incorrectly on Fabric

**Toolchain**

- `1.8-family` (fix) Fixed an issue causing in-game messages to not be printed in your log files

**Waypoints**

- `1.8-family` (fix) Fixed an issue where the Add Waypoint button would overlap with the waypoint entries when the world selection buttons were hidden
- `1.8-family` (fix) Fixed an issue where the world selection would not work at all in singleplayer
- `1.8-family` (fix) Fixed an issue with the hide/show/save/delete buttons were not working properly when scrolled down

### 2024-01-17 15:59 · v2.13.4-2403 · game · 2 entries


**Apollo**

- `1.8-family` (fix) Fixed an issue where if a server sent a null value for a mod option, it wouldn't reset the option to it's original value

**Singleplayer**

- `1.8-family` (fix) Fixed an issue causing users to crash when typing on singleplayer

### 2024-01-17 00:00 · V3.2.1 · launcher · 3 entries


**Friends**

- `launcher` (feature) Added the ability to see when your friends are playing certain modpacks

**Modpacks**

- `launcher` (feature) Added support for updating modpacks with a new indicator letting you know an update is available
- `launcher` (feature) Added the ability to switch the modpack's version

### 2024-01-18 15:59 · v2.13.5-2403 · game · 1 entries


**Apollo**

- `1.8-family` (fix) Fixed an issue causing Staff Mod to spam errors

### 2024-01-21 15:59 · v2.13.6-2404 · game · 5 entries


**Apollo**

- `1.8-family` (fix) Fixed an issue causing "unknown custom payload" to be spammed in console
- `1.8.9` (fix) Fixed an issue preventing Apollo from functioning properly on versions 1.8.9 & 1.12.2

**Block Outline**

- `1.8-family` (improvement) Completely rewrote Block Outline Mod to support many new features & options

**Replay Mod**

- `newer-only` (new version) Added support for Replay Mod on version 1.20.2 & 1.20.4
- `1.8-family` (new version) Bumped Replay Mod to version 2.6.14 on all versions

### 2024-01-25 15:59 · v2.13.7-2404 · game · 6 entries


**Apollo**

- `1.8-family` (fix) Fixed an issue causing Packet Enrichment to crash player's games when attacking another player

**Cosmetics**

- `1.8-family` (fix) Fixed a memory leak when encountering players with custom cosmetic settings

**Direction HUD**

- `1.8-family` (fix) Fixed an issue where your skin wouldn't update when your are nicked
- `1.8-family` (improvement) Improved performance when rendering teammate heads

**Nick Hider**

- `1.8-family` (fix) Fixed an issue where your name wouldn't update when switching profiles

**WAILA**

- `1.8-family` (fix) Fixed an issue where nicked players on Hypixel would show up as NPC

### 2024-01-30 15:59 · v3.2.2 · launcher · 3 entries


**Accounts**

- `launcher` (fix) Fixed an issue where you could sign into the same account twice

**Modpacks**

- `launcher` (feature) Added indicators when new versions are available for individual mods
- `launcher` (fix) Fixed an issue where mods that were under an organization wouldn't show it's author in the list

### 2024-02-01 15:59 · v2.13.8-2405 · game · 4 entries


**Apollo**

- `1.8-family` (fix) Fixed an issue where cancelling while connecting to a server with disabled mods would keep those disabled mods on different servers

**Toggle Sprint/Sneak**

- `1.8-family` (fix) Fixed an issue where the fly boost would be reset if the server updated player capabilities while flying

**Toolchain**

- `1.8-family` (improvement) Added the ability for users to adjust the fabric-loader version Lunar is using
- `1.8-family` (new version) Updated fabric-loader to version 0.15.6

### 2024-02-09 15:59 · v3.2.3 · launcher · 3 entries


**Authentication**

- `launcher` (improvement) Rewrote Microsoft Authentication entirely to fix numerous issues when trying to sign in

**Modpacks**

- `launcher` (improvement) Added better profile support when updating your modpacks
- `launcher` (improvement) Added support for your external mods to copy over between modpack updates

### 2024-02-11 15:59 · v2.13.9-2406 · game · 9 entries


**Apollo**

- `1.8-family` (fix) Fixed an issue causing the glow on legacy to behave incorrectly with fast render
- `1.8-family` (fix) Fixed an issue where events were being re-registered every time you tried to disable a force-enabled mod

**Cooldowns**

- `1.8-family` (fix) Fixed an issue preventing the cooldowns to render on the HUD if it was sent from a server

**Hypixel Skyblock**

- `1.8-family` (feature) Added Correct Livid Solver, this solver will highlight the correct Livid with a box and hide the nametags of the incorrect Livid
- `1.8-family` (feature) Added a HUD mod to show the Livid's health
- `1.8-family` (improvement) Added an option to only render the HUD mods while on Hypixel Skyblock

**Main Menu**

- `1.8-family` (fix) Fixed an issue where a small splash image would render in the bottom left corner

**Ping**

- `1.8-family` (feature) Added the ability to render the player's ping in their nametags
- `1.8-family` (improvement) Adjusted the HUD mod to be a child mod inside the mod's settings instead of always on by default

### 2024-02-22 15:59 · v2.14.0-2408 · game · 16 entries


**Apollo**

- `1.8-family` (improvement) Adjusted the look of when a mod is force enabled/disabled by the server
- `1.8-family` (fix) Fixed an issue causing Item Stack Icons to not work as expected

**General Settings**

- `1.8-family` (feature) Added a new option Keep Inventory Centered , this option keeps the inventory centered when accessing the Recipe Book & prevents Potion Effects from shifting the inventory
- `1.8-family` (improvement) Added support for Lazy Chunk Loading on modern versions
- `1.8-family` (improvement) Moved the option to hide Lunar logos in Nametags and Tab to General Settings

**Glint Colorizer**

- `1.8-family` (feature) Added support for Glint Colorizer on all versions

**Horse Stats**

- `1.8-family` (note) Added a new mod that displays the stats of the tamed horse/mule you are currently riding

**Hypixel Bedwars**

- `1.8-family` (feature) Added support for Hypixel Bedwars mod on all versions except 1.7.10

**Hypixel Skyblock**

- `1.8-family` (feature) Added a host of features intended to make completing Voidgloom Slayer easier/more enjoyable:
- `1.8-family` (fix) Fixed an issue causing some of the HUD mods to appear in HUD Layout when the mod is disabled

**Main Menu**

- `1.8-family` (fix) Fixed an issue causing the panorama to be blurry when Fast Render is enabled

**Ping**

- `1.8-family` (fix) Fixed an issue causing the lunar logo in the nametag to appear darker on Sodium
- `1.8-family` (fix) Fixed an issue causing the ping nametag to render when ping isn't available

**Potion Effects**

- `1.8-family` (improvement) Adjusted the way Excluded Potion Effect options were created so potions in newer versions are shown

**Shiny Pots**

- `1.8-family` (fix) Fixed an issue preventing Shiny Pots from rendering properly on modern

**Tab Editor**

- `1.8-family` (fix) Fixed an issue causing the Lunar Logo and Highlight Nametag option to not render properly on version 1.7.10

### 2024-02-26 15:59 · v2.14.1-2408 · game · 3 entries


**1.7 Visuals**

- `newer-only` (fix) Fixed an issue causing 1.7 Visuals to be registered on 1.12 causing weird behavior

**Bossbar**

- `1.8-family` (improvement) Adjusted the default position of the HUD mod to match Vanilla Minecraft

**Cosmetics**

- `1.8-family` (fix) Fixed an issue causing live cosmetic updates to not work on 1.7.10

### 2024-02-28 15:59 · v2.14.3-2409 · game · 2 entries


**Authentication**

- `1.8-family` (fix) Fixed an issue preventing users from signing in

**Cosmetics**

- `1.8-family` (fix) Fixed an issue causing performance loss when rendering pets or suits

### 2024-03-04 23:59 · v2.14.4-2410 · game · 8 entries


**Cosmetics**

- `1.8-family` (improvement) Optimized animated model-based cosmetics on all versions
- `newer-only` (improvement) Optimized non-animated model-based cosmetics on modern versions (1.16.5+)

**Friends**

- `1.8-family` (improvement) Added support for showing the game your friend is playing on certain servers

**OptiFine**

- `newer-only` (fix) Fixed an issue causing custom item textures to not function properly on version 1.12.2

**Raw Mouse Input**

- `1.8.9` (note) Added an option for Raw Mouse Input on versions 1.7.10, 1.8.9, & 1.12.2 (Windows Only)

**Settings**

- `1.8-family` (fix) Fixed an issue causing settings to reset or crash user's clients under certain circumstances

**Shiny Pots**

- `newer-only` (fix) Fixed a rendering issue when Shiny Pots were enabled on versions 1.16.5+

**Waypoints**

- `1.8-family` (fix) Fixed an issue causing newly created waypoints to not be set in the correct world/dimension

### 2024-03-13 23:59 · v2.14.5-2411 · game · 11 entries


**Apollo**

- `1.8-family` (feature) Added a new module that allows servers to interact with the Nick Hider mod
- `1.8-family` (fix) Fixed an issue preventing servers from hiding the torso in the Limb Module

**Bossbar**

- `1.8-family` (fix) Fixed an issue where the default position of the Boss Bar wasn't completely matching Vanilla

**Cosmetics**

- `1.8-family` (fix) Fixed an issue causing cosmetics to appear dark when Fast Render is enabled

**Nick Hider**

- `1.8-family` (fix) Fixed an issue causing parts of Nick Hider to run even when the mod was disabled

**NotEnoughUpdates**

- `1.8-family` (new version) Updated NEU to version 2.1.1+191bf59

**Resourcepack List**

- `newer-only` (fix) Fixed an issue where the Lunar Client assets resourcepack was appearing in the equipped section on versions 1.16.5+

**Settings/Controls**

- `1.8-family` (fix) Fixed an issue causing Auto Jump to get disabled after every new launch
- `1.8-family` (fix) Fixed an issue causing Minecraft keybinds to not be properly synced with the equivalent Lunar keybinds
- `1.8-family` (fix) Fixed an issue causing the Zoom keybind to reset when switching between OptiFine -> Non-OptiFine

**SkyblockAddons**

- `1.8-family` (fix) Fixed an issue preventing users from moving HUD mods from SBA

### 2024-03-18 05:00 · V3.2.4 · launcher · 19 entries


**Error Reporting**

- `launcher` (feature) Added actionable solutions when certain Game crashes are triggered
- `launcher` (feature) Added the ability for users to manually upload their logs via the Settings page
- `launcher` (fix) Fixed missing language keys spamming the error reporting tool
- `launcher` (fix) Fixed the entrypoint of our error reporting library to get more accurate insights to errors that are occurring
- `launcher` (fix) Improved logging around Authentication errors

**Miscellaneous**

- `launcher` (feature) Added a setting to select when you would like to receive updates that are in the process of being rolled out to a certain percentage of users
- `launcher` (feature) Added notifications for when your friends open a Hosted World or you receive and invitation to one
- `launcher` (improvement) Discord Rich Presence will now include more enriched data about the player's state on various Multiplayer Servers
- `launcher` (feature) Linux users will now see a button on the Settings page to generate a dedicated desktop icon to enable the use of Deep Links within the Launcher

**Modpacks**

- `launcher` (fix) Fixed creating Fabric mod directories for versions with no Fabric support
- `launcher` (fix) Fixed issues with 'Update Available' badge when multiple Modpacks were present
- `launcher` (fix) Fixed miscellaneous issues with Modpack selection via the context menu
- `launcher` (fix) Fixed selected Modpack not maintaining selection upon relaunch of Launcher
- `launcher` (fix) Modules that have been renamed will now revert to the best available default instead of preventing you from launching the Game
- `launcher` (improvement) Optimized outbound requests when checking Modpack states
- `launcher` (feature) Users can now override specific launch settings per-modpack including the allocated memory, game resolution, and loader version

**Updater**

- `launcher` (improvement) Optimized build size of Launcher (500% improvement) which should improve update times for all users
- `launcher` (improvement) Updated our Updater library which now includes support for differential downloads for macOS devices. Users on this operating system should experience faster and less resource-intensive updates for Launcher builds.
- `launcher` (improvement) Updated various build dependencies + implemented caching to improve speed of deployments

### 2024-03-31 05:00 · v2.14.6-2414 · game · 7 entries


**Apollo**

- `1.8-family` (improvement) Added culling to Borders and Beams sent by Apollo
- `newer-only` (fix) Fixed an issue causing custom payload handling to not work on version 1.12 Forge

**April Fools**

- `1.8-family` (feature) Added support for client-sided entities

**Cosmetics**

- `1.8-family` (improvement) Optimized various areas that handle GeckoLib animations (pets, suits, etc.)

**Hypixel Skyblock**

- `1.8-family` (fix) Fixed an issue causing the client to crash on Floor 7 boss room
- `1.8-family` (fix) Fixed an issue causing the dungeon map to not render properly

**Notifications**

- `1.8-family` (fix) Fixed an issue causing text to not wrap properly when sending long notifications

### 2024-04-01 23:59 · v2.14.7-2414 · game · 2 entries


**April Fools**

- `1.8-family` (feature) Added an option to disable April Fools features

**Main Menu**

- `1.8-family` (fix) Fixed an issue causing the client to crash when using Wynntils with the Bedrock theme

### 2024-04-06 23:59 · v2.14.8-2414 · game · 19 entries


**Anniversary**

- `1.8-family` (feature) Added a button to the main menu that takes you to our Anniversary Server
- `1.8-family` (feature) Added balloons to the main menu to celebrate our 5th birthday
- `1.8-family` (feature) Added particle effects when eating a cake
- `1.8-family` (feature) Added party hats to all Lunar Client logos in various UIs across the client

**Apollo**

- `1.8-family` (feature) Added SVG icon support for Cooldowns
- `1.8-family` (feature) Added support for Discord Rich Status Module
- `1.8-family` (fix) Fixed an issue causing server settings to reset when switching servers on the same proxy

**Fabric**

- `1.8-family` (fix) Fixed various issues causing certain mods to not load properly into Lunar Client

**Hypixel Skyblock**

- `1.8-family` (feature) Added options to prevent hearts or absorption hearts rendering on your HUD

**Internal 3rd Party Mods**

- `newer-only` (new version) Added Noxesium 1.2.0 to 1.20.3 & 1.20.4
- `newer-only` (new version) Bumped FerriteCore to 6.0.1 on 1.20.2 & 6.0.3 on 1.20.4
- `newer-only` (new version) Bumped Indium to 1.0.30 on 1.20.4
- `newer-only` (new version) Bumped Iris to 1.6.17 on 1.20.4
- `newer-only` (new version) Bumped Lithium to 0.12.1 on 1.20.3 & 1.20.4
- `newer-only` (new version) Bumped Sodium to 0.5.8 on 1.20.4

**Memory Usage**

- `1.8-family` (improvement) Added the ability to color the usage based on how much RAM you're using
- `1.8-family` (improvement) Added the ability to show the actual MB/GB usage on the HUD

**NotEnoughUpdates**

- `1.8-family` (new version) Bumped NEU to version 2.1.1+83deeb9

**Ping**

- `1.8-family` (improvement) Limited the ping nametag text field to 10 characters

### 2024-04-06 23:59 · v2.14.9-2414 · game · 1 entries


**Internal 3rd Party Mods**

- `1.8-family` (fix) Reverts 3rd party mod updates from 2.14.8 causing various modpack issues

### 2024-04-11 23:59 · v2.15.0-2415 · game · 7 entries


**Internal 3rd Party Mods**

- `newer-only` (new version) Added Noxesium 1.2.0 to 1.20.3 & 1.20.4
- `newer-only` (new version) Bumped FerriteCore to 6.0.1 on 1.20.2 & 6.0.3 on 1.20.4
- `newer-only` (new version) Bumped Indium to 1.0.30 on 1.20.4
- `newer-only` (new version) Bumped Iris to 1.6.17 on 1.20.4
- `newer-only` (new version) Bumped Lithium to 0.12.1 on 1.20.3 & 1.20.4
- `newer-only` (new version) Bumped Sodium to 0.5.8 on 1.20.4

**Skyblock**

- `1.8-family` (improvement) Adds the new Mineshaft location

### 2024-04-16 23:59 · v2.15.1-2416 · game · 5 entries


**Better Sounds**

- `1.8-family` (fix) Fixed an issue causing volume levels to reset after every launch

**Cosmetics**

- `1.8-family` (feature) Added support to render your cloaks on Elytras

**Emotes**

- `1.8-family` (improvement) Enabled the simplified emote model by default to improve performance

**Hypixel Bedwars**

- `1.8-family` (fix) Fixed an issue causing the mod to not appear when on Bedwars

**Ping**

- `1.8-family` (improvement) Adjusted the default color of the "Ping:" prefix to not be as dark

### 2024-04-19 01:21 · v3.2.5 · launcher · 16 entries


**Miscellaneous**

- `launcher` (feature) Added a setting to allow for automatic log uploads upon a Game crash. This setting can also be adjusted through the main Settings page of the Launcher.
- `launcher` (improvement) Added identifiers for Launcher Updater requests to help with future progressive rollouts
- `launcher` (improvement) Better logging mechanisms around core functionality, with critical process events now being correctly recorded.
- `launcher` (improvement) Improved various elements of our caching mechanism for requests to various Lunar Client Services

**Modpacks**

- `launcher` (improvement) Added a caching layer to the Mods list within a Modpack which should result in a more fluid experience across several different sessions
- `launcher` (feature) Added a context menu for each Mod on the Modpack page with different actionable options
- `launcher` (improvement) Added a default icon for Authors/Organizations with no icon set on Modrinth
- `launcher` (improvement) Added a modal when attempting to launch a Modpack that has a pending update available. Users can select to ignore this warning just for the single launch or for the entire Modpack.
- `launcher` (feature) Added a search bar to the Mods list within a Modpack to be able to search both Mod names and Mod authors
- `launcher` (fix) Fixed Modpacks with Modrinth Organizations opening to the incorrect URL
- `launcher` (fix) Fixed order of Modpacks being random each Launcher restart
- `launcher` (improvement) Improved the way that Fabric conflicts are displayed, with more accurate versions and a list of all the items that need to be addressed in the tooltip.

**Social**

- `launcher` (fix) Fixed certain non-english characters being prevented from being included chatbox
- `launcher` (fix) Fixed chatbox being completely blank when attempting to message another user
- `launcher` (fix) Fixed desync with messages between friends if some messages where sent from the Game as opposed to purely in the Launcher
- `launcher` (fix) Fixed friend sorting options being invisible

### 2024-04-29 04:34 · v3.2.6 · launcher · 2 entries


**Friend Logos + Statuses**

- `launcher` (improvement) Adds your friends Lunar Client rank to the friends list alongside their status if they are Online, Away, or on Do not disturb!

**Versions**

- `launcher` (improvement) Changed the subversion selection to be a dropdown instead of the previous grid to allow for more than six version being present.

### 2024-05-03 01:21 · v2.15.2-2318 · game · 8 entries


**Accounts**

- `newer-only` (fix) Fixed an issue causing the game to crash when pressing the multiplayer button while signed out (1.20+)

**Chat**

- `1.8-family` (improvement) Cleaned up Chat Mod settings for better UX
- `newer-only` (fix) Fixed an issue causing Hover Image to not function properly on versions 1.20+

**Fabric**

- `newer-only` (feature) Added Fabric support to 1.20.5
- `1.8-family` (new version) Updated Fabric Loader to 0.15.10

**Hypixel Skyblock**

- `1.8-family` (feature) Added a HUD mod to display the contents of your Quiver

**Keybinds**

- `1.8-family` (improvement) Added missing Keybinds (Page Up, Page Down, & Print Screen)

**Minecraft 1.20.5 & 1.20.6**

- `newer-only` (note) Added Lunar Client support for Minecraft versions 1.20.5 & 1.20.6

### 2024-05-08 01:21 · v2.15.3-2319 · game · 8 entries


**Cosmetics**

- `newer-only` (fix) Fixed an issue causing the client to crash when rendering a GeckoLib-based cosmetic in the Cosmetics Locker (1.20+)

**Fabric**

- `1.8-family` (improvement) Completely reworked how we download Fabric for added stability

**Hypixel Skyblock**

- `1.8-family` (fix) Fixed an issue causing Item Rarity Backgrounds to not render correctly

**Potion Effects**

- `1.8-family` (fix) Fixed an issue causing potion amplifiers greater than 10 to render incorrectly on the HUD

**Version 1.20.5 & 1.20.6**

- `1.8-family` (fix) Fixed an issue causing Cosmetics to have improper lighting
- `1.8-family` (fix) Fixed an issue causing Minimal View Bobbing to not function correctly
- `1.8-family` (fix) Fixed an issue causing beacon beams from Apollo to render incorrectly
- `1.8-family` (fix) Fixed an issue causing stats counter to never reset

### 2024-05-10 04:34 · v3.2.7 · launcher · 6 entries


**Administrator**

- `launcher` (improvement) Added a notification when running Lunar Client as Administrator (not recommended)
- `launcher` (fix) Fixed an issue causing the JRE to have incorrect permissions when running in administrator

**Authentication**

- `launcher` (improvement) Added a popup notification whenever a user tries to sign in from a region-banned country
- `launcher` (fix) Fixed an issue causing the Microsoft Authentication process to fail under certain conditions

**Logs**

- `launcher` (improvement) Adjusted the button for uploading your logs and moved it under the Resources section

**Modpacks**

- `launcher` (improvement) Added more logging around Modpack merging

### 2024-05-17 01:21 · v2.15.4-2320 · game · 10 entries


**Apollo**

- `1.8-family` (fix) Fixed an issue causing border collisions to not function properly when using Lithium

**Chat**

- `newer-only` (improvement) Fixed an issue causing Copy Chat to not function properly on 1.20.5+

**Clock**

- `1.8-family` (improvement) Added the ability to toggle the AM/PM suffix in the HUD mod

**Fabric**

- `newer-only` (feature) Added Fabric support for 1.20.6
- `newer-only` (feature) Added Sodium , Iris , & Noxesium to 1.20.6
- `newer-only` (fix) Fixed an issue causing singleplayer worlds to not load on 1.20.3

**Keystrokes**

- `1.8-family` (improvement) Fixed an issue causing keystrokes to not change the HUD when changing your movement key binds

**Ping**

- `1.8-family` (improvement) Added the ability to toggle the ping suffix on the HUD mod

**Raw Input**

- `1.8-family` (improvement) Added Trackpad Support

**Tooltips**

- `1.8-family` (improvement) Adjusted the way tooltips are rendered to match vanilla Minecraft

### 2024-05-20 03:58 · v3.2.8 · launcher · 7 entries


**Misc**

- `launcher` (fix) Fixed an issue where the autolaunch registry key was not being unregistered up properly upon uninstall, causing an empty Launcher to open upon subsequent startups
- `launcher` (improvement) Implemented changes to our connection checker which will now retry authentication if the Launcher was started without an internet connection (frequent on lower end machines upon OS startup)
- `launcher` (improvement) Optimized the window generation, only creating windows that are actually needed (should reduce RAM from idle renderers)

**Modpacks**

- `launcher` (improvement) Added support for falling back to a previously installed version when a newer modpack version doesn't exist anymore on Modrinth
- `launcher` (fix) Fixed an issue causing the sorting options for Modpacks to not function correctly

**Notifications**

- `launcher` (feature) Added the ability for notifications to be dismissed prior to them expiring

**Versions**

- `launcher` (feature) Added a settings menu for Lunar Client versions that allows you to see mods, settings, and gallery similar to modpacks

### 2024-05-22 10:00 · v3.2.9 · launcher · 3 entries


**Application**

- `launcher` (improvement) Added proper identifiers for internal Launcher windows
- `launcher` (fix) Fixed an issue where cold starts on Windows would cause the main Launcher window to not spawn due to some performance optimizations introduced in the previous update

**Discord Rich Presence**

- `launcher` (improvement) Added the ability to set the current and max team size through the Apollo API so that it is visible within a user's Discord Rich Presence. If you wish to utilize this feature and many more, check out the Rich Presence module on the Lunar Client Developer's site .

### 2024-05-25 10:00 · v2.15.5-2421 · game · 10 entries


**Apollo**

- `1.8-family` (improvement) Added support for Glint Module, adding the ability to add any colored glint to any item

**Cosmetics**

- `1.8-family` (improvement) Added support for all hats & body cosmetics to render while emoting

**Emotes**

- `1.8-family` (improvement) Fixed an issue causing the Make It Rain emote to not spawn its particles

**FOV**

- `1.8-family` (fix) Fixed an issue causing the FOV slider to not function properly when the Zoom mod was disabled

**Fabric**

- `newer-only` (new version) Added Lithium and FerriteCore to 1.20.5 & 1.20.6
- `1.8-family` (new version) Bumped Fabric Loader to 0.15.11
- `newer-only` (fix) Fixed an issue causing third party mods using the Java 21 compatibility level to not load properly on 1.20.5+
- `newer-only` (fix) Fixed an issue causing vanilla world border collisions to not function properly (1.18+)

**Hypixel Mods**

- `1.8-family` (fix) Fixed an issue causing certain Hypixel Mods to not auto-enable when joining through various IP variants

**Stopwatch**

- `1.8-family` (fix) Fixed an issue causing the stopwatch to cap out at 60 seconds when set to the seconds mode

### 2024-05-28 10:00 · v2.15.6-2422 · game · 5 entries


**Apollo**

- `1.8-family` (fix) Fixed an issue where titles weren't respecting the vanilla title duration behavior

**Dependencies**

- `1.8-family` (improvement) Added more logging when downloading an upstream dependency fails

**Hypixel Bedwars & Quickplay**

- `1.8-family` (improvement) Added more logging around when a download from our API fails
- `1.8-family` (improvement) Improved the stability of downloading Hypixel gamemodes and Bedwars data from our API

**Screenshot Uploader**

- `1.8-family` (fix) Fixed an issue causing uploading screenshots to Imgur to not function

### 2024-06-07 10:00 · v3.2.10 · launcher · 6 entries


**Authentication**

- `launcher` (improvement) Added notifications when you are being rate limited by Microsoft when trying to sign-in
- `launcher` (fix) Fixed various issues when trying to sign into your Microsoft account through the Launcher

**Java**

- `launcher` (fix) Fixed an issue causing files to remain open/linked when downloading Java resulting in EPERM errors when trying to launch

**Logs**

- `launcher` (improvement) Added an error notification when trying to upload logs while not signed in

**Translations**

- `launcher` (improvement) Added more translations for the various languages we support
- `launcher` (fix) Fixed responsiveness in various areas when using certain languages

### 2024-06-09 10:00 · v2.15.7-2424 · game · 7 entries


**Cosmetics**

- `1.8-family` (fix) Fixed an issue causing Pets to play the wrong animation when in the Cosmetics Locker

**Emotes**

- `1.8-family` (improvement) Added support for regular wings to render while emoting

**Fabric**

- `newer-only` (fix) Fixed an issue causing the client to crash when a raid starts on 1.20.5 & 1.20.6

**Hypixel Mods**

- `1.8-family` (feature) Added the ability to change Level Head to display BedWars or SkyWars levels

**Hypixel Skyblock**

- `1.8-family` (feature) Added Dungeon Secret Waypoints
- `1.8-family` (feature) Added a timer for the duration of the Voidgloom Radiation Phase
- `1.8-family` (fix) Fixed an issue causing Dungeon Map to not check location properly

### 2024-06-24 10:00 · v3.2.11 · launcher · 7 entries


**Logs**

- `launcher` (feature) Made it so the LCID is automatically copied to your clipboard when experiencing a crash or launch error (for support)

**Modpacks**

- `launcher` (feature) Added the ability to add your own name, description, background, icon, & more to detached user modpacks
- `launcher` (feature) Added the ability to detach modrinth modpacks to allow for user customizability
- `launcher` (improvement) Added the option to uninstall mods when viewed in a Lunar Client version

**Notifications**

- `launcher` (fix) Fixed an issue that made the launcher window focus/open when a toast notification appeared

**Window**

- `launcher` (feature) Added a Top Bar to the Launcher's Window that has various features such as: Player Count, Breadcrumbs, Social Links, & more!
- `launcher` (feature) Added the ability to minimize and maximize the Launcher's Window

### 2024-06-28 10:00 · v2.16.0-2426 · game · 11 entries


**Fabric**

- `newer-only` (new version) Added Fabric support for Minecraft version 1.21
- `newer-only` (new version) Added Sodium , Iris , & FerriteCore to 1.21

**Hosted Worlds**

- `other` (feature) Added a new privacy option called EVERYONE , this option allows non-LC players to join
- `other` (feature) Added the ability for non-Lunar Client players to connect to a Hosted World via IP address ($USERNAME.lunarclient.world)

**Hypixel Bedwars**

- `1.8-family` (improvement) Adjusted the way the client downloads & stores bed colors & height data for maps

**Hypixel Quickplay**

- `1.8-family` (improvement) Adjusted the way the client downloads & stores available games, images, & commands for Quickplay Menu

**Hypixel Skyblock**

- `1.8-family` (improvement) Added alerts when certain events occur during the Kuudra fight
- `1.8-family` (improvement) Adjusted the way the client downloads & stores Dungeon data

**Minecraft 1.21**

- `newer-only` (new version) Added Lunar Client support for Minecraft version 1.21

**Reach Display**

- `1.8-family` (improvement) Added support for dynamic reach values such as creative reach & reach attributes

**Screenshot Uploader**

- `1.8-family` (improvement) Created our own screenshot upload service instead of using Imgur (lunr.pics)

### 2024-07-10 10:00 · v2.16.1-2428 · game · 10 entries


**Apollo**

- `1.8-family` (fix) Fixed an issue causing certain Modules to send packets when they weren't enabled

**Cosmetics**

- `1.8-family` (improvement) Added the ability to adjust the height of Bandannas

**Hosted Worlds**

- `other` (improvement) Improved the time it takes to host and join a Hosted World

**Hypixel Skyblock**

- `1.8-family` (feature) Added outlines for Wither and Blood key doors in Dungeons
- `1.8-family` (feature) Added various Puzzle Solvers for Dungeons

**Minimap**

- `1.8-family` (fix) Fixed an issue causing entities to not render on the map in singleplayer

**Saturation**

- `1.8-family` (fix) Fixed an issue causing certain food's saturation levels to be incorrect

**Smart Disconnect**

- `1.8-family` (feature) Added Smart Disconnect on the Multiplayer button
- `1.8-family` (fix) Fixed an issue causing Smart Disconnect to not bring you to the correct screen
- `1.8-family` (fix) Fixed an issue causing Smart Disconnect to not remove Server Resource Packs

### 2024-07-16 10:00 · v2.16.2-2429 · game · 5 entries


**Apollo**

- `1.8-family` (fix) Fixed an issue causing HEX colors sent from Apollo to not be parsed properly

**Combo Counter**

- `newer-only` (fix) Fixed an issue causing Combo Counter to not function properly on 1.19+

**Memory**

- `1.8-family` (fix) Fixed a memory leak when using Motion Blur & Color Saturation at the same time

**Smart Disconnect**

- `1.8-family` (fix) Fixed an issue preventing the Multiplayer button from working when Smart Disconnect was toggled off

**Waypoints**

- `newer-only` (fix) Fixed an issue causing Waypoints to not render below y level 0 on 1.18.2+

### 2024-07-19 10:00 · v2.16.3-2429 · game · 4 entries


**Fabric**

- `newer-only` (new version) Bumped Fabric API to version 0.100.7 on 1.21

**Hosted Worlds**

- `other` (feature) Added support for Minecraft: Bedrock Edition players to be able to join Hosted Worlds via IP

**Hypixel Skyblock**

- `1.8-family` (fix) Fixed an issue causing the Tic Tac Toe Puzzle Solver to not function properly

**NotEnoughUpdates**

- `1.8-family` (new version) Bumped NEU to version 2.3.2

### 2024-07-29 10:00 · v2.16.4-2431 · game · 15 entries


**Apollo**

- `1.8-family` (fix) Fixed an issue where players were able to passthrough Apollo Borders
- `1.8-family` (fix) Fixed an issue with Borders not properly updating
- `1.8-family` (improvement) Optimized various collision checks & rendering with Apollo Borders
- `1.8-family` (improvement) Simplified Apollo Borders wall calculations

**Chat**

- `1.8-family` (fix) Fixed an issue causing chat timestamps to break various checks for chat

**Cooldowns**

- `1.8-family` (fix) Fixed an issue causing items with custom model data to not display correctly on the HUD

**Fabric**

- `1.8-family` (new version) Bumped Fabric Loader to 0.16.0
- `1.8-family` (fix) Fixed an issue causing the custom Fabric Loader version set in the Launcher to not be used

**Friends**

- `1.8-family` (fix) Fixed an issue causing friend's usernames to not appear in message notifications
- `1.8-family` (fix) Fixed an issue causing the client to crash when joining a friend's server or world while already loading into a server or world

**Hypixel Skyblock**

- `1.8-family` (feature) Added quality of life features for Farming: Added the ability to lock the camera Added a HUD mod to show the precise angle the player is looking at
- `1.8-family` (feature) Added various quality of life features for Hoppity's Chocolate Factory: Show stats as text next to GUI Highlight best purchase Highlight affordable purchase Show extra stats in tooltip Stray/golden rabbits alert Show levels as stack size Show rabbit collection next to GUI
- `1.8-family` (fix) Fixed an issue causing the Quiver HUD to not function properly

**Menu Blur**

- `1.8-family` (fix) Fixed an issue causing certain menus to not get the blur

**OptiFine**

- `newer-only` (new version) Added support for OptiFine on versions 1.20.2, 1.20.4, & 1.20.6

### 2024-08-02 10:00 · v3.2.12 · launcher · 8 entries


**Layout**

- `launcher` (feature) Adjusted the Launcher's layout to add room for Lunar+ callout

**Modpacks**

- `launcher` (feature) Added the ability for Modrinth modpacks to set different game versions
- `launcher` (fix) Fixed an issue causing the selected modpack version to not persist after launch
- `launcher` (improvement) Optimized the modpacks page by downscaling locally saved images

**Settings**

- `launcher` (feature) Added a new privacy setting allowing users to opt-out of Lunar Client analytics
- `launcher` (feature) Added a tooltip to Version & Modpack Settings showing users where you can customize both

**Top Bar**

- `launcher` (feature) Added the macOS traffic lights for resizing, minimizing, and exiting
- `launcher` (improvement) Increased the size of Exit, Minimize, and Maximize buttons on Windows & Linux

### 2024-08-05 10:00 · v2.16.5-2431 · game · 19 entries


**3rd Party Mods**

- `newer-only` (new version) Added Noxesium to version 1.21
- `newer-only` (fix) Fixed an issue causing Simple Voice Chat 's HUD icons to not render on version 1.21
- `newer-only` (fix) Fixed an issue preventing EMI from loading on version 1.21
- `newer-only` (fix) Fixed an issue preventing LambDynamicLights from loading on version 1.20.4
- `newer-only` (fix) Fixed an issue preventing Lithium from loading on 1.17.1
- `newer-only` (fix) Fixed an issue preventing Skyblocker from loading on version 1.20.6
- `newer-only` (fix) Fixed an issue preventing WorldEdit from working in singleplayer on 1.21
- `1.8-family` (fix) Fixed an issue preventing custom armor types to not work properly in Advanced Netherrite mod

**Chat**

- `1.8-family` (fix) Fixed an issue preventing users from opening the Profanity Filter file on Linux

**Fabric**

- `newer-only` (new version) Bumped Fabric API to 0.100.8 on 1.20.6 & 1.21

**Hosted Worlds**

- `other` (improvement) Added informational hints for each privacy setting that is selected

**Hypixel Mods**

- `1.8-family` (improvement) Added AutoGG support for Wool Wars

**Reconnect**

- `1.8-family` (fix) Fixed an issue causing the Reconnect Button to not function under certain circumstances

**Social**

- `1.8-family` (fix) Fixed an issue allowing users to send empty messages to their friends

**TNT Countdown**

- `1.8-family` (fix) Fixed an issue causing the countdown to be slightly off on Hypixel

**UI**

- `1.8-family` (improvement) Adjusted the width of sliders so they don't overlap with the text field
- `1.8-family` (fix) Fixed an issue causing tooltips on buttons to render when not hovering over the button

**Vignette**

- `newer-only` (fix) Fixed an issue causing vignette to not render on version 1.21

**Waypoints**

- `1.8-family` (improvement) Completely reworked the Add Waypoint from Chat feature: More Coordinate Patterns (X:100 Y:10 Z:100) Removed the option so it's on by default, without the need of Waypoints mod being enabled Fixed an issue preventing it from working on modern

### 2024-08-07 10:00 · v2.16.6-2432 · game · 3 entries


**3rd Party Mods**

- `newer-only` (fix) Fixed an issue that caused Xaero's Minimap to crash when joining a server on 1.21
- `newer-only` (fix) Fixed an issue that prevented BetterF3 from loading on 1.21

**Apollo**

- `1.8-family` (fix) Fixed an issue causing Apollo Borders to be off by 1

### 2024-08-10 10:00 · v2.16.7-2432 · game · 4 entries


**3rd Party Mods**

- `newer-only` (fix) Reverted the fix for WorldEdit not working in singleplayer on 1.21 (breaking Apollo)

**Apollo**

- `1.8-family` (fix) Fixed an issue causing Apollo to not detect players on Lunar Client

**Menu Blur**

- `newer-only` (feature) Added a smooth transition when enabling blur on 1.20.5+
- `1.8-family` (improvement) Optimized Menu Blur on all versions

### 2024-08-13 10:00 · v2.16.8-2433 · game · 5 entries


**Emotes**

- `newer-only` (fix) Fixed an issue causing armor to not render when emoting on 1.20.5+

**PvP Info**

- `newer-only` (fix) Fixed an issue causing the W Tap statistic to not function properly on 1.20.2+

**Server List**

- `1.8-family` (fix) Fixed an issue causing Pinned Servers to not keep their sort
- `1.8-family` (fix) Fixed an issue causing Pinned Servers to render multiple times

**UHC Overlay**

- `1.8-family` (feature) Added the ability to add & scale any item

### 2024-08-18 10:00 · v2.16.9-2434 · game · 12 entries


**3rd Party Mods**

- `newer-only` (fix) Fixed an issue causing Mod Menu to display a blank mod list (1.21+)
- `newer-only` (fix) Fixed an issue causing WorldEdit to not work when joining singleplayer (1.20.5+)

**Boss Bar**

- `1.8-family` (feature) Added options to Hide Health and Text
- `1.8-family` (improvement) Adjusted Boss Bar to revert back to Vanilla rendering when the mod is disabled

**Chat**

- `newer-only` (fix) Fixed an issue causing Unlimited Chat to not function properly on 1.20.5+

**Direction HUD**

- `1.8-family` (fix) Fixed an issue causing Direction HUD to render incorrectly while on Wynncraft

**Hypixel Skyblock**

- `1.8-family` (feature) Added an option to show the health of Sadan's Giants and Kuudra

**Scoreboard**

- `1.8-family` (feature) Added an option to Hide Scoreboard
- `1.8-family` (improvement) Adjusted Scoreboard to revert back to Vanilla rendering when the mod is disabled

**Tab**

- `1.8-family` (fix) Fixed an issue causing Tab List to not work when Tab Mod was disabled

**Titles**

- `1.8-family` (feature) Added an option to Hide Titles
- `1.8-family` (improvement) Adjusted Titles to revert back to Vanilla rendering when the mod is disabled

### 2024-08-31 10:00 · v2.17.0-2436 · game · 20 entries


**3rd Party Mod Updates**

- `newer-only` (new version) Added Noxesium 2.2.0 to versions 1.21 & 1.21.1
- `newer-only` (new version) Added support for FerriteCore on version 1.21.1
- `newer-only` (new version) Added support for Mod Menu 11.0.2 for versions 1.21 & 1.21.1
- `newer-only` (new version) Bumped Fabric API to 0.103.0 on version 1.21.1
- `newer-only` (new version) Bumped Fabric API to 0.92.2 on version 1.20.1
- `newer-only` (new version) Bumped Fabric API to 0.97.2 on version 1.20.4
- `newer-only` (new version) Bumped Indium to 1.0.35 on versions 1.21 & 1.21.1
- `newer-only` (new version) Bumped ReplayMod to version 2.6.18 on 1.20.2+

**Apollo**

- `1.8-family` (feature) Added a lightweight version of Apollo that allows servers to implement basic features without having to use the main Apollo plugin, read more about it here .
- `newer-only` (fix) Fixed an issue causing border collisions to not function properly on versions 1.21 & 1.21.1
- `1.8-family` (fix) Fixed an issue causing the Xray Mod in the Staff Module to not have any options

**Chat**

- `newer-only` (fix) Fixed an issue causing Item Tooltips to not appear in chat when hovering (1.20.5+)

**Fabric**

- `1.8-family` (new version) Bumped Fabric Loader to 0.16.3

**Hypixel Skyblock**

- `1.8-family` (feature) Added Burrow Estimate Waypoints for Diana Mayor
- `1.8-family` (feature) Added Experimentation Table Solvers for: Chronomatron Ultrasequencer Super Pairs

**Main Menu**

- `1.8-family` (fix) Fixed an issue that caused the bottom navigation buttons to become unclickable when in a small window with a high GUI scale

**Pack Display**

- `newer-only` (fix) Fixed an issue causing a crash when displaying Fabric's internal resource pack on version 1.17.1

**Replay Mod**

- `newer-only` (new version) Added support for Replay Mod on versions 1.20.6 and 1.21 on the Fabric Module

**Toolchain**

- `1.8-family` (fix) Fixed an issue that caused the client to endlessly build cache when an error was encountered during the startup phase

**Turbo Entities**

- `newer-only` (feature) Added a new performance option that greatly improves overall FPS and FPS stability when rendering Entities (1.17+)

### 2024-08-31 10:00 · v3.2.17 · launcher · 7 entries


**Installation**

- `launcher` (fix) Fixed an issue where Windows couldn't locate Lunar Client's executable file when installing

**Java**

- `launcher` (improvement) Added a fallback URL to download the JRE, if the Azul download fails. This should provide more reliable JRE downloads.
- `launcher` (fix) Fixed an issue causing the JRE to be re-downloaded every launch on Windows machines

**Layout**

- `launcher` (fix) Fixed an issue causing the Lunar+ ad to render in an incorrect position when animations were disabled

**Modpacks**

- `launcher` (feature) Added a character limit and counter when inputting a Modpack's title or description
- `launcher` (fix) Fixed an issue where adding a mod with an unknown author would cause it to load forever

**Versions**

- `launcher` (fix) Fixed an issue where your previously selected version wouldn't persist when switching between versions

### 2024-09-10 10:00 · v2.17.1-2437 · game · 5 entries


**Fabric**

- `1.8-family` (new version) Bumped Fabric Loader to 0.16.5

**Language**

- `1.8-family` (improvement) Added new translations for various languages

**Minimap**

- `1.8-family` (fix) Fixed an issue preventing dragging when in full view

**Settings**

- `1.8-family` (improvement) Adjusted various general settings for easier accessibility

**UI**

- `1.8-family` (improvement) Adjusted the way mod options are declared, ordered, and related to each other

### 2024-09-11 10:00 · v2.17.2-2437 · game · 2 entries


**3rd Party Mods**

- `1.8-family` (fix) Fixed an issue causing the client to crash when rendering Wynntils capes

**Hypixel Skyblock**

- `1.8-family` (fix) Fixed an issue preventing the beams from rendering in the Creeper Beams Solver

### 2024-09-25 10:00 · v2.17.3-2439 · game · 9 entries


**3rd Party Mods**

- `newer-only` (new version) Added FerriteCore support to 1.21.1
- `1.8.9` (new version) Bumped NotEnoughUpdates to 2.3.3 on 1.8.9
- `newer-only` (fix) Fixed Xaero's MiniMap not working on 1.16 & 1.17
- `newer-only` (fix) Fixed Xaero's World Map crashing on 1.16 & 1.17

**Auto Text Hotkey**

- `1.8-family` (fix) Fixed an issue where trying to backspace would take you out of the settings

**Cooldowns**

- `newer-only` (fix) Fixed an issue causing custom model data to not display properly on 1.20.5+

**HUD Mods**

- `1.8-family` (improvement) Added color support for brackets

**Skin Changer**

- `1.8-family` (fix) Fixed an issue causing skins to not download sometimes
- `1.8-family` (fix) Fixed an issue that caused favorited skins to become undeletable

### 2024-09-28 00:00 · v3.2.18 · launcher · 12 entries


**Misc**

- `launcher` (improvement) Added additional links to the footer of the Updater to go to the Lunar Client Status page.
- `launcher` (feature) Added the ability to render Tebex checkouts within the Launcher and Game instances via the Apollo API. If you are a server owner utilizing Tebex and would like more information about this feature, make sure you join our Developers Discord to keep up to date when we announce the full functionality and how to integrate it.
- `launcher` (fix) Fixed game log writing splitting lines on incomplete data causing errors to span across multiple lines instead of one.
- `launcher` (improvement) Improved inter-communication between the Launcher and the Game instance to better identify itself allowing for future directional actions from the Launcher to the Game instance (such as focus control, server joining, etc)
- `launcher` (improvement) Improved the way Notification actions are handled between the Launcher processes to allow for better interactivity.

**Modpacks**

- `launcher` (improvement) Added the ability to import Modrinth Modpack files directly from the filesystem. Just drop and drag it into the Modpack list/grid and it will prompt to install!
- `launcher` (fix) Fixed an internal error when checking the hashes of the Modpack jars.
- `launcher` (fix) Fixed loading state when uploading images via the upload icon.
- `launcher` (fix) Fixed the Modpack featured image from being set as the icon when the upload icon is clicked.
- `launcher` (fix) Fixed the amount of mods shown at the top of the Mods list being incorrect.
- `launcher` (fix) Fixed the position of the Modpack version dropdown overlapping with the gallery when there are more than three Modpack releases present.

**Vanilla Launching**

- `launcher` (feature) Added the ability to launch Vanilla versions of Minecraft natively within the Launcher. The versions page will now feature a 'Vanilla' tab where you can explore the same versions you know and love! These versions will also have access to native Fabric and Forge mod loading across compatible versions.

### 2024-09-30 00:00 · v3.2.19 · launcher · 7 entries


**Misc**

- `launcher` (fix) Disabled a service which was causing some users to experience a degradation in performance in game
- `launcher` (fix) Fixed an issue where the incorrect log message type was being used for Game logs

**Modpacks**

- `launcher` (improvement) Added a check with an appropriate notification to only allow Fabric-based modpacks to be installed. Forge-based modpacks will be supported in the near future!
- `launcher` (improvement) Added fallback images in the installation modal for modpacks with no logo or background
- `launcher` (fix) Fixed importing of MRPacks that could not be found on Modrinth (deleted, custom, etc). These will now appear as detached user modpacks and will work as previously intended!

**Vanilla Launching**

- `launcher` (fix) Fixed mod file linking on game launch for users on Windows, which previously would cause crashes with certain mods
- `launcher` (fix) Fixed the version settings page attempting to fetch information about both Fabric and Forge versions simultaneously when only the selected loader is required

### 2024-10-05 00:00 · v3.2.20 · launcher · 9 entries


**Application**

- `launcher` (improvement) Users will now receive two new notifications when the Launcher is opened indicating issues with their machine: If there is not enough storage detected (causes issues with launching) If the Launcher has been installed on a read-only volume (causes issues with updating)
- `launcher` (improvement) We have updated our core version of Electron to 31.4.0 which includes a number of security and performance improvements. Subsequently the minimum macOS version now required to run the Launcher is macOS Catalina (10.15).

**Miscellaneous**

- `launcher` (fix) Fixed a crash issue relating to Windows users not having the Microsoft Visual C++ 2015-2022 Redistributable. This is now installed as part of the launch process if not found on a user's machine.
- `launcher` (fix) Fixed access violation errors when accessing Launcher windows in an inactive state
- `launcher` (fix) Fixed an issue causing the chat window to crash on AssetServer reconnections
- `launcher` (fix) Fixed an issue where invalid Modrinth installations would break Modpack migrations
- `launcher` (improvement) Reworked how the log uploading mechanism sets the cooldown/lock. This will prevent multiple log upload requests from occurring at the same time.

**Vanilla Launching**

- `launcher` (fix) Fixed crashes relating to the Java process spawning from the wrong directory
- `launcher` (fix) Fixed launch errors relating to the mods folder not being present in the .minecraft folder

### 2024-10-16 00:00 · v2.17.4-2442 · game · 21 entries


**3rd Party Mods**

- `newer-only` (fix) Fixed an issue where Xaero's Minimap was missing textures on version 1.16.5

**Apollo**

- `newer-only` (fix) Fixed an issue causing players to passthrough Apollo-sent borders on version 1.21+
- `1.8-family` (fix) Fixed an issue causing the handshake packet to not be sent to servers

**Chat**

- `1.8-family` (improvement) Added an option to exactly match your name in chat for the ping notification to be played

**Direction HUD**

- `1.8-family` (improvement) Reworked Direction HUD to be much smoother when rotating

**Friends**

- `1.8-family` (fix) Fixed an issue where the Friends Menu would open when in text fields or modifying keybinds

**Hypixel Skyblock**

- `1.8-family` (feature) Added a Skyblock Waypoints menu for island-specific waypoint creation and management
- `1.8-family` (feature) Added a new UI for Skyblock Commands
- `1.8-family` (feature) Added the ability to create HUD Mods for any Skyblock Tab Widgets
- `1.8-family` (feature) Added various features for Dungeons: Added a feature that estimates where the blood mobs will spawn Fixed an issue where secret waypoints were not showing up after running multiple dungeons
- `1.8-family` (feature) Added various features for M7 Dragons: Added the ability to display the health of the dragons in the world or HUD Added the ability to display the time until a new dragon spawns in the world or HUD Added Alerts for when new dragons are spawning or ready to be killed
- `1.8-family` (feature) Added various features for Mining: Added a map for Crystal Hollows Added a HUD mod to track Powder Rates over time Added a feature that guides you to the nearest point of interest while doing commissions in the Glacite Tunnels Added an option to highlight completed commissions in the menu Added a feature to help you find the structures in the Crystal Hollows Added a feature to help you find the Metal Detector Chests in the Mines of Divan Added an option to show Heart of the Mountain levels as the stack size
- `1.8-family` (fix) Fixed an issue where chest secret waypoints were being hidden when the chest was locked

**Item Counter**

- `1.8-family` (fix) Fixed an issue causing certain item options and sub options to be duplicated when switching between versions

**Search**

- `1.8-family` (feature) Reworked Option Searching to account for various things: Option searching is now case insensitive Option searching now accounts for mod descriptions Option searching now accounts for child mod names & descriptions

**Settings**

- `1.8-family` (feature) Added a Global Color Option under General Options for Brackets
- `newer-only` (feature) Added a new option to General Options that allows you to toggle the Unsecure Chat Messages popup (1.19.2+)
- `1.8-family` (feature) Added a new section to Performance Options that allows you to toggle the rendering of certain armor pieces
- `1.8-family` (feature) Added a new section under General Options for various Global Toggles (Background, Brackets, Border, and Text Shadow)
- `1.8-family` (feature) Added individual reset buttons on options that were modified

**Waypoint**

- `1.8-family` (improvement) Added back the option to add waypoints from chat

### 2024-10-17 08:00 · v2.17.5-2442 · game · 3 entries


**HUD Mods**

- `1.8-family` (fix) Fixed an issue where disabling the Mod's Background would still cause it's height to appear when editing in the HUD Layout

**Settings**

- `newer-only` (fix) Fixed an issue where Minecraft Sound Options were not saving after a reboot in versions 1.20.6 and up

**Social**

- `1.8-family` (fix) Fixed an issue with the Friends, Cosmetics, and Emotes Server that was preventing users from reconnecting

### 2024-10-17 00:00 · v3.2.21 · launcher · 18 entries


**Application**

- `launcher` (improvement) Added a fallback system for Game communication binding when there is another application on your computer utilizing the same port. The Launcher will now retry ports if unavailable and use the next available port if needed
- `launcher` (improvement) Added additional information for both our error reporting and analytics service to better diagnose user issues
- `launcher` (feature) Added three new languages that you can choose from on the settings page: Bulgarian Hebrew Maltese. Translating the Launcher would not be possible without the help of our amazing Translator team. If you would like to help out Lunar Client and other Moonsworth-related projects by translating for your language, join our official Lunar Client Translator Discord at http://web.archive.org/web/20241112124005/https://discord.gg/4JhS2Cx8dy
- `launcher` (feature) Added three new languages that you can choose from on the settings page: Bulgarian Hebrew Maltese. Translating the Launcher would not be possible without the help of our amazing Translator team. If you would like to help out Lunar Client and other Moonsworth-related projects by translating for your language, join our official Lunar Client Translator Discord at http://web.archive.org/web/20241213124948/https://discord.gg/4JhS2Cx8dy
- `launcher` (feature) Added three new languages that you can choose from on the settings page: Bulgarian Hebrew Maltese. Translating the Launcher would not be possible without the help of our amazing Translator team. If you would like to help out Lunar Client and other Moonsworth-related projects by translating for your language, join our official Lunar Client Translator Discord at http://web.archive.org/web/20250102134613/https://discord.gg/4JhS2Cx8dy
- `launcher` (feature) Added three new languages that you can choose from on the settings page: Bulgarian Hebrew Maltese. Translating the Launcher would not be possible without the help of our amazing Translator team. If you would like to help out Lunar Client and other Moonsworth-related projects by translating for your language, join our official Lunar Client Translator Discord at http://web.archive.org/web/20250302003856/https://discord.gg/4JhS2Cx8dy
- `launcher` (feature) Added three new languages that you can choose from on the settings page: Bulgarian Hebrew Maltese. Translating the Launcher would not be possible without the help of our amazing Translator team. If you would like to help out Lunar Client and other Moonsworth-related projects by translating for your language, join our official Lunar Client Translator Discord at http://web.archive.org/web/20250401064131/https://discord.gg/4JhS2Cx8dy
- `launcher` (feature) Added three new languages that you can choose from on the settings page: Bulgarian Hebrew Maltese. Translating the Launcher would not be possible without the help of our amazing Translator team. If you would like to help out Lunar Client and other Moonsworth-related projects by translating for your language, join our official Lunar Client Translator Discord at http://web.archive.org/web/20250505095838/https://discord.gg/4JhS2Cx8dy
- `launcher` (feature) Added three new languages that you can choose from on the settings page: Bulgarian Hebrew Maltese. Translating the Launcher would not be possible without the help of our amazing Translator team. If you would like to help out Lunar Client and other Moonsworth-related projects by translating for your language, join our official Lunar Client Translator Discord at http://web.archive.org/web/20250611144641/https://discord.gg/4JhS2Cx8dy
- `launcher` (feature) Added three new languages that you can choose from on the settings page: Bulgarian Hebrew Maltese. Translating the Launcher would not be possible without the help of our amazing Translator team. If you would like to help out Lunar Client and other Moonsworth-related projects by translating for your language, join our official Lunar Client Translator Discord at http://web.archive.org/web/20250702125300/https://discord.gg/4JhS2Cx8dy
- `launcher` (feature) Added three new languages that you can choose from on the settings page: Bulgarian Hebrew Maltese. Translating the Launcher would not be possible without the help of our amazing Translator team. If you would like to help out Lunar Client and other Moonsworth-related projects by translating for your language, join our official Lunar Client Translator Discord at http://web.archive.org/web/20250806204436/https://discord.gg/4JhS2Cx8dy
- `launcher` (feature) Added three new languages that you can choose from on the settings page: Bulgarian Hebrew Maltese. Translating the Launcher would not be possible without the help of our amazing Translator team. If you would like to help out Lunar Client and other Moonsworth-related projects by translating for your language, join our official Lunar Client Translator Discord at http://web.archive.org/web/20251006224440/https://discord.gg/4JhS2Cx8dy
- `launcher` (feature) Added three new languages that you can choose from on the settings page: Bulgarian Hebrew Maltese. Translating the Launcher would not be possible without the help of our amazing Translator team. If you would like to help out Lunar Client and other Moonsworth-related projects by translating for your language, join our official Lunar Client Translator Discord at http://web.archive.org/web/20251114124157/https://discord.gg/4JhS2Cx8dy
- `launcher` (improvement) Refactored a significant portion of our version pages to provide a consistent experience/behaviour across all the different tabs

**Modpacks**

- `launcher` (fix) Fixed an issue where a the gallery text on the sidebar would overlap the modpack release dropdown
- `launcher` (feature) Modpacks that are imported via the filesystem from Modrinth (dropping and dragging an .mrpack into the Launcher) will now appear as a linked modpack! This has the added benefit of being able to switch the release and update the modpack similar to the featured modpacks (Hoplite for Lunar Client, etc). You still have the ability to unlink a modpack from the settings page if you wish.

**Vanilla Launching**

- `launcher` (feature) Added the ability to see when your friends are playing on Vanilla Minecraft versions through the Launcher
- `launcher` (improvement) Vanilla profiles using the Forge loader will now launch significantly faster after first launch as the processors will now only run when needed

### 2024-10-17 07:00 · v3.2.22 - v3.2.24 · launcher · 4 entries


**Hot Fixes**

- `launcher` (improvement) Added additional logs for update checking and Overwolf-related services
- `launcher` (fix) Fixed an issue where all of the required natives were not being extracted
- `launcher` (fix) Fixed an issue where several Launch stages were not being properly completed before moving on
- `launcher` (fix) Fixed an issue where the updater would use the incorrect channel for checking updates

### 2024-10-31 00:00 · v2.18.1-2448 · game · 5 entries


**Apollo**

- `1.8-family` (fix) Fixed an issue causing Apollo's server handshake to happen too late when joining servers

**Flashback**

- `1.8-family` (feature) Added support for Flashback

**Hypixel Skyblock**

- `1.8-family` (feature) Added various features for Hoppity's Egg Hunt: Added an option to show egg locations via waypoints Added an option to track duplicate eggs Added an option to show which egg the Egglocator ability is pointing to Added a HUD to show the location change timer Added a HUD to show unclaimed eggs

**Radio**

- `1.8-family` (fix) Fixed an issue causing the Radio to render incorrectly when using Chroma

**WAILA**

- `newer-only` (fix) Fixed an issue causing text color to not work on versions 1.16+

### 2024-10-31 00:00 · v3.2.25 · launcher · 6 entries


**Misc**

- `launcher` (fix) Fixed an issue where an instance was being reported as active for a brief period after being closed
- `launcher` (improvement) Made several improvements to our error reporting suite to diagnose user issues within the Launcher better, as well as add tagging for specific Launcher builds

**Mission Control**

- `launcher` (feature) Introducing Mission Control , a secondary Launcher window allowing users to view real-time logs, quickly perform profile actions, and view information about their current launch session. If you have an idea of additional information that you would like added, feel free to let us know in the #suggestions channel in our Discord server !

**Profiles**

- `launcher` (feature) Added the ability to override the Minecraft directory on game profiles in addition to the existing global setting
- `1.8.9` (fix) Fixed an issue where the incorrect loader was being attributed to a version addon, resulting in Lunar Client 1.8 Forge showing a mods page when it shouldn't (for now )

**Servers**

- `launcher` (improvement) Server descriptions within our ServerMappings repo are now being actively translated by our Translations team and will show up depending on the language the user has selected within the Launcher

### 2024-11-01 00:00 · v3.2.26 · launcher · 2 entries


**Mission Control**

- `launcher` (fix) Fixed an issue where an influx of game logs/errors (in particular coming from versions utilizing Optifine) would cause both the Launcher application and Game instance to hang and be unresponsive for users
- `launcher` (fix) Fixed visibility setting not persisting across Launcher sessions

### 2024-11-14 00:00 · v2.17.6-2446 · game · 5 entries


**3rd Party Mods**

- `1.8-family` (fix) Bumped NotEnoughUpdates to 2.4.0
- `newer-only` (fix) Bumped Noxesium to 2.3.3 on 1.21.1

**Auto Text Hotkey**

- `1.8-family` (fix) Fixed an issue causing keys to clash with themselves after resetting

**Hypixel Skyblock**

- `1.8-family` (feature) Added an option to adjust line thickness for various features

**Pack Organizer**

- `1.8-family` (fix) Fixed an issue that prevented users from clicking the scroll bar if they had various pack folders

### 2024-11-16 00:00 · v3.2.27 · launcher · 11 entries


**Misc**

- `launcher` (feature) Added a prompt for accounts without an allocated username to set one before continuing on with the authentication flow
- `launcher` (feature) Added a setting to toggle optimized advertisements
- `launcher` (fix) Fixed a setting being double registered on startup
- `launcher` (fix) Game communication will now explicitly bind to the local machine environment
- `launcher` (improvement) Improved performance of searching large log files within Mission Control
- `launcher` (improvement) Updated Launcher patching library to the latest upstream version with various bug fixes

**Modpacks**

- `launcher` (improvement) Added a toggle within modpacks to be able to enable/disable Lunar core features (mods, cosmetics, etc) and instead use the Vanilla functionality
- `launcher` (improvement) Reworked internal profile system to be easier to navigate and support future user serviceability. The folder structure for profiles has been simplified, and they are now grouped by type (vanilla, lunar) and major game version or profile name.

**Vanilla**

- `launcher` (feature) Added the ability to launch OptiFine within Vanilla Minecraft versions without Forge!
- `launcher` (fix) Fixed an issue where 1.20.3 would instantly crash due to a duplicate library artifact being referenced
- `launcher` (fix) Fixed an issue where users launching Minecraft 1.19 and above could not type in secure chat environments

### 2024-11-17 00:00 · v3.2.28-29 · launcher · 2 entries


**Modpacks**

- `launcher` (fix) Fixed an issue where some profiles would not be loaded correctly on Launcher update

**Vanilla**

- `launcher` (fix) Fixed an issue where the settings page loader dropdown would sometimes be blank or result in an infinite loop with incorrect values

### 2024-11-18 00:00 · v2.17.7-2447 · game · 1 entries


**Version 1.7.10**

- `1.8-family` (fix) Fixed an issue causing equipped armor to not render properly on the player

### 2024-11-22 00:00 · v3.3.0 · launcher · 3 entries


**Radio**

- `launcher` (feature) Added a brand new Radio Service called Lunar FM. Lunar FM offers a curated music service brought to you in partnership with Styngr

**Social**

- `launcher` (feature) Added the ability to see what songs your friends are listening to

**Versions**

- `launcher` (fix) Fixed an issue causing an incorrect version to be displayed in the sidebar title & breadcrumb in version settings

### 2024-11-24 00:00 · v2.18.0-2447 · game · 3 entries


**Radio**

- `1.8-family` (feature) Added a HUD mod for Radio that syncs with the Launcher's Radio Service provided by Styngr ! This mod allows users to manage/see what they are listening to while in-game! Read more about our partnership with Styngr and what's to come in the future here .

**Social**

- `1.8-family` (improvement) Added the ability to see what songs your friends are listening to in the Friends List
- `1.8-family` (improvement) Added the ability to see when your friends are playing Vanilla Minecraft through Lunar Client

### 2024-11-26 00:00 · v3.3.1 · launcher · 11 entries


**Launch**

- `launcher` (fix) Fixed an issue causing the selected version to be displayed in the Launch Info section instead of the launched version

**Misc**

- `launcher` (improvement) Added more logging throughout the application to help diagnose issues

**Mission Control**

- `launcher` (fix) Fixed an issue causing Mission Control to appear on the primary monitor instead of secondary

**Radio**

- `launcher` (improvement) Added more logging and analytics for Lunar FM

**Translations**

- `launcher` (improvement) Updated translations for the various languages we support. If you would like to help out translating Lunar Client, join our Translation Discord !

**Misc**

- `launcher` (feature) Added a new step in the Modrinth Modpack (MRPack) installation/updating process, which will now extract out mods found within the /overrides directory
- `launcher` (fix) Fixed an issue where Vanilla-based launches were not storing a session for certain UI elements (Mission Control, Launch Info, etc)
- `launcher` (fix) Fixed an issue where the incorrect display was being used when attempting to open Mission Control on multi-monitor setups
- `launcher` (improvement) Updated Electron libraries to latest stable upstream version

**Radio**

- `launcher` (fix) Fixed an issue with how track/station data was being reported to Lunar Client services
- `launcher` (improvement) Improved render performance of radio wave when user has animations disabled

### 2024-11-30 00:00 · v2.18.2-2448 · game · 1 entries


**Toolchain**

- `1.8-family` (feature) Reverted a change to our internal tooling that caused compatibility issues with various third party mods

### 2024-12-18 00:00 · v2.18.3-2450 · game · 6 entries


**Performance**

- `1.8-family` (note) Fixed an issue causing invisible entities to appear while switching out of spectator mode while using Turbo Entities

**UI**

- `1.8-family` (feature) Added a brand new UI for Language Selection
- `1.8-family` (feature) Added support for the brand new UI system, this system allows us to innovate & improve the overall quality and performance of in-game UIs at a much faster pace than ever before
- `1.8-family` (feature) Cut over the Main Menu to use the new UI system
- `1.8-family` (feature) Cut over the Notifications to use the new UI system
- `1.8-family` (feature) Cut over the Social Menu to use the new UI system

### 2024-12-30 00:00 · v2.18.4-2452 · game · 3 entries


**UI**

- `1.8-family` (fix) Fixed an issue causing characters to double when typing in the Social Menu on MacOS
- `1.8-family` (fix) Fixed an issue causing the mouse to be in a pressed state when switching between Main Menu and Multiplayer List
- `1.8-family` (fix) Fixed an issue causing the mouse to be locked at a previous position when switching between Minecraft menus

### 2024-12-30 02:00 · v3.3.2 · launcher · 6 entries


**Discord**

- `launcher` (improvement) Added a new setting to select if you want your Discord activity to be translated or not
- `launcher` (improvement) Improved what Discord shows when a user is connected to a Hosted World, it will now display the host's Minecraft Skin

**Modpacks**

- `launcher` (feature) Added support for copy and pasting Modrinth modpack URLs directly into the launcher
- `launcher` (fix) Fixed an issue causing modpacks with a lot of versions to flow off the window

**UI**

- `launcher` (improvement) Added macOS traffic lights to chat pop out window

**Vanilla**

- `launcher` (improvement) Added the ability to set custom JVM arguments when launching Vanilla, this can be access in the Version's settings

### 2024-12-31 00:00 · v2.18.5-2452 · game · 1 entries


**UI**

- `1.8-family` (feature) Added a new theme for New Year's: Added a new panorama Added a countdown timer Added fireworks for New Year

## 2025

### 2025-01-14 00:00 · v3.3.3 · launcher · 6 entries


**Misc**

- `launcher` (feature) Added the ability to bulk import MRPack mods into existing profiles
- `launcher` (fix) Fixed certain game communication services not registering properly
- `launcher` (improvement) Improved speed of data fetching

**Vanilla**

- `launcher` (feature) Added NeoForge and Quilt loaders for Vanilla launching
- `launcher` (fix) Fixed an issue where the selected loader version would not be applied to the launch sequence
- `launcher` (improvement) Reworked Vanilla data structure for wider compatibility

### 2025-01-21 00:00 · v2.18.6-2503 · game · 7 entries


**Apollo**

- `1.8.9` (fix) Fixed an issue where there miss penalty flag wasn't working properly on 1.8.9

**Cosmetics**

- `1.8-family` (feature) Added support for cosmetics to hide certain bones when worn
- `1.8-family` (feature) Added support for dynamically switching cosmetic models based on slim or non-slim player models

**Emotes**

- `1.8-family` (feature) Added support for the coin flip emote

**Settings**

- `1.8-family` (feature) Added the ability for modpacks to override certain Lunar options via a config file

**Translations**

- `1.8-family` (improvement) Added translations for the various languages we support

**macOS**

- `1.8-family` (fix) Fixed an issue where the game would crash when exiting

### 2025-01-30 00:00 · v2.18.7-2505 · game · 6 entries


**Color Saturation**

- `1.8-family` (improvement) Added a notification to turn off Fast Render (OptiFine only)
- `1.8-family` (fix) Fixed an issue causing the shader to reload frequently causing FPS issues

**Cosmetics**

- `1.8-family` (improvement) Added support to hide 3d skins when wearing suits

**Emotes**

- `1.8-family` (fix) Fixed an issue causing the client to crash when equipping certain emotes

**Item Physics**

- `1.8-family` (fix) Fixed various issues causing Item Physics to not function properly on modern versions

**Reconnect**

- `1.8-family` (improvement) Fixed an issue where the Reconnect button would attempt to transfer you to the server instead of reconnecting

### 2025-02-10 00:00 · v2.18.8-2507 · game · 10 entries


**3rd Party Mods**

- `newer-only` (feature) Added support for More Culling on 1.21+
- `1.8-family` (feature) Bumped Fabric Loader to 0.16.10
- `1.8.9` (fix) Fixed an issue causing Iris 1.8^ to crash on 1.21.1

**Apollo**

- `1.8-family` (feature) Added support for the Combat Module on modern versions
- `1.8-family` (fix) Removed support for the Border Module on modern versions

**Cosmetics**

- `1.8-family` (feature) Added a new visibility option to only show cosmetics on yourself or friends

**Emotes**

- `1.8-family` (fix) Fixed an issue causing equipped armor to not render properly when emoting on multiplayer servers

**Hypixel Skyblock**

- `1.8-family` (feature) Added the item's creation date in the item's lore
- `1.8-family` (improvement) Dungeon HUD Improvements: Replaced the marker with a player head on the Dungeon Map HUD for improved visibility Added Score Overview below the Dungeon Map
- `1.8-family` (fix) Fixed an issue causing Dungeon score calculation to be slightly off

### 2025-02-10 00:00 · v3.3.4 · launcher · 8 entries


**Misc**

- `launcher` (feature) Added the ability to add a Minecraft Server to a player's server list through the use of a deep link parameter ( addToServerList ). For more information, check out the Developer Documentation .
- `launcher` (fix) Fixed several issues with Lunar FM Premium
- `launcher` (improvement) Improved error solution handling and log uploading telemetry

**Profiles**

- `launcher` (fix) Fixed an issue with Launcher startup causing corrupted game profiles when larger modpacks are present

**Translations**

- `launcher` (fix) Fixed several issues related to caching and rendering on non-main windows (Mission Control, Chat, etc).
- `launcher` (improvement) Translations will now be updated dynamically for users resulting in more frequent and accurate language updates

**Versions**

- `launcher` (fix) Fixed an issue where the launch notifications were displaying the incorrect subversion
- `launcher` (fix) Fixed several issues with selecting snapshot versions in the subversion dropdown

### 2025-02-17 00:00 · v2.18.9-2508 · game · 9 entries


**Apollo**

- `1.8-family` (fix) Fixed an issue causing the disconnect event to not fire while using Apollo's transfer packet (Legacy)

**Chat**

- `1.8-family` (fix) Fixed an issue causing Chat Height Fix to reset after switching from modern versions

**Direction HUD**

- `1.8-family` (fix) Fixed an issue causing Direction HUD to be immovable on the HUD

**Emotes**

- `1.8-family` (fix) Fixed an issue causing the client to crash when rendering cloth cloaks while emoting

**Hosted Worlds**

- `other` (feature) Added Simple Voice Chat support to Hosted Worlds
- `other` (fix) Fixed an issue causing worlds in the server list to appear dark when hovering

**Item Physics**

- `1.8-family` (fix) Fixed an issue causing items to rotate when new items dropped

**Potion Effects**

- `1.8-family` (improvement) Added missing Resistance effects to the Exclude Potion list

**Social**

- `1.8-family` (fix) Fixed an issue causing the offline time to show incorrectly when changing the last seen privacy setting in launcher

### 2025-02-27 00:00 · v2.18.10-2509 · game · 7 entries


**Apollo**

- `1.8-family` (fix) Fixed an issue where settings and mods did not revert to their previous state after being adjusted by a server

**Bossbar**

- `newer-only` (fix) Fixed an issue causing rendering problems with server's resourcepacks on 1.21.2+

**Cosmetics**

- `newer-only` (feature) Fixed an issue causing Minimes to not have the correct skin on 1.21.2+

**HUD Caching**

- `newer-only` (feature) Added support for HUD Caching on 1.21.2+

**Hypixel Skyblock**

- `1.8-family` (feature) Added various features for Farming: Added a HUD to track Farming progress: Tracks Crops per hour Tracks Farming XP per hour Tracks Blocks per second Tracks time until next/max Garden milestone Added a HUD to track Pumpkin/Melon Dicer RNG Drops Added a HUD to track Visitor Statistics and Drops Added a HUD to track Visitor Shopping List
- `1.8-family` (feature) Added various features to Dungeons: Added a Gyrokinetic Wand Gravity Storm Radius Preview Added a HUD for Floor 4 Spirit Bear Spawn Timer Added Croesus NPC Chest Helper: Added an option to hide opened chests Added an option to hide chests openable with chest key Added an option to highlight chests openable with chest key Added a HUD for Dungeon/Kuudra Speedrun Timer Added an option to hide wrong Terminal Solver items Added an option to hide tooltips in Terminals Added a chat message for when teammates collect secrets

**Potion Effects**

- `1.8-family` (improvement) Adjusted the options for Potion Effect Exclusions to be sorted Alphabetically

### 2025-02-28 00:00 · v3.3.5 · launcher · 6 entries


**Misc**

- `launcher` (fix) Fixed issues with authentication arguments during game launches
- `launcher` (fix) Fixed various issues with launcher sessions

**Modpacks**

- `launcher` (feature) Added support for importing and playing on CurseForge modpacks

**UI**

- `launcher` (improvement) Added a "Reset" button to each of the settings to restore to the default option
- `launcher` (improvement) Redesigned the settings page to be more intuitive and user-friendly
- `launcher` (note) Redesigned the top bar to include an application menu for ease of use

### 2025-03-06 00:00 · v2.18.11-2510 · game · 8 entries


**3rd Party Mods**

- `1.8-family` (new version) Bumped NotEnoughUpdates to version 2.5.0

**Cosmetics**

- `1.8-family` (feature) Added a new cosmetic category for Wristwear cosmetics
- `1.8-family` (feature) Added support for first person cosmetics
- `newer-only` (fix) Fixed an issue causing cosmetic particles to render at the incorrect position on 1.21.2+

**Hypixel Skyblock**

- `1.8-family` (fix) Fixed an issue causing the quiz solver to not function correctly

**Saturation**

- `1.8-family` (fix) Fixed an issue where the Show Tooltip Info option wouldn't show numbers on modern
- `1.8-family` (fix) Fixed an issue where turning off Scrollable Tooltips would hide the item's lore
- `newer-only` (fix) Fixed an issue with Apollo's Saturation Module overrides not working on 1.20.5+

### 2025-03-21 00:00 · v3.3.6 · launcher · 3 entries


**Misc**

- `launcher` (improvement) Various performance and stability improvements

**Theme**

- `launcher` (feature) Added a custom Skyward image to the Home page for a limited time

**UI**

- `launcher` (fix) Fixed the layout and icon alignment for the Apollo Tebex checkout

### 2025-03-27 00:00 · v2.19.0-2513 · game · 15 entries


**1.7 Visuals**

- `1.8-family` (feature) Added an "Always Swing" option that will play a fake swing animation when on the miss cooldown

**3rd Party Mods**

- `newer-only` (new version) Added Iris to version 1.21.5
- `newer-only` (improvement) Added Noxesium to versions 1.21.2 to 1.21.4
- `newer-only` (new version) Added Sodium to version 1.21.5
- `newer-only` (new version) Added support for Fabric on version 1.21.5

**Apollo**

- `1.8-family` (feature) Added support for Inventory Module
- `1.8-family` (fix) Fixed an issue causing mod options to not be intercepted properly
- `1.8-family` (fix) Fixed an issue causing the DISABLE_BROADCASTING rule to not function properly

**Emotes**

- `newer-only` (fix) Fixed an issue causing Popcorn particles to not render properly on 1.21.3+
- `1.8-family` (fix) Fixed an issue causing emotes animation data to not load properly

**Hypixel Mods**

- `1.8-family` (feature) Added support to display the BedWars level format instead of the standard color

**Minecraft 1.21.5**

- `newer-only` (new version) Added Lunar Client support for Minecraft version 1.21.5

**Motion Blur**

- `1.8-family` (feature) Added a new Motion Blur type "V3" from Badlion Client

**Startup**

- `1.8-family` (improvement) Improved overall startup time when the client's window appears

**Time Changer**

- `1.8-family` (feature) Added an option to adjust the time passage speed allowing control over how time flows

### 2025-03-28 00:00 · v2.19.1-2513 · game · 1 entries


**Hypixel Skyblock**

- `1.8-family` (note) Fixed an issue causing the client to crash when initializing the mod

### 2025-04-01 23:59 · v2.19.2-2514 · game · 2 entries


**April Fools**

- `1.8-family` (feature) Added DVD theme for April Fools
- `1.8-family` (feature) Added Lunarlion theme for April Fools

### 2025-04-05 23:59 · v2.19.3-2515 · game · 4 entries


**Chat**

- `1.8-family` (feature) Added a new option for Time Based Message Stacking

**Fabric**

- `1.8-family` (feature) Bumped Fabric Loader to 0.16.12

**Theme**

- `1.8-family` (feature) Added a new Anniversary theme with a Bubble Pop game
- `1.8-family` (fix) Fixed an issue causing lines to appear on the panorama when going to Multiplayer List

### 2025-04-08 23:59 · v2.19.4-2515 · game · 3 entries


**Jams**

- `other` (feature) Added support for adding audio snippets to Emotes (Jams), read more about Jams here
- `other` (improvement) Adjusted the design of tooltips to include things like duration, looping, and recommended Jams

**Screenshot Uploader**

- `1.8-family` (fix) Fixed an issue causing screenshots to not function properly

### 2025-04-10 00:00 · v3.3.7 · launcher · 10 entries


**Misc**

- `launcher` (improvement) Added additional error reporting for third-party services
- `launcher` (fix) Fixed an issue where overlays would remain between subsequent game launches
- `launcher` (fix) Fixed an issue with the friend's list when in fullscreen

**Mission Control**

- `launcher` (feature) Added the Hypixel Wiki to Mission Control that is visible when playing Hypixel Skyblock
- `launcher` (improvement) Implemented better telemetry for third-party services

**Radio**

- `launcher` (fix) Fixed an issue where disabled Radio stations would appear

**Settings**

- `launcher` (feature) Added support for deep linking directly to a specific setting via lunarclient://focus-setting?setting=
- `launcher` (fix) Fixed issues with sidebar elements being draggable or accidentally selectable
- `launcher` (improvement) Improved accessibility with full tab/keyboard support
- `launcher` (improvement) Improved navigation, accessibility, and overall process flow in the Settings

### 2025-04-22 23:59 · v2.19.5-2517 · game · 22 entries


**Action Bar**

- `newer-only` (fix) Fixed an issue causing users to be kicked from servers that utilize the action bar on 1.20+

**Apollo**

- `1.8-family` (improvement) Added a confirmation UI to the Inventory Module when using the runCommand NBT tag
- `1.8-family` (improvement) Added basic logging for when a server modifies an Apollo config option
- `1.8-family` (improvement) Adjusted the disabled mods notification to only show mods that were enabled by the user prior to joining a server
- `newer-only` (fix) Fixed an issue causing flipped entities to not work past 1.21.1 (EntityModule)
- `newer-only` (fix) Fixed an issue causing live chat messages to not work properly on versions 1.20.4 and up
- `1.8-family` (improvement) Updated the LimbModule to hide items in the corresponding hand if it's hidden

**Auto Text Actions**

- `1.8-family` (feature) Added a new mod that allows you to set up certain actions to be triggered on received chat messages

**CPS**

- `1.8-family` (feature) Added an option to ignore cancelled clicks
- `1.8-family` (feature) Added an option to reverse the CPS text

**Cosmetics**

- `1.8-family` (feature) Added support for Shield cosmetics
- `1.8-family` (fix) Fixed an issue causing cosmetic particles to render in the wrong spot for other players

**Emotes**

- `1.8-family` (fix) Added support for animated textures when emoting
- `1.8-family` (fix) Fixed an issue causing Jams to not play sometimes when emoting

**Hypixel Skyblock**

- `1.8-family` (feature) Added support for creating custom Dungeon Waypoints
- `1.8-family` (feature) Added the ability to highlight End Nodes & Glowing Mushrooms
- `1.8-family` (fix) Fixed an issue where Skyblock Dungeon/Kuudra timers were slightly off
- `1.8-family` (fix) Fixed an issue where the experimentation table solvers would get ahead of itself under certain circumstances
- `1.8-family` (fix) Fixed an issue where the saving/loading of sub-commands wasn't functioning correctly
- `1.8-family` (fix) Fixed various issues with Hoppity's Chocolate Factory

**Logos**

- `1.8-family` (improvement) Adjusted the Lunar Client logos on tab, nametag, etc. to show when players connect to a server instead of having to render the player

**Shaders**

- `newer-only` (fix) Fixed an issue that caused Shaders to render incorrectly on version 1.21.5

### 2025-05-03 23:59 · v2.19.6.-2518 · game · 11 entries


**Apollo**

- `1.8-family` (feature) Added support for the Auto Text Hotkey Module
- `1.8-family` (fix) Fixed an issue where vanilla keybinds would not function correctly when a mod was disabled by the server

**Chat**

- `1.8-family` (fix) Fixed an issue that prevented high-level players from chatting in Hypixel SkyWars

**Cosmetics**

- `newer-only` (fix) Fixed an issue causing cosmetics to appear blurry on versions 1.21.2 and up
- `1.8-family` (fix) Fixed an issue where cosmetic particles rendered at incorrect locations for other players

**Emotes**

- `1.8-family` (fix) Fixed an issue where emote particles rendered at incorrect locations for other players
- `newer-only` (fix) Fixed an issue where nametags would not appear while emoting on versions 1.21.2 and above

**Particle Changer**

- `1.8-family` (improvement) Removed the option to change the color, scale, & multiplier of the Block and Bubble particles on Multiplayer

**Waypoints**

- `1.8-family` (feature) Added an option to limit the number of death waypoints by automatically removing older ones when the limit is exceeded
- `1.8-family` (improvement) Adjusted death waypoints to always be created, even if the setting is disabled
- `1.8-family` (improvement) Adjusted death waypoints to use the actual death count instead of a randomly generated number

### 2025-05-18 00:00 · v3.3.8 · launcher · 9 entries


**Misc**

- `launcher` (fix) Fixed an AppImage issue where the launcher would corrupt itself during updates on Linux
- `launcher` (improvement) Improved telemetry collection for Lunar Client services

**Settings**

- `launcher` (feature) Added "Account" tab to settings and relocated various options
- `launcher` (feature) Added "Storage" tab to settings that includes an overview of storage use, log retention, and the option to clear logs and cache
- `launcher` (feature) Added a global Reset All option for restoring all settings to default
- `launcher` (improvement) Added arrow-key input and draggable icons for memory and resolution fields
- `launcher` (fix) Fixed various UI issues, including a tray menu crash and logout-related problems
- `launcher` (improvement) Improved translation coverage for various buttons and number inputs
- `launcher` (feature) Search bar in settings now supports both English and localized text

### 2025-05-22 00:00 · v2.19.7-2521 · game · 12 entries


**Apollo**

- `1.8-family` (improvement) Added a scoreboard color fallback when the glow packet doesn't include a color
- `1.8-family` (fix) Fixed various player collision issues when using Apollo Borders

**Cosmetics**

- `1.8-family` (feature) Reworked the look of Cloth Cloaks: Reworked the physics calculations Added collisions with the Minecraft character Adjusted the overall shape Adjusted the position

**Direction HUD**

- `1.8-family` (feature) Added an option to hide the Direction HUD when TAB is shown

**Hypixel Bedwars**

- `1.8-family` (feature) Added a new child mod that displays your team's upgrades and traps
- `1.8-family` (feature) Added a new child mod that displays your teammates

**Hypixel Skyblock**

- `1.8-family` (feature) Added the following features for Inferno Demonlord: Added an option to color the inferno demonlord based on attunement Added alerts for fire pillar spawns Added a HUD for fire pillar timer Added a HUD for Attunement Added an option to hide boss particles

**Particle Changer**

- `1.8-family` (fix) Fixed an issue where block breaking and running particles appeared gray when interacting with leaves or grass

**Potion Effects**

- `1.8-family` (feature) Added a new render option called "Minimal Mode," which displays effects in a grid layout using their icons (The layout can be sorted either horizontally or vertically)
- `1.8-family` (improvement) Added various HUD rendering options: Added an option to toggle the background Added an option to format duration names Added an option to uppercase potion names

**Third Party Mods**

- `newer-only` (new version) Added support for Flashback on versions 1.21.2 and up

**Turbo Entities**

- `1.8-family` (fix) Fixed an issue where display entities wouldn't rotate properly

### 2025-05-26 00:00 · v2.19.8-2521 · game · 1 entries


**Nametags**

- `1.8-family` (fix) Fixed an issue where Armor Stand nametags were not hidden while sneaking

### 2025-06-01 00:00 · v2.19.9-2522 · game · 5 entries


**Hypixel Skyblock**

- `1.8-family` (fix) Fixed various issues related to Tab Widget HUDs

**Minimap**

- `1.8-family` (fix) Fixed an issue that caused empty chunks to appear on the map

**Nametags**

- `1.8-family` (fix) Fixed an issue causing a slight performance decrease when rendering nametags

**Scaling**

- `1.8-family` (fix) Fixed an issue with HUD scaling on high resolution monitors

**Third Party Mods**

- `1.8-family` (new version) Bumped Fabric Loader to 0.16.14

### 2025-06-04 00:00 · v3.3.9 · launcher · 3 entries


**Misc**

- `launcher` (fix) Added a modal to prompt users to purchase Minecraft if unowned
- `launcher` (fix) Fixed an issue with settings interacting with various Lunar Client services
- `launcher` (improvement) Improved Mission Control logging mechanism

### 2025-06-04 00:00 · v3.3.10 · launcher · 5 entries


**Modpacks**

- `launcher` (fix) Fixed missing arguments when launching legacy vanilla versions
- `launcher` (fix) Fixed startup issues when having lots of mods
- `launcher` (improvement) Improved Mod detection performance and accuracy

**Settings**

- `launcher` (feature) Added a new setting to create detailed crash reports
- `launcher` (feature) Added a privacy setting for who can send you gifts from the Lunar Client Store

### 2025-06-11 00:00 · v2.19.10-2524 · game · 13 entries


**Armor Stands**

- `1.8-family` (fix) Fixed an issue where armor stands from servers were not being properly made invisible

**Cosmetic**

- `1.8-family` (fix) Fixed an issue where cloth cloaks rendered with visual artifacts when glow was enabled

**Forge**

- `1.8-family` (fix) Fixed an issue where the game would freeze right before reaching the main menu when using the Forge module

**Hypixel Skyblock**

- `1.8-family` (feature) Added various features for Fishing: Added option to hide nearby players and fishing bobbers while fishing Added alert for nearby rare sea creature spawns Added hotspot locator functionality when using the Hotspot Radar item Added marker for fishing particles
- `1.8-family` (feature) Added various features for Kuudra: Added waypoints for Kuudra supplies, builds, and fuel cells Added waypoints for Kuudra pearl lineups Added waypoints for Kuudra stun locations Added messages for Fresh and Mana Drain events Added messages for when no supplies spawn Added Kuudra peek alerts
- `1.8-family` (fix) Fixed an issue with Experimentation Solvers not functioning properly
- `1.8-family` (fix) Fixed various issues with Chocolate Factory: Fixed an issue where non-rabbits were incorrectly counted, causing the collection overlay to show more rabbits than actually present Fixed shop purchases not immediately reducing the chocolate amount shown in the overlay Fixed hitman slot purchases not instantly increasing the hitman size displayed in the overlay Fixed an issue where picking up the Chocolate Production item would set chocolate per second to 0 in the overlay Added an option to hide the uncollected eggs HUD in any SkyBlock area Fixed opacity issues affecting golden and stray rabbit highlights Fixed golden rabbit alerts not triggering correctly Fixed chroma effects not applying to boxes

**Logs**

- `newer-only` (fix) Fixed an issue where game logs were not being recorded properly on version 1.21.4

**Menu Blur**

- `newer-only` (fix) Fixed an issue where textures failed to render correctly with menu blur enabled on version 1.16.5

**Minimap**

- `1.8-family` (fix) Fixed a memory leak issue in the Minimap after extended use

**Ping**

- `1.8-family` (improvement) Added various improvements to Ping Mod: Added an icon mode that displays ping bars on the HUD Added a ping spike detector option that indicates when your ping is spiking Added sliders to set your own spike thresholds Added color options for spike thresholds Added an option to only show your average ping Added an option to disable the "Ping:" prefix Created a child mod for ping in nametags

**Skin Layers**

- `1.8-family` (fix) Fixed an issue where the settings to hide certain skin layers were not functioning correctly

**Snaplook**

- `1.8-family` (improvement) Added support for separate keybinds for third-person and forward view perspectives

### 2025-06-14 00:00 · v3.3.11 · launcher · 5 entries


**Friends List**

- `launcher` (feature) Added a privacy setting for who can view your country flag in the Friends List
- `launcher` (feature) Players in your Friends List now have their country flags shown

**Misc**

- `launcher` (improvement) Improved crash log reports to include more game context
- `launcher` (improvement) Improved logging in when navigating from the Launcher to various Lunar Client links
- `launcher` (improvement) Improved various features related to Lunar Client Services

### 2025-06-23 00:00 · v2.20.0-2525 · game · 10 entries


**2d Items**

- `1.8-family` (fix) Fixed an issue where items continued to spin despite 2D items being enabled

**3rd Party Mods**

- `1.8-family` (fix) Fixed an issue where the FOV slider wasn't working properly when replaying in Flashback

**Emotes**

- `1.8-family` (fix) Fixed an issue where Jams weren't playing

**Hypixel Skyblock**

- `newer-only` (fix) Fixed an issue where the Hotspot Locator and Particles Marker were not functioning correctly while fishing on 1.21.5+
- `1.8-family` (fix) Fixed an issue where the Mythological Ritual's burial guess feature was not functioning correctly

**Locker**

- `1.8-family` (feature) Revamped the Cosmetic Menu with a sleek new UI and added many highly-requested features. Read more about these changes here

**Minecraft 1.21.6**

- `newer-only` (new version) Added Lunar Client support for Minecraft 1.21.6

**Pack Display**

- `1.8-family` (improvement) Added various features to Pack Display: Added an option to display either the First or Last pack on the HUD Added an option to show the pack's description on the HUD Added an option to show the pack extension on the HUD Added customizable title and description color replacement options, including mode selection (None, Full, White Text Only) and color pickers Added formatting toggles: Keep Bold, Italic, Underline, Strikethrough, Obfuscated Added option to move pack titles down on the HUD

**TNT Countdown**

- `1.8-family` (fix) Fixed an issue where TNT Countdown wasn't displaying the countdown

**Tier Tagger**

- `1.8.9` (feature) Added a new mod that displays rankings from multiple websites: mctiers.io and mctiers.com (modern versions only), and tiertests.com (1.8 only)

### 2025-06-30 00:00 · v2.20.1-2527 · game · 7 entries


**3D Skins**

- `1.8-family` (improvement) Added an option to show or hide other players' 3D layers

**Hypixel Skyblock**

- `1.8-family` (feature) Added various features for Garden Pests: Added GUI highlights for plots with pests Added GUI highlights for plots sprayed with the Sprayonator Added border outlines for pest-affected plots
- `1.8-family` (feature) Added various features/fixes for the Foraging Update: Added a HUD mod to track Forest Whispers Added a Heart of the Forest node level display Added an option to convert SB Menu Clicks to Command Fixed an issue with Etherwarp Preview

**Inventory**

- `1.8-family` (feature) Added a new mod with various inventory quality-of-life improvements

**Keystrokes**

- `1.8-family` (improvement) Added various improvements to Keystrokes: Added new keystroke animations with multiple styles and configuration options: Animation types, durations, color transitions (start, center, end), and timing functions (ease, linear, etc.) Added options for animation sync modes: Synced , Stacked , Half , Complete Introduced Grouped and Individual modes for keystroke layout: Grouped : Classic WASD + Space + Mouse layout Individual : Move keys freely and add custom ones Added new custom key support as child mods, including display name customization Added settings for spacebar thickness, CPS display, and custom key text

**Kill Sounds**

- `1.8-family` (feature) Added a new mod that lets you customize various different kill sounds played when killing a player

**Toggle Sprint**

- `1.8-family` (improvement) Added various improvements to Toggle Sprint: Added Icon Mode Added options to override text for flying, sprinting, sneaking Added options to override the vanilla keybinds for sprinting and sneaking

### 2025-06-30 04:00 · v3.4.0 · launcher · 6 entries


**Badlion Integration**

- `launcher` (feature) You can now launch Badlion directly from the Lunar Client Launcher

**Misc**

- `launcher` (fix) Fixed issues with the Minecraft not owned message showing up
- `launcher` (fix) Fixed various issues with Vanilla modpack settings
- `launcher` (improvement) Optimized initial Launcher startup times

**Versions**

- `launcher` (fix) Fixed an issue with incorrect subversions being selected
- `launcher` (fix) Fixed an issue with version descriptions not updating

### 2025-07-01 04:00 · v3.4.1-3 · launcher · 2 entries


**Misc**

- `launcher` (fix) Fixed an issue where Game instances were unable to communicate with the Launcher
- `launcher` (fix) Fixed various bugs related to Badlion launching

### 2025-07-12 04:00 · v3.4.4 · launcher · 6 entries


**Badlion Integration**

- `launcher` (improvement) Added additional telemetry for Badlion launching within Lunar Client
- `launcher` (improvement) Discord Rich Presence now only shows when Badlion is running
- `launcher` (improvement) Improved reliability when launching Badlion from Lunar Client

**Misc**

- `launcher` (improvement) Added separate buttons to open both the Game Logs and Launcher Logs folders
- `launcher` (improvement) Improved session authentication for when your login session expires
- `launcher` (improvement) Updated various dependencies for improved compatibility

### 2025-07-14 04:00 · v2.20.2-2529 · game · 8 entries


**Misc**

- `1.8-family` (feature) Added a link Twitch option to the social media dropdown
- `1.8-family` (fix) Fixed an issue where empty crash IDs would be copied to clipboard after a crash
- `1.8-family` (fix) Fixed an issue where subtitles could override the main title text with Apollo
- `1.8-family` (fix) Fixed various error handling and crash reporting issues

**Skyblock**

- `1.8-family` (feature) Added a new Skyblock dungeons feature called BetterMap that includes: Brand new Dungeon Map UI with player and puzzle tracking Dungeon run timeline with a scrub feature Boss room map New Spirit Leap GUI
- `1.8-family` (feature) Added low HP teammate alerts for Dungeons
- `1.8-family` (fix) Fixed a startup crash relating to the Skyblock Modpack

**User Interface**

- `1.8-family` (improvement) Updated the language selector user interface in-game

### 2025-07-17 04:00 · v2.20.3-2529 · game · 7 entries


**Armor Status**

- `1.8-family` (feature) Added new Armor Status features that include: Being able to change the durability's position Being able to hide durability for unbreakable items Being able to show armor toughness in protection

**Misc**

- `1.8-family` (fix) Fixed an issue with missing logs on legacy Minecraft versions
- `1.8-family` (fix) Fixed an issue with title scaling on MCC Island when using a non-default GUI scale
- `1.8-family` (fix) Fixed various issues relating to the Hypixel Skyblock Mod

**User Interface**

- `1.8-family` (feature) Added a Japanese Theme to the main menu for Jakura
- `1.8-family` (feature) Added a new screenshot upload modal when clicking Upload in chat
- `1.8-family` (fix) Fixed various UI issues related to components and error logging

### 2025-07-18 04:00 · v3.4.5-6 · launcher · 2 entries


**Misc**

- `launcher` (improvement) Added additional logging to help with Launcher support
- `launcher` (fix) Fixed drag and drop not working in various spots

### 2025-07-19 04:00 · v2.20.4-2529 · game · 2 entries


**Misc**

- `1.8-family` (feature) Added a notification for when a screenshot is opened in a browser
- `1.8-family` (improvement) Improved error tracking for in-game Settings

### 2025-07-29 04:00 · v3.4.7 · launcher · 9 entries


**Misc**

- `launcher` (feature) Added a "Just In Case You Missed" section to the Launcher
- `launcher` (fix) Fixed an issue where duplicate mods were being deleted
- `launcher` (fix) Fixed an issue with Badlion Launching for accounts without a Badlion account, prompting them to create one
- `launcher` (fix) Fixed an issue with how launch errors were reported to Lunar Client services
- `launcher` (fix) Fixed an issue with the width of the Allocated Memory slider in Settings
- `launcher` (fix) Fixed an issue with version dropdowns in the mod list where the incorrect version would be displayed
- `launcher` (improvement) Improved error reports to better match suggested solutions
- `launcher` (improvement) Improved performance in the Mission Control log viewer

**Resource Packs**

- `launcher` (feature) Added support to apply specific Resource Packs to Profiles and or Modpacks

### 2025-07-29 04:00 · v3.4.8 · launcher · 2 entries


**Misc**

- `launcher` (fix) Fixed an issue when contacting CurseForge and Modrinth providers
- `launcher` (fix) Fixed an issue with launch telemetry

### 2025-08-01 04:00 · v2.20.5-2531 · game · 18 entries


**Chat Mod**

- `1.8-family` (feature) Added a fullscreen hotkey for image previews
- `1.8-family` (feature) Added an option for creating command aliases
- `1.8-family` (feature) Added an option to toggle chat visibility with a keybind
- `1.8-family` (feature) Added more chat length options
- `1.8-family` (feature) Added username highlight effects like bold & italics

**Misc**

- `1.8-family` (fix) Fixed a crash issue when in a UI while teleporting/disconnecting
- `1.8-family` (fix) Fixed a rendering issue when in first-person for the 3D Skins Mod
- `1.8-family` (fix) Fixed an FPS bug caused by an unfocused game state
- `1.8-family` (fix) Fixed an issue where the server list would be slow to ping
- `1.8-family` (fix) Fixed various issues regarding cosmetic options
- `1.8-family` (fix) Fixed various part-hiding issues with the 3D Skins Mod

**Skyblock**

- `1.8-family` (feature) Added a Hypixel Timers HUD to improve timing in unstable servers
- `1.8-family` (feature) Added one flow Waterboard solver which now provides faster solution paths
- `1.8-family` (feature) Added the option to replace left-click with middle-click for specific menu interactions
- `1.8-family` (fix) Fixed an issue with Bettermap tracking for tab list emblems
- `1.8-family` (improvement) Improved the Etherwarp display's accuracy

**Totem Counter**

- `1.8-family` (new mod) Added our very own Totem Counter HUD that can also be shown in player nametags and the tab list

**WAILA**

- `1.8-family` (feature) Added various new features to the WAILA Mod, including: An option to see the light level An option to block coordinates An option to always show the HUD An option to see a block's break time

### 2025-08-04 04:00 · v2.20.6-7-2532 · game · 2 entries


**Skyblock**

- `1.8-family` (fix) Fixed compatibility issues with mob type detection
- `1.8-family` (fix) Fixed various issues regarding recent Hypixel Skyblock changes

### 2025-08-12 04:00 · v2.20.8-2533 · game · 9 entries


**1.21.5-8 Release**

- `newer-only` (new version) Added support for Minecraft versions 1.21.5-1.21.8 on Lunar Client

**Misc**

- `1.8-family` (fix) Fixed an issue with OptiFine Fast Render/Anti-aliasing, causing crashes and broken cosmetic previews
- `1.8-family` (fix) Fixed an issue with scrollable tooltips where Armor Status text would render above the tooltip background
- `1.8-family` (fix) Fixed an issue with scrollable tooltips where the background wouldn't move
- `1.8-family` (fix) Fixed an issue with the Hypixel Skyblock Mod where slayer events weren't being triggered
- `1.8-family` (fix) Fixed an issue with the Totem Counter Mod
- `1.8-family` (fix) Fixed various issues with in-game web rendering
- `newer-only` (improvement) Improved performance by enabling Turbo Entities on versions 1.21.5+

**Third Party Mods**

- `1.8-family` (new version) Bumped Fabric Loader to 0.17.2

### 2025-08-12 04:00 · v3.4.9 · launcher · 2 entries


**Misc**

- `launcher` (fix) Fixed an issue with default profiles not being selected for Minecraft versions 1.21.6+
- `launcher` (improvement) Improved the user interface for uninstalling modpack dependencies

### 2025-08-28 04:00 · v3.4.10 · launcher · 3 entries


**Misc**

- `launcher` (fix) Fixed an issue where you couldn't select a specific loader version for Vanilla Modpacks with Lunar Client features disabled
- `launcher` (fix) Fixed various issues related to Badlion Launching, including creating a Badlion account
- `launcher` (improvement) Improved error handling for various launching issues

### 2025-09-01 04:00 · v2.20.9-2536 · game · 12 entries


**Audio Subtitles**

- `1.8-family` (new mod) Added a new mod that allows you to customize the built-in Minecraft audio subtitles

**Misc**

- `1.8-family` (feature) Added a button to the Resource Packs menu that takes you directly to the resourcepacks.gg website
- `1.8-family` (feature) Added a tooltip to gifted cosmetics, emotes, and jams that also shows a gift message if provided
- `1.8-family` (feature) Added an option to the Tab Editor Mod that moves you to the first slot
- `1.8-family` (feature) Added the options to disable slot highlights and tooltips for server-specific GUIs using Apollo
- `1.8-family` (fix) Fixed an issue with Pets not being positioned accurately in the Locker
- `1.8-family` (fix) Fixed an issue with options being reset when switching between Minecraft versions

**Mob Size**

- `1.8-family` (new mod) Added a new mod that allows you to change the size of players, mobs, and NPCs

**Nametags**

- `1.8-family` (feature) Added a separate toggle to hide player nametags only
- `1.8-family` (feature) Added the ability to change your nametag color
- `1.8-family` (feature) Added the ability to hide nametags in F1

**Skyblock**

- `1.8-family` (improvement) Improvements to the Garden Pest features that include: Added a keybind that teleports you to plots containing pests Reduced the maximum height that the plot borders render to

### 2025-09-01 05:00 · v2.20.10-2536 · game · 1 entries


**Third Party Mods**

- `newer-only` (fix) Removed support for Flashback on 1.21.2 and 1.21.3

### 2025-09-04 05:00 · v2.20.11-2536 · game · 11 entries


**Jams**

- `other` (fix) Fixed an issue where looped Jams were broken
- `other` (fix) Fixed an issue with the emote wheel playing Jams multiple times at once
- `other` (improvement) Improved the load speeds of Jams, making them play much smoother

**Misc**

- `1.8-family` (fix) Fixed a cosmetic visibility issues when removing the second skin layer
- `1.8-family` (fix) Fixed a rendering issue caused by opening game menus
- `1.8-family` (fix) Fixed an issue where resetting options to default didn't work in Better Sounds Mod
- `1.8-family` (fix) Fixed an issue with titles using the incorrect duration on Apollo
- `1.8-family` (fix) Fixed various issues with the Block Overlay Mod

**Skyblock**

- `1.8-family` (feature) Added more foraging features, including Hideonleaf, Invisibug, and Mudworm highlights
- `1.8-family` (fix) Fixed an issue with the Farming HUD caused by a Skyblock update
- `1.8-family` (improvement) Improved the default profile for Skyblock by enabling more features

### 2025-09-09 05:00 · v2.21.0-2537 · game · 4 entries


**Misc**

- `1.8-family` (fix) Fixed various crash issues from occurring in-game
- `1.8-family` (improvement) Updated to the latest version of NEU for Skyblock

**Modpacks**

- `other` (improvement) Improved how pre-installed Fabric Mods are installed in Modpacks
- `other` (improvement) Improved the compatibility and stability of Fabric Mod Loading

### 2025-09-09 06:00 · v3.5.0 · launcher · 4 entries


**Explore Page**

- `launcher` (feature) Released our very own in-built Explore page: You're able to browse and install Mods, Modpacks, and even Resource Packs

**Misc**

- `launcher` (fix) Fixed an issue where Mods wouldn't update correctly when using the search bar
- `launcher` (fix) Fixed an issue with telemetry collection for Lunar Client services
- `launcher` (fix) Fixed issues with module selection and version display in the Vanilla Settings page

### 2025-09-15 05:00 · v2.21.1-2538 · game · 10 entries


**Hypixel Bedwars**

- `1.8-family` (feature) Added an option to change the bed color in the practice gamemode
- `1.8-family` (feature) Added game timers and trap alert customization features

**Misc**

- `1.8-family` (fix) Fixed a keybind handling issue with the Totem Counter Mod
- `1.8-family` (improvement) Improved HUD scaling capabilities and caching issues
- `1.8-family` (improvement) Improved memory usage and random lag spikes

**Skyblock**

- `1.8-family` (feature) Added various new features to Skyblock dungeons including: Terracotta spawn timer for Floor 6 F7/M7 tick timers and Terminal Status HUD Secret collection chime and chest highlighting Invincibility timer HUD for Second Wind abilities Unfinished terminal waypoints for F7/M7 dungeons The option to hide non-starred mob nametags
- `1.8-family` (fix) Fixed issues with the Enderman Slayer phase detector and timer
- `1.8-family` (fix) Fixed issues with the arrow align solver and simon says solver

**Tier Tagger**

- `1.8-family` (feature) Added keybinds for quick source and gamemode switching
- `1.8-family` (feature) Added support for multiple tier tracking websites and customization options

### 2025-09-19 06:00 · v3.5.1 · launcher · 5 entries


**Misc**

- `launcher` (feature) Added profile-based shaders so you can save different shaderpacks per profile
- `launcher` (feature) Added support for installing Resource Packs from CurseForge/Modrinth modpacks
- `launcher` (feature) Added viewing and editing Rewinds to the Discord RPC
- `launcher` (fix) Fixed an issue with loader detection when downloading certain CurseForge modpacks
- `launcher` (improvement) Improved how online friends load when starting the Launcher

### 2025-09-20 05:00 · v2.21.2-2538 · game · 6 entries


**Misc**

- `newer-only` (fix) Fixed a rendering issue with the Shiny Pots Mod on 1.21.5+
- `1.8-family` (fix) Fixed an issue where preview effects would disappear on the Potion Status Mod
- `1.8-family` (fix) Fixed an issue with the audio subtitle sync setting not showing an enable warning and breaking settings
- `1.8-family` (improvement) Improved how option changes are tracked for Apollo
- `1.8-family` (improvement) Improved various backend processes for smoother performance and stability

**Rewind**

- `1.8-family` (new mod) Added our very own game replay/editor system called Rewind: You can record, replay, and render your gameplay with our built-in editor You can use multiple gameplay tracks, markers, and custom video resolutions

### 2025-09-25 05:00 · v2.21.3-2539 · game · 12 entries


**Misc**

- `1.8-family` (fix) Fixed various GUI rendering issues affecting Spirit Leap UI, Horse Stats Mod, and other HUD elements
- `1.8-family` (improvement) Improved tooltips with smoother scrolling, zoom and scaling, and better mod compatibility

**Rewind**

- `1.8-family` (fix) Fixed an issue where microphone recording wouldn't initialize
- `newer-only` (fix) Fixed an issue where you could get disconnected from servers 1.20.2+ if shadow or auto record was enabled
- `1.8-family` (fix) Fixed auto-recording not stopping when server connection failed
- `1.8-family` (fix) Fixed compatibility issues with the Menu Blur and Color Saturation Mod
- `1.8-family` (fix) Fixed interactions with the Recording HUD
- `1.8-family` (fix) Fixed items use animations not working with the Animatium Mod
- `1.8-family` (fix) Fixed recording issues that could cause errors on Fabric
- `1.8-family` (fix) Fixed the emotes playback resetting when rewinding/fast-forwarding
- `1.8-family` (fix) Fixed various compatibility issues with keybinds in the editor
- `1.8-family` (improvement) Improved performance by increasing the frame rate in the editor

### 2025-09-27 05:00 · v2.21.4-2539 · game · 13 entries


**Resource Pack Preview**

- `1.8-family` (feature) Added resource pack previews that show examples of the items before selecting them

**Rewind**

- `1.8-family` (feature) Added an option to change the bitrate when exporting
- `1.8-family` (feature) Added an option to change the camera speed when in the flight preview mode
- `1.8-family` (feature) Added support for 240 FPS project framerates
- `1.8-family` (fix) Fixed an issue caused by rendering frames with no gameplay
- `1.8.9` (fix) Fixed an issue where UI interactions wouldn't work on Forge 1.8
- `1.8-family` (fix) Fixed an issue where sounds wouldn't play based on the camera position on legacy versions
- `1.8-family` (fix) Fixed an issue where teleporting would send you to the wrong spot
- `1.8-family` (fix) Fixed an issue where the game would crash when opening the pause screen on modern versions
- `1.8-family` (fix) Fixed an issue where the mods disabled notification would repeat anytime you went back in time
- `newer-only` (fix) Fixed an issue with attack indicators and charge time animations not working on versions 1.12+
- `1.8-family` (improvement) Improved exporting by using the last export path as the default path
- `1.8-family` (improvement) Improved mouse movement tracking and fast rewinding accuracy

### 2025-10-03 05:00 · v2.21.5-2540 · game · 11 entries


**Misc**

- `1.8-family` (feature) Added in-game/desktop notification triggers to the Auto Text Actions Mod
- `1.8-family` (feature) Added the ability to place blocks while holding both LMB and RMB when Block Hit is enabled
- `1.8-family` (fix) Fixed an issue where Lunar+ cosmetics would cause errors
- `1.8-family` (improvement) Improved performance for in-game cosmetic loading
- `1.8-family` (improvement) Improved the organization of Mod options, making large mods easier to navigate

**Navigator**

- `1.8-family` (feature) Added our new Navigator system that replaces the old Waypoints UI and includes: Import/export options for sending and receiving waypoints Waypoint grouping, rendering configuration, and streamer mode options

**Rewind**

- `1.8-family` (fix) Fixed a crash issue caused by the server address field being empty
- `1.8-family` (fix) Fixed an issue where cosmetics on other players wouldn't be snapshotted
- `1.8-family` (fix) Fixed an issue where game logs would being spammed
- `1.8-family` (fix) Fixed issues with Shadow Rewind causing glitches with playback
- `1.8-family` (improvement) Improved the performance of attack indicators to be more accurate

### 2025-10-04 05:00 · v2.21.6-2540 · game · 4 entries


**Misc**

- `1.8-family` (fix) Fixed an issue where mod option categories could be duplicated
- `1.8-family` (improvement) Improved the organization of options within mod settings

**Skyblock**

- `1.8.9` (fix) Fixed an issue with terminal solvers rendering too dark on 1.8
- `1.8-family` (fix) Fixed an issue with tooltips displaying incorrectly inside terminal solvers

### 2025-10-10 08:00 · v2.21.7-2541 · game · 7 entries


**Misc**

- `1.8-family` (feature) Added an option to Apollo to hide incompatible or version-specific options
- `newer-only` (feature) Added support for ReplayMod on Minecraft versions 1.21.1 to 1.21.8
- `1.8-family` (fix) Fixed various issues with the Hypixel Skyblock Mod
- `1.8-family` (improvement) Improved mod sorting to prioritize searched mod names over options

**Rewind**

- `1.8-family` (feature) Added an option to lower the framerate when exporting videos
- `1.8-family` (fix) Fixed an issue with pausing in the editor that caused weird movement
- `1.8-family` (fix) Fixed various issues with attack indicators where they wouldn't hide properly when disabled

### 2025-10-10 06:00 · v3.5.2 · launcher · 5 entries


**Misc**

- `launcher` (fix) Fixed a rate limit issue on the Explore Page by caching previous results
- `launcher` (fix) Fixed an issue where Modpack game versions wouldn’t update correctly
- `launcher` (fix) Fixed an issue where users could get stuck on an invalid branch
- `launcher` (fix) Fixed an issue with Shader and Resource Pack installations on Windows
- `launcher` (fix) Fixed various UI issues and improved the overall interface behavior

### 2025-10-12 08:00 · v1.0.0 · website · 1 entries


**New Store**

- `site` (note) Released our completely redesigned Lunar Client Store with many updates, including: Added filtering options like colors and tags Added trending and latest packages sections Added sorting options like popularity, name, and price Added cosmetic collections to browse cosmetic drops Improved cosmetic searching to also include history

### 2025-10-15 08:00 · v2.21.8-2542 · game · 6 entries


**Badges**

- `1.8-family` (feature) Added our new Badges System that can add a badge to your nametag, tab list, and friends overlay!

**Rewind**

- `1.8-family` (fix) Fixed a black screen issue when using Anti-Aliasing on Optifine
- `1.8-family` (fix) Fixed an issue where ghost blocks would appear when fast-forwarding
- `1.8-family` (fix) Fixed an issue where saving projects with invalid names would break
- `1.8-family` (fix) Fixed an issue where the Motion Blur Mod wouldn't enable correctly
- `1.8-family` (improvement) Improved the audio recording quality when using a microphone

### 2025-10-15 11:00 · v2.21.9-2542 · game · 1 entries


**Rewind**

- `1.8-family` (fix) Fixed a potential crash issue caused by the record microphone feature

### 2025-10-18 11:00 · v2.21.10-2542 · game · 3 entries


**Misc**

- `1.8-family` (feature) Added the new Pity Widget to Hypixel Skyblock Mod
- `1.8-family` (fix) Fixed mod incompatibility with Wynntils and ViaFabricPlus
- `1.8-family` (improvement) Improved the reliability of how Tab Logos are loaded

### 2025-10-30 11:00 · v2.21.11-2544 · game · 9 entries


**Markers Mod**

- `1.8-family` (feature) Added our new Markers Mod, allowing you to: Ping blocks, item stacks, and mobs See markers placed by your teammates See markers on the Minimap and Direction HUD

**Misc**

- `1.8-family` (feature) Added a custom Halloween-themed main menu
- `newer-only` (feature) Added new fog customization options for versions 1.21.6+
- `1.8-family` (feature) Added the ability to see your Hypixel Team/Party with Team View and Direction HUD
- `1.8-family` (fix) Fixed an issue with resource loading when switching Resource Packs
- `1.8.9` (improvement) Improved overall performance on 1.8 and modern versions

**Skyblock**

- `1.8-family` (feature) Added various new features to Skyblock Dungeons, including: Toxic Rain slime highlights Trade menu item highlighting Spider’s Den Rain events timer Timers for F3 Professor Fire Freeze Optional icons for text-based HUDs Dungeon item quality displayed in item lore Dungeon Breaker pickaxe HUD showing charges Dungeon teammate highlights showing class, name, and health Auto-requeue for Dungeons & Kuudra and chest looted announcements New HUDs for Milestones, Blessings, Arrow Poison, Skeleton Helmet, and Healing Circles
- `1.8-family` (fix) Fixed arrow align solver, terminal solvers, and other dungeon mechanics

**Third Party Mods**

- `1.8-family` (feature) Bumped Fabric Loader to 0.17.3

### 2025-11-03 07:00 · v3.5.3 · launcher · 9 entries


**Misc**

- `launcher` (feature) Added additional telemetry for users uninstalling the Launcher
- `launcher` (feature) Added support for ARM64 runtimes when Vanilla Launching
- `launcher` (fix) Fixed a Fabric Loader error and improved UI stability
- `launcher` (fix) Fixed an error with the Explore Page caused by searching for Modrinth projects
- `launcher` (fix) Fixed an issue where the Mission Control window couldn't be minimized
- `launcher` (fix) Fixed an issue where the Terms modal wouldn't render properly
- `launcher` (fix) Fixed an issue with mod/profile compatibility handling when installing mods from the Explore Page
- `launcher` (fix) Fixed issues with Quick Join selecting the incorrect recommended version
- `launcher` (fix) Fixed the Update All logic for CurseForge Modpacks

### 2025-11-06 12:00 · v2.21.12-2545 · game · 23 entries


**Misc**

- `1.8-family` (fix) Added a 'Don't show me again' checkbox to the waypoint deletion modal
- `newer-only` (fix) Fixed a crashing issue when launching 1.21.8 Fabric
- `1.8-family` (fix) Fixed a shader issue caused by render regions being enabled
- `1.8-family` (fix) Fixed an issue where block lighting would flicker with Full Bright enabled
- `1.8-family` (fix) Fixed an issue where you couldn't click marker types in the Markers Mod
- `1.8-family` (fix) Fixed an issue with Nametag rendering on modern versions and color issues when using custom fonts
- `1.8-family` (fix) Fixed various sizing and scrolling issues with Tooltips

**Rewind**

- `1.8-family` (feature) Added an ability to select multiple layers
- `1.8-family` (feature) Added an option to Export Screenshots
- `1.8-family` (feature) Added an option to change the Microphone Input Device
- `1.8-family` (feature) Added an option to to pause a recording when the game is paused
- `1.8-family` (feature) Added support for recording Ping and Clock Mod values
- `1.8-family` (fix) Fixed an issue where Menu Blur made the screen darker than intended
- `1.8-family` (fix) Fixed an issue where boats wouldn't move
- `1.8-family` (fix) Fixed an issue where camera paths would jitter at large coordinates
- `1.8-family` (fix) Fixed an issue where the Editor would white screen when fast forwarding on modern versions
- `1.8-family` (fix) Fixed an issue where the Skyblock mod wouldn't load when starting a recording
- `1.8-family` (fix) Fixed an issue where the camera FOV would always reset when opening the Editor
- `1.8-family` (fix) Fixed an issue with Shadow Recording missing some data
- `1.8-family` (fix) Fixed an issue with block placement being delayed
- `1.8-family` (fix) Fixed an issue with the particle mods' Always Show Sharpness option not working

**Skyblock**

- `1.8-family` (feature) Added the ability to view Auction pricing data in item tooltips
- `1.8-family` (fix) Fixed an issue where Dungeon Secrets wouldn't be detected when found

### 2025-11-08 12:00 · v2.21.13-2545 · game · 3 entries


**Misc**

- `1.8-family` (fix) Fixed an issue where puddles wouldn’t appear with shaders when the Weather Mod rain was enabled
- `1.8-family` (fix) Fixed an issue with the Keystrokes Mod not enabling properly
- `1.8-family` (improvement) Improved the Chest Claim Helper to support the new Croesus and Vesuvius changes on Hypixel Skyblock

### 2025-11-08 07:00 · v3.5.4 · launcher · 6 entries


**Misc**

- `launcher` (fix) Fixed a compatibility issue caused by AMD drivers
- `launcher` (fix) Fixed an issue where the Explore Page wouldn't filter by game version properly
- `launcher` (fix) Fixed an issue with carousel images re-downloading unnecessarily
- `launcher` (fix) Fixed display issues with the disk usage in Storage Settings
- `launcher` (fix) Fixed the Update All button changing the mod loader incorrectly
- `launcher` (improvement) Improved authentication reliability and cache handling

### 2025-11-09 12:00 · v2.21.14-2546 · game · 1 entries


**Misc**

- `1.8-family` (fix) Fixed a crashing issue with the Mob Size Mod caused by the Weather Changer Mod

### 2025-11-11 07:00 · v3.5.5 · launcher · 5 entries


**Misc**

- `launcher` (feature) Added a JVM arguments setting to all profile types (Lunar, Vanilla, Modpack, Badlion)
- `launcher` (fix) Fixed AMD driver issues, so that our previous fix only applies to the specific driver version that needs it
- `launcher` (fix) Fixed an issue where Modrinth modpacks wouldn't reinstall properly after deleting them
- `launcher` (fix) Fixed an issue where loader icons on Vanilla profiles would be missing
- `launcher` (fix) Fixed an issue with installing mods caused by dragging in .mrpack files

### 2025-11-13 07:00 · v3.5.6 · launcher · 2 entries


**Misc**

- `launcher` (feature) Fixed a compatibility issue with Linux, where UI elements would appear small on higher resolutions

**Mission Control**

- `launcher` (feature) Redesigned Mission Control and Console, introducing new features such as: Added log searching, filters, and improved navigation Added the ability to view old log files Added options to hide sensitive information Added customization options for the log viewer

### 2025-11-15 07:00 · v3.5.7 · launcher · 1 entries


**Misc**

- `launcher` (fix) Fixed the AMD driver issue for the newest driver version

### 2025-11-17 12:00 · v2.21.15-2547 · game · 32 entries


**Chat**

- `1.8-family` (feature) Added a Right Click to Copy option

**Chunk Borders**

- `1.8-family` (feature) Added Chunk thickness sliders
- `1.8-family` (feature) Added a toggle keybind

**Coordinates**

- `1.8-family` (feature) Added a Hide Biome Prefix option
- `1.8-family` (feature) Added a Hide C option
- `1.8-family` (feature) Added a Round Locations option

**Damage Tint**

- `1.8-family` (feature) Added a Heartbeat audio volume slider

**FOV Changer**

- `1.8-family` (feature) Added a Dynamic Aiming FOV option
- `1.8-family` (feature) Added a Dynamic Sprint FOV option
- `1.8-family` (feature) Added a Dynamic Status Effect FOV option
- `1.8-family` (feature) Added a Smooth FOV Transition option

**FPS**

- `1.8-family` (feature) Added a Reversed Order option

**Hitbox**

- `1.8-family` (feature) Added a Max Showable Distance option
- `1.8-family` (feature) Added line width and formatting options

**Minimap**

- `1.8-family` (feature) Added formatting options to the Show Biome option
- `1.8-family` (feature) Added formatting options to the Show World Clock option

**Misc**

- `1.8-family` (feature) Added a toggle keybind for Full Bright in the Lighting Mod
- `1.8-family` (feature) Added a toggle keybind for greyscale in the Color Saturation Mod
- `1.8-family` (fix) Fixed a compatibility issue with the Fabric Loader when downgrading
- `1.8-family` (fix) Fixed a crashing issue caused by the Hitbox Mod
- `1.8-family` (fix) Fixed an issue where the Stopwatch Mod would keep ticking even when stopped

**Nick Hider**

- `1.8-family` (feature) Added a Custom Suffix option to the Hidden Player Prefix option
- `1.8-family` (feature) Added a Hide Hypixel Lobby ID option

**Reach Display**

- `1.8-family` (feature) Added a Highlight Players in Range optio
- `1.8-family` (feature) Added a Reversed Order option
- `1.8-family` (feature) Added a Show 0 Blocks option

**Resource Pack Preview**

- `1.8-family` (feature) Added support for showing hearts, crit particles, and sharpness particles in previews
- `1.8-family` (improvement) Improved pack previews to cycle through multiple textures instead of one static image

**Scoreboard**

- `1.8-family` (feature) Added a Header Color option

**Third Party Mods**

- `1.8-family` (feature) Bumped Fabric Loader to 0.18

**Time Changer**

- `1.8-family` (feature) Added an Overworld Sky type preset option

**Zoom**

- `1.8-family` (feature) Added a Scroll Zoom Speed option

### 2025-11-22 07:00 · v3.5.8-9 · launcher · 5 entries


**Misc**

- `launcher` (feature) Added Java launch hooks and Environment Variable support
- `launcher` (feature) Added a Linked Socials section to Account Settings
- `launcher` (feature) Added a store coins display to the topbar
- `launcher` (fix) Fixed an infinite scrolling issue with CurseForge projects
- `launcher` (fix) Fixed an issue with installing Shader Packs through a Modpack

### 2025-11-28 06:00 · v2.21.16-2548 · game · 8 entries


**Misc**

- `1.8-family` (feature) Added an Auto option for the Use Minecraft Scale setting and set it as the default
- `1.8-family` (fix) Fixed an issue with Rewind that caused a memory leak with Fabric
- `newer-only` (fix) Fixed an issue with the Apollo transfer module for versions 1.16.5+

**Skyblock**

- `1.8-family` (feature) Added Customizable Inventory Buttons that run commands when clicked
- `1.8-family` (fix) Fixed a rendering issue with the Terracotta Respawn Timer
- `1.8-family` (fix) Fixed various issues with the Rabbit Collection Overlay
- `1.8-family` (improvement) Improved the functionality of the Blood Camp Helper for better performance

**Sprays**

- `1.8-family` (feature) Added our new Sprays cosmetic, letting you decorate any flat block surface

### 2025-11-28 08:00 · v3.5.10 · launcher · 9 entries


**Misc**

- `launcher` (feature) Added the ability to import and export Lunar Client Profiles
- `launcher` (fix) Fixed loading placeholders when social data hasn’t loaded yet
- `launcher` (fix) Fixed missing usernames and avatars for linked social accounts

**Mission Control**

- `launcher` (feature) Added a button to view the Minecraft Wiki
- `launcher` (feature) Added a toggle to hide or show the Minecraft & or Skyblock Wikis in Settings
- `launcher` (feature) Added various navigation controls for Wikis
- `launcher` (fix) Fixed an issue with switching to live logs when viewing older logs
- `launcher` (fix) Fixed issues with auto-scroll stopping during large log bursts
- `launcher` (improvement) Improved console scrolling and log search navigation

### 2025-12-02 06:00 · v2.21.17-2549 · game · 3 entries


**Misc**

- `1.8-family` (fix) Fixed cases where the Fabric client branding was missing or incorrect
- `1.8-family` (fix) Fixed incorrect version information being shown for certain Fabric mods
- `1.8-family` (fix) Fixed issues that caused some Fabric mods to load in the wrong order

### 2025-12-10 06:00 · v3.5.11-12 · launcher · 5 entries


**Misc**

- `launcher` (feature) Added PayNow checkout support for servers to utilize through the Apollo API
- `launcher` (feature) Added a new Account Menu button to the topbar
- `launcher` (feature) Added an option to automatically show the Launcher on startup
- `launcher` (fix) Fixed an issue where newly created profiles were not being saved properly
- `launcher` (improvement) Improved MacOS traffic light positioning with the embedded browser and checkout overlays

### 2025-12-11 06:00 · v2.21.18-2550 · game · 14 entries


**Misc**

- `1.8-family` (feature) Added confirmation screens for when joining potentially unsafe servers
- `1.8-family` (feature) Added new Server Safety settings, including options to remember trusted servers and links
- `1.8-family` (feature) Added various small features to the Crosshair, Direction HUD, Weather Changer, Particle Changer, Item Counter, and Scrollable Tooltip Mods
- `1.8-family` (feature) Added warnings before opening potentially harmful links
- `1.8-family` (improvement) Improved Server Star visuals with clearer icons and better sizing

**Shields Mod**

- `1.8-family` (new mod) Added a new Shields Mod, improving shield behavior and visuals in combat

**Skyblock**

- `1.8-family` (feature) Added an option to the Mouse Lock feature to automatically lock your mouse when you hold a farming tool
- `1.8-family` (feature) Added custom enchant colors, replacing roman numerals, and hiding vanilla enchant options
- `1.8-family` (fix) Fixed false Diana event detections caused by pets
- `1.8-family` (fix) Fixed incorrect dragon health displays and dungeon score calculations
- `1.8-family` (fix) Fixed issues with split timers causing errors during failed runs
- `1.8-family` (improvement) Improved Action Bar HUD customization and rendering options
- `1.8-family` (improvement) Improved dungeon and timer accuracy to better handle lag and inventory interactions

**Third Party Mods**

- `1.8-family` (feature) Bumped Fabric Loader to 0.18.1

### 2025-12-11 06:00 · v3.5.13 · launcher · 3 entries


**Misc**

- `launcher` (feature) Added a new setting to control whether other players can see which cosmetics you own
- `launcher` (feature) Added support for Datapacks in the Explore page, allowing you to browse and install them just like mods and resource packs
- `launcher` (improvement) Improved GPU compatibility by applying the latest AMD driver fixes

### 2025-12-14 06:00 · v3.5.14 · launcher · 2 entries


**Misc**

- `launcher` (fix) Fixed custom JVM arguments not applying to non-Vanilla launches
- `launcher` (improvement) Improved the detection of bad AMD GPU driver versions

### 2025-12-15 06:00 · v2.21.19-2551 · game · 13 entries


**Apollo**

- `1.8-family` (feature) Added PayNow checkout support for servers to utilize
- `1.8-family` (feature) Added a new Mod Status API, allowing the client to send and retrieve the current value of any mod or mod setting

**Misc**

- `1.8-family` (feature) Added display entity support to TierTagger for better text rendering alongside nametags
- `1.8-family` (fix) Fixed an issue where cosmetics could appear expired before their actual expiry date
- `1.8-family` (fix) Fixed nametag alignment and rendering issues, including SVC icons not appearing
- `1.8-family` (fix) Fixed support for various Fabric libraries and configuration files
- `1.8-family` (improvement) Improved overall feature reliability when joining or leaving servers

**Skyblock**

- `1.8-family` (feature) Added Dungeon Routes, allowing you to create and follow optimized paths during dungeon runs
- `1.8-family` (feature) Added automatic burrow sharing and improved alerts for the Diana event
- `1.8-family` (feature) Added chat-based waypoints and a hotkey to quickly share your coordinates
- `1.8-family` (feature) Added smarter Diana burrow estimates by using information from nearby burrows
- `1.8-family` (improvement) Improved Diana event accuracy by reducing false detections and refining estimates

**Third Party Mods**

- `1.8-family` (feature) Bumped Fabric Loader to 0.18.2

### 2025-12-17 06:00 · v2.21.20-2551 · game · 4 entries


**Misc**

- `1.8-family` (fix) Fixed a rare crash with the Skyblock Mod that could occur when player data wasn’t fully available
- `1.8-family` (improvement) Improved how mod and setting changes are sent to servers to prevent interruptions when using the Apollo API

**Stopwatch**

- `1.8-family` (feature) Added support for creating multiple custom timers
- `1.8-family` (improvement) Improved the settings layout for a clearer and more organized experience

### 2025-12-18 06:00 · v3.5.15 · launcher · 4 entries


**Auth**

- `launcher` (improvement) Improved account sign-in stability and reliability
- `launcher` (improvement) Reduced issues that could cause repeated login or token errors

**Misc**

- `launcher` (fix) Fixed excessive profile refreshing that could impact launcher performance
- `launcher` (improvement) Improved handling of unexpected communications between the game and launcher

### 2025-12-24 06:00 · v3.5.16 · launcher · 5 entries


**Misc**

- `launcher` (fix) Fixed the friends list positioning for when alerts are visible
- `launcher` (fix) Fixed the settings button opening the wrong page in specific module configurations

**Modpacks**

- `launcher` (feature) Added a sort by alphabetical order option in Modpacks for quicker access
- `launcher` (improvement) Improved modpack list performance, especially with large collections

**Notifications**

- `launcher` (feature) Added our newly revamped Notification viewer, now integrated directly into the top bar

### 2025-12-26 06:00 · v2.21.21-2551 · game · 18 entries


**Misc**

- `1.8-family` (fix) Fixed MiniMe pets missing parts of skin layers
- `newer-only` (fix) Fixed a memory leak when reloading Resource Packs on newer versions 1.21.6+
- `1.8-family` (fix) Fixed rain from the Weather Mod, incorrectly granting Riptide access
- `1.8-family` (fix) Fixed the Show Item component not working on 1.7.10
- `1.8-family` (improvement) Improved cosmetic handling to prevent duplicate or incorrectly expiring cosmetics

**Outfits**

- `1.8-family` (feature) Added support for Outfits, allowing you to bundle cosmetics, badges, and skins together!

**Skyblock**

- `1.8-family` (feature) Added a mob hit shield display for the Gaia Construct
- `1.8-family` (feature) Added highlights for Spirit Bear encounters
- `1.8-family` (feature) Added new Greenhouse features to Skyblock, including: Added a DNA Analyzer puzzle solver Added support for new crops in the farming HUD Added farming tool level display as item stack size Improved crop tracking for updated farming tools Removed the crop RNG tracker from farming tools
- `1.8-family` (feature) Added new M7 helpers, including dragon kill boxes and relic waypoints
- `1.8-family` (feature) Added party finder enhancements, including player counts, missing class indicators, and improved tooltips
- `1.8-family` (feature) Added player stat previews when joining party finder groups
- `1.8-family` (fix) Fixed Diana-related logic running outside of the Hub
- `1.8-family` (fix) Fixed beacon rendering issues in Kuudra-related features
- `1.8-family` (fix) Fixed stability and behavior of the terminal solver
- `1.8-family` (improvement) Improved Spirit-related features by merging them for better clarity
- `1.8-family` (improvement) Improved farming accuracy by correctly accounting for cultivating levels

**Third Party Mods**

- `1.8-family` (feature) Bumped Fabric Loader to 0.18.3

### 2025-12-27 06:00 · v2.21.22-2551 · game · 2 entries


**Misc**

- `1.8-family` (feature) Added our updated New Year’s event with new dates
- `1.8-family` (fix) Fixed an issue that caused crashes when loading cosmetics

## 2026

### 2026-01-09 06:00 · v2.21.23-2602 · game · 8 entries


**F3 Display Mod**

- `1.8-family` (new mod) Added a brand new customizable F3 Display Mod that includes: The ability to create and manage multiple F3 modules Options to move, recolor, realign, and toggle individual debug elements

**Misc**

- `newer-only` (feature) Added ReplayMod support for Minecraft 1.21.9–1.21.11
- `1.8-family` (feature) Added a prompt to toggle the Lighting mod on/off when enabling Shaders
- `1.8-family` (fix) Fixed cosmetic visibility settings hiding Minecraft and OptiFine capes
- `1.8-family` (fix) Fixed issues with entity glow behavior when using Turbo mode
- `newer-only` (fix) Fixed name tag spacing issues on newer versions 1.21.9+

**Third Party Mods**

- `1.8-family` (feature) Bumped Fabric Loader to 0.18.4

**Versions**

- `newer-only` (feature) Added support for Minecraft version 1.21.11

### 2026-01-12 06:00 · v3.5.17 · launcher · 9 entries


**Misc**

- `launcher` (fix) Fixed an issue with the top bars drag area being broken
- `launcher` (improvement) Improved UI updating behavior to support smoother updates across versions
- `launcher` (improvement) Improved authentication reliability to prevent failed or hanging login attempts
- `launcher` (improvement) Improved crash handling to provide clearer feedback when crashes occur
- `launcher` (improvement) Improved window handling to support running multiple instances more reliably

**Mission Control**

- `launcher` (feature) Added the ability to filter logs by type (info, warnings, errors)

**Setttings**

- `launcher` (feature) Added a direct link for users interested in helping translate Lunar Client
- `launcher` (feature) Added an option to close the Game when the Launcher closes
- `launcher` (feature) Added language completeness indicators to help identify fully translated languages

### 2026-01-19 06:00 · v2.21.24-2602 · game · 7 entries


**Misc**

- `1.8-family` (feature) Added Armor Trim support to emotes
- `1.8-family` (feature) Added missing icons for newly added mods
- `1.8-family` (fix) Fixed an issue with Lunar+ colors not updating correctly for the local player
- `1.8-family` (fix) Fixed the render order for armor trims and leather overlays with Turbo Entities

**Skyblock**

- `1.8-family` (feature) Added a Chest Profit Calculator to evaluate dungeon/Kuudra chest rewards
- `1.8-family` (improvement) Improved Terminal Solver with a new 4-device helper
- `newer-only` (improvement) Improvements to the Mythological Ritual Event, including: Added a solver for the Sphinx trivia challenge Added a mob nametag HUD for tracking melee hits and shuriken usage Improved particle handling for burrow waypoints on 1.21 Improved the Mythological Ritual event guessing accuracy Fixed a memory leak related to Diana burrow tracking

### 2026-01-20 06:00 · v3.5.18 · launcher · 11 entries


**Auth**

- `launcher` (fix) Fixed an issue caused by changing your Minecraft username
- `launcher` (fix) Fixed issues requiring users to re-authenticate unnecessarily

**Misc**

- `launcher` (fix) Fixed navigation issues when opening Settings from various parts of the Launcher
- `launcher` (fix) Fixed the mods page briefly showing old information when switching profiles
- `launcher` (fix) Fixed various layout issues across all of the Launcher pages
- `launcher` (improvement) Improved handling of deep links opened from external sources
- `launcher` (improvement) Improved the design of dropdowns on the Versions page

**Profiles**

- `launcher` (feature) Added a new Profile Settings modal, replacing the old Settings tab
- `launcher` (fix) Fixed a visual issue with the profile selector on the Versions page
- `launcher` (fix) Fixed an issue where you could create profiles with duplicate names
- `launcher` (fix) Fixed an issue with mod loader icons not appearing correctly

### 2026-01-23 06:00 · v3.5.19 · launcher · 2 entries


**Auth**

- `launcher` (fix) Fixed an issue with the reconnect logic to Lunar Client services

**Misc**

- `launcher` (fix) Fixed an issue where the Launch button could incorrectly reset to Ready while the game was launching

### 2026-01-28 06:00 · v2.21.25-2605 · game · 11 entries


**Misc**

- `1.8-family` (fix) Fixed Sound Mod options not initializing correctly
- `1.8-family` (fix) Fixed an issue where unformatted text would appear in the UI of Rewind
- `1.8-family` (improvement) Improved login and session handling, including new error messages

**Performance**

- `1.8-family` (fix) Fixed a memory leak with Elytra Cloaks and Mini-Me textures
- `1.8-family` (improvement) Improved launch times for repeat launches that use Fabric by ~30%

**Skyblock**

- `1.8-family` (feature) Added a Storage Overlay
- `1.8-family` (fix) Fixed an compatibility error with the SkyHanni Mod
- `1.8-family` (fix) Fixed an issue with the Target Practice device solver, as it could reset incorrectly
- `1.8-family` (improvement) Improved arrow reliability for Mythological Ritual guesses
- `1.8-family` (improvement) Improved the searchability and discovery of Diana features

**Third Party Mods**

- `newer-only` (feature) Added Flashback Mod support to 1.21.9-1.21.10

### 2026-02-04 06:00 · v2.21.26-2606 · game · 3 entries


**Misc**

- `1.8-family` (improvement) Improved account security and overall authentication reliability

**Skyblock**

- `1.8-family` (feature) Added protection to prevent clicking terminals too quickly after opening them
- `1.8-family` (fix) Fixed a crash caused by the Skyblocker Mod when using Smooth AOTE

### 2026-02-04 06:00 · v2.21.27-2606 · game · 3 entries


**Misc**

- `1.8-family` (fix) Fixed a cosmetic scaling issue when the Flip Arm option was enabled
- `1.8-family` (fix) Fixed an issue preventing login when your system time or timezone was incorrect

**Overlay Mod**

- `1.8-family` (feature) Added a brand new Overlay Mod to manage and customize in-game overlays, with various existing settings already included

### 2026-02-04 06:00 · v3.5.20 · launcher · 9 entries


**Misc**

- `launcher` (fix) Fixed an issue where the server color in the friends list didn't display correctly
- `launcher` (fix) Fixed an issue where the top bar could be cut off when pressing the Tab key
- `launcher` (improvement) Improved the log file selector by making it consistent with other Launcher dropdowns

**Mods Page**

- `launcher` (fix) Fixed an issue where the Mods could get stuck loading
- `launcher` (fix) Fixed an issue with the Mod list not updating after switching the game version in Modpacks
- `launcher` (improvement) Improved page loading speed with better caching
- `launcher` (improvement) Improved performance when switching Mod versions

**UI**

- `launcher` (feature) Added a new account switcher to the Launchpad, welcoming you back!
- `launcher` (improvement) Improved the layout and responsiveness across multiple pages

### 2026-02-09 06:00 · v2.21.28-2607 · game · 5 entries


**Misc**

- `1.8-family` (fix) Fixed an issue caused by emoting while glowing with trimmed armor equipped
- `1.8-family` (fix) Fixed an issue when using an elytra with a shader cloak equipped
- `1.8-family` (fix) Fixed an issue where the Overlay Mod could cause a black screen on launch for some users

**Skyblock**

- `1.8-family` (feature) Added support for chroma enchant colors in the Storage Overlay
- `1.8-family` (improvement) Improved how different features track and filter entities

### 2026-02-14 06:00 · v2.21.29-2608 · game · 12 entries


**Misc**

- `1.8-family` (fix) Fixed an issue with Waypoints breaking clickable messages in chat
- `1.8-family` (fix) Fixed an issue with missing emote animations causing errors
- `1.8-family` (fix) Fixed an issue with the Fullbright option resetting

**Skyblock**

- `1.8-family` (feature) Added Garden Visitor profit and the ability to do a quick Bazaar search
- `1.8-family` (feature) Added Wardrobe swap hotkeys
- `1.8-family` (feature) Added an autocomplete to the /warp command
- `1.8-family` (feature) Added best coins per bits/coppers/chocolate to the Bits Shop, SkyMart, and Chocolate Shop
- `1.8-family` (feature) Added invincibility cooldown tracking for Bonzo’s Mask, Spirit Mask, and Phoenix Pet
- `1.8-family` (feature) Added new chat, entity, and gifts visibility toggles
- `1.8-family` (fix) Fixed the DNA Analyzer tooltip hiding in the Ultimate DNA menu
- `1.8-family` (fix) Fixed the Storage Overlay not remembering data between profiles
- `1.8-family` (fix) Fixed the crops/h counter going negative in certain farming scenarios

### 2026-02-17 06:00 · v3.5.21-22 · launcher · 5 entries


**Misc**

- `launcher` (feature) Added a setting to automatically copy your Log Upload ID to clipboard
- `launcher` (fix) Fixed Discord Rich Presence not reappearing after being disabled and re-enabled

**UI**

- `launcher` (fix) Fixed an issue with the window resolution not saving properly after resizing
- `launcher` (improvement) Improved how Launcher notifications are displayed
- `launcher` (improvement) Improved various interface features for better stability and performance, like displaying the Quick Play bar only on the Home page

### 2026-02-22 06:00 · v2.21.30-2608 · game · 12 entries


**Apollo**

- `1.8-family` (feature) Added new toggle options for packet handling
- `1.8-family` (feature) Fixed an issue with how bucket interactions are sent to the server

**Misc**

- `1.8-family` (feature) Added support for Lunar icons and badges to display in text display Nametags
- `1.8-family` (feature) Added the new tiertests API for the Tier Tagger Mod
- `1.8-family` (fix) Fixed an issue preventing account token refresh retries when tokens were invalid
- `1.8-family` (fix) Fixed an issue when using Shaders with the 3D Skins Mod enabled
- `1.8-family` (fix) Fixed an issue with scalable wings not displaying correctly in F5
- `1.8-family` (fix) Fixed safety screen centering issues affecting other menus
- `1.8-family` (fix) Fixed the VSync option not saving or loading correctly on legacy versions

**Skyblock**

- `newer-only` (feature) Added SkyHanni support for 1.21.11
- `1.8-family` (fix) Fixed Storage Overlay compatibility with REI
- `1.8-family` (fix) Fixed an issue caused by breaking blocks

### 2026-03-02 06:00 · v2.21.31-2610 · game · 14 entries


**Misc**

- `newer-only` (feature) Added 1.21.11 as the default version selected for 1.21
- `1.8-family` (improvement) Fixed the Overlay Mod unnecessarily refreshing resources on startup
- `1.8-family` (improvement) Improved cosmetic hit detection so cosmetics properly display in WAILA

**Performance**

- `1.8-family` (improvement) Improved overall FPS with multiple rendering optimizations

**Rewind**

- `1.8-family` (fix) Fixed an editor issue with playback and video rendering
- `newer-only` (fix) Fixed an issue with screen click errors on 1.21.11
- `1.8-family` (fix) Fixed invisible entities becoming visible during playback
- `1.8-family` (fix) Fixed various small issues with rendering and Shaders
- `1.8-family` (improvement) Improved how Sprays are integrated and captured
- `1.8-family` (improvement) Improved the compatibility with various different mods
- `newer-only` (improvement) Improved the recording performance, especially on 1.21.11

**Skyblock**

- `1.8-family` (feature) Added Skyblock mining feature parity improvements, including: Added Skymall Buff Alerts Added Titanium Spawn Alerts Added a Treasure Chest Helper Added a Fossil Excavation Solver Added Mining Speed Boost Alerts Added a Mines of Divan all tools Alert Added Glacite Mineshaft Corpse Waypoints Improved the accuracy of the Divan Metal Detector Helper
- `1.8-family` (fix) Fixed the Chocolate Factory config resetting if invalid
- `1.8-family` (improvement) Improved features that rely on real-time tracking

### 2026-03-02 07:00 · v3.5.23 · launcher · 8 entries


**Misc**

- `launcher` (feature) Added a warning when a setting is overridden by a profile
- `launcher` (feature) Added the option to link your YouTube account
- `launcher` (fix) Fixed an issue where using presets could incorrectly update the global game resolution
- `launcher` (fix) Fixed server colors not displaying correctly in the friends list
- `launcher` (improvement) Improved the default game resolution from 854x480 to 1280x720

**Mission Control**

- `launcher` (improvement) Improved how the log resets when reaching memory limits
- `launcher` (improvement) Improved log search performance and memory usage

**Notifications**

- `launcher` (improvement) Improved the placement and reliability of Launcher notifications

### 2026-03-04 07:00 · v3.6.0 · launcher · 2 entries


**Misc**

- `launcher` (improvement) Improved the game launch reliability when extracting and checking files

**Satellite**

- `launcher` (feature) Added Satellite, a completely rebuilt friends and chat system that includes: Real-time typing indicators Pinned messages for important chat messages Group chats with customizable names and icons Support for images, emojis, and stickers in messages Persistent chats that remain across Launcher sessions Group permissions and the ability to transfer group ownership

### 2026-03-15 05:00 · v2.21.32-2611 · game · 7 entries


**Misc**

- `1.8-family` (fix) Fixed a stability issue when using the Hosted Worlds interface
- `1.8-family` (fix) Fixed an issue that could cause Mini-Me's to not load correctly
- `1.8-family` (improvement) Improved NVIDIA detection to support Linux systems better
- `1.8-family` (improvement) Improved Rewind's internal stability across Minecraft versions

**Skyblock**

- `1.8-family` (feature) Added additional Skyblock quality-of-life features, including: Added Show Armor Dye Color in lore Added a Melody Terminal announcement Added a Hide Title in Tab Widget HUD option Fixed middle click overriding shift left clicks
- `1.8-family` (feature) Added an alternate fullscreen mode for the storage overlay
- `1.8-family` (improvement) Improved Garden data loading to prevent lag spikes when joining or switching profiles

### 2026-03-18 06:00 · v3.6.1 · launcher · 15 entries


**Auth**

- `launcher` (improvement) Improved authentication flow and error handling for better reliability
- `launcher` (improvement) Improved how invalid accounts are detected and displayed

**Misc**

- `launcher` (feature) Added Quilt loader support in vanilla profile settings
- `launcher` (feature) Added an option to open the .lunarclient folder with Advanced Mode enabled
- `launcher` (fix) Fixed an issue with the Mod install page scrolling to the top after installing a Mod
- `launcher` (fix) Fixed various issues with Launcher notifications

**Profiles**

- `launcher` (fix) Fixed an issue preventing Lunar features from being disabled during profile creation
- `launcher` (fix) Fixed an issue where modded profiles were not re-selected correctly
- `launcher` (fix) Fixed an issue with the vanilla loader versions dropdown infinitely loading

**Satellite**

- `launcher` (feature) Added badges next to friends names if equipped
- `launcher` (feature) Added emoji suggestions to send them faster
- `launcher` (feature) Added the ability to send GIFs in any chat
- `launcher` (fix) Fixed an issue with the online friend count being inaccurate
- `launcher` (fix) Fixed emoji picker styling and notification inconsistencies
- `launcher` (improvement) Improved chat selection by highlighting the focused one

### 2026-03-21 05:00 · v2.21.33-2612 · game · 24 entries


**Apollo**

- `1.8.9` (fix) Fixed glow outlines not correctly accounting for armor and held items on 1.7 and 1.8
- `1.8-family` (fix) Fixed interpolated titles not displaying correctly
- `1.8-family` (improvement) Improved team location interpolation for players outside of player range

**Cooldowns**

- `1.8-family` (feature) Added new customization options, including text position, edge color, circle color, and text color
- `newer-only` (fix) Fixed an issue with cooldowns not working on versions past 1.21.6
- `1.8-family` (improvement) Improved the design of the HUD elements, giving it a cleaner look

**F3 Mod**

- `1.8-family` (feature) Added world name display to F3, matching vanilla behavior
- `1.8-family` (fix) Fixed an issue where the mod could use more memory than intended
- `newer-only` (fix) Fixed rendering cosmetics on 1.16.5 when debug vanilla bones are rendering

**Misc**

- `1.8-family` (fix) Fixed an issue with Optifine fast render cache causing incorrect wing rendering
- `1.8-family` (fix) Fixed case-insensitive search not being enforced consistently
- `1.8-family` (fix) Fixed search not working in the settings panel
- `1.8-family` (improvement) Improved Forge launch times for a significantly faster startup

**Rewind**

- `newer-only` (fix) Fixed a crash when closing Rewind on 1.16.5
- `1.8-family` (fix) Fixed an issue where key inputs were still being processed when an input field was focused
- `1.8-family` (fix) Fixed an issue where the FPS throttle could kick in during playback or video export
- `1.8-family` (improvement) Improved the way Rewind loads, making it much smoother

**Skyblock**

- `1.8-family` (improvement) Added BLC Skyblock feature parity improvements, including: Added Skill Progress Bar Added Mage Beam customizer Added Skill Globe Progress HUD Added Bazaar Calculator in signs Added Spirit Leap announcements Added F7 Wither Boss health display Added Skill XP Tracker and Skill Progress HUD Added Bazaar order highlighting for filled orders Added support for middle-clicking items when bound to a mouse button Added the ability to configure the Dungeon 270 and 300 score announce message Fixed the Blood Camp Helper being jumpy Fixed Visitor profit incorrectly calculating prices Fixed Dungeon Chest Color, ignoring the Dungeon Colors setting Fixed the select color Terminal Solver showing incorrect solutions Fixed M7 Dragon feature timer flickering due to differing decimal places Fixed the Spirit Leap Overlay not closing the original container when pressing escape Fixed the Visitor purchase helper showing the wrong command when a visitor requests multiple items
- `1.8-family` (feature) Added Maxed Visitor Notification Alert Duration
- `1.8-family` (fix) Fixed Damage Splash Truncation having extra spacing
- `1.8-family` (fix) Fixed Hide Magical Soup Messages not working on the Garden
- `1.8-family` (fix) Fixed Skyblock Chimes not respecting sound settings
- `1.8-family` (fix) Fixed an issue with the Vampire Slayer mod
- `1.8-family` (fix) Fixed the Storage Overlay not showing custom stack sizes

### 2026-03-26 05:00 · v2.21.34-2613 · game · 8 entries


**Apollo**

- `1.8-family` (feature) Added Crystal Optimizer to prevent desync and improve crystal hit registration

**Misc**

- `1.8-family` (feature) Added a “Connecting...” modal to the Locker when not connected to the Cosmetic service
- `1.8-family` (fix) Fixed various stability and performance issues

**Rewind**

- `1.8-family` (fix) Fixed export format issues to ensure proper video handling
- `1.8-family` (fix) Fixed replays getting stuck when reloading on the last frame
- `newer-only` (fix) Fixed swing animation inconsistencies on newer versions (1.21.11+)
- `1.8-family` (fix) Fixed the FOV Mod producing extreme values after returning from Rewind

**Third Party Mods**

- `1.8-family` (feature) Bumped Fabric Loader to 0.18.5

### 2026-03-26 06:00 · v3.6.2 · launcher · 5 entries


**Auth**

- `launcher` (feature) Added a Reauthenticate Now button for when sessions expire
- `launcher` (fix) Fixed accounts not being properly invalidated after failed refresh attempts
- `launcher` (improvement) Improved handling of invalid sessions with clearer error messages

**Misc**

- `launcher` (fix) Fixed cancelling downloads during Launch causing unexpected errors

**Profiles**

- `launcher` (feature) Added a new Profile Wizard to guide users through creating or importing profiles

### 2026-03-30 06:00 · v3.6.3 · launcher · 3 entries


**Misc**

- `launcher` (improvement) Improved support when mod providers are offline or experiencing connectivity issues

**Notifications**

- `launcher` (feature) Added individual notification settings for better control over launcher alerts

**UI**

- `launcher` (improvement) Improved the Launcher sidebar with a redesigned layout and navigation experience

### 2026-04-02 06:00 · v3.6.4 · launcher · 6 entries


**Misc**

- `launcher` (fix) Fixed Satellite getting stuck in a loading state when not logged in
- `launcher` (fix) Fixed an issue with badges being rendered incorrectly

**Settings**

- `launcher` (feature) Added a shortcut (Ctrl + ,) to quickly open settings
- `launcher` (feature) Added an account settings button in the account menu
- `launcher` (improvement) Improved settings search to better surface social links

**UI**

- `launcher` (improvement) Improved the Quick Play bar with a smaller, more streamlined design and better placement

### 2026-04-07 05:00 · v2.21.35-2615 · game · 16 entries


**26.1 Support**

- `newer-only` (feature) Added full support for Minecraft 26.1 and pre-releases

**Apollo**

- `1.8-family` (fix) Fixed an issue where markers wouldn't show for players very far away
- `1.8-family` (fix) Fixed custom notification icons not displaying correctly
- `1.8-family` (improvement) Improved the Team module by introducing optional data handling and enhancing overall performance

**Companions**

- `1.8-family` (fix) Fixed companions attempting to jump over fences they can't cross
- `1.8-family` (fix) Improved pathfinding so companions no longer get stuck navigating around obstacles

**Misc**

- `1.8-family` (feature) Added Entity and Tile Entity settings to sliders in Performance Options for easier configuration
- `1.8-family` (feature) Added Hide Food and Armor Bar option to the Bedwars Mod
- `1.8-family` (fix) Fixed Fabric mod configs being saved to the wrong directory
- `1.8-family` (fix) Fixed a crash caused by certain mods editing cloak rendering
- `1.8-family` (fix) Fixed chests rendering twice, causing unnecessary performance overhead

**Rewind**

- `1.8-family` (feature) Added a chunk fading option to improve video export quality
- `newer-only` (fix) Fixed the preview, which briefly appeared incorrectly on 26.1

**Skyblock**

- `1.8-family` (feature) Added Nessie as a trackable sea creature
- `1.8-family` (feature) Added Protect Item option, allowing you to lock items by UUID to prevent accidentally dropping or selling them

**Third Party Mods**

- `1.8-family` (feature) Bumped Fabric Loader to 0.18.6

### 2026-04-09 06:00 · v3.6.5 · launcher · 5 entries


**Misc**

- `launcher` (feature) Added a confirmation modal for destructive actions such as deleting profiles, cache, or logs
- `launcher` (feature) Added the ability to restart the Launcher with a single click
- `launcher` (fix) Fixed an issue where the PayNow checkout would render in light mode

**Mods**

- `launcher` (feature) Added suggested auto-fix solutions for Fabric crashes
- `launcher` (fix) Fixed an issue where installing Modpacks consecutively could fail

### 2026-04-12 06:00 · v3.6.6 · launcher · 2 entries


**Misc**

- `launcher` (fix) Fixed an issue where the Radio Wave was not appearing in the Friends List

**UI**

- `launcher` (improvement) Improved the Versions page with a redesigned navigation experience

### 2026-04-13 05:00 · v2.21.36-2616⁩⁩⁩⁩⁩⁩⁩⁩⁩⁩⁩⁩⁩⁩⁩⁩ · game · 17 entries


**1.7 Visuals**

- `1.8-family` (feature) Added full 1.7 visuals support to all modern versions

**Item Customizer**

- `1.8-family` (feature) Added our Item Customizer Mod packed with features, including: The option to change the size of dropped items The option to customize various item animations in first-person The option to customize the position, rotation, and scale of items per hand

**Misc**

- `newer-only` (feature) Added support for Minecraft 26.1.1 and 26.1.2
- `1.8-family` (fix) Fixed the Shield Status Mod crashing when opening the Locker
- `newer-only` (fix) Fixed transparent skins not displaying correctly in the Locker on 1.7-1.12

**Rewind**

- `1.8-family` (fix) Fixed an issue where Rewind could get stuck while reloading Resource Packs
- `1.8-family` (fix) Fixed an issue where the Asset Server connection could randomly drop during a Rewind session

**Skyblock**

- `1.8-family` (feature) Added Chat Commands, including party warp, party invite, send coords, coinflip, roll dice, send FPS/TPS/ping, and more
- `1.8-family` (feature) Added a Melody Terminal complete message option
- `1.8-family` (fix) Fixed Blaze Slayer not finding demons and health not displaying during the demon phase
- `1.8-family` (fix) Fixed Enderman Slayer "hide others' radiation" not working
- `1.8-family` (fix) Fixed Visitor profit not showing rune value
- `1.8-family` (fix) Fixed a crash with highlighted End Nodes
- `1.8-family` (fix) Fixed enchant Roman numeral replacement affecting all item descriptions
- `1.8-family` (fix) Fixed the Melody Terminal announce sending coords too fast and not sending progress to the party
- `1.8-family` (fix) Fixed the Skeleton Helmet HUD not working

**Third Party Mods**

- `1.8-family` (feature) Bumped Fabric Loader to 0.19.0

### 2026-04-13 05:00 · v2.21.37-2616⁩⁩⁩⁩⁩⁩⁩⁩⁩⁩⁩⁩⁩⁩⁩⁩ · game · 15 entries


**Apollo**

- `1.8-family` (feature) Added Server Links support, allowing servers to display custom links in the ESC menu
- `1.8-family` (feature) Added the ability for servers to customize Cooldown Mod colors

**Inventory HUD**

- `1.8-family` (feature) Added an Inventory HUD to the Inventory Mod, allowing you to display your inventory as a customizable HUD element

**Misc**

- `1.8-family` (fix) Fixed a lag spike when pressing keys in the settings menu
- `newer-only` (fix) Fixed cosmetics being incorrectly darkened in the Locker on 1.16.5-1.20.4
- `1.8-family` (fix) Fixed nametags not displaying correctly on 1.7
- `newer-only` (fix) Fixed the Chat Mod "Stop Servers From Closing Chat" option not working on 1.12 and modern versions
- `newer-only` (fix) Fixed the Saturation Mod Apple Skin options not working on 1.12
- `1.8-family` (fix) Fixed transparent skin sorting not displaying correctly in the Locker on modern versions
- `newer-only` (feature) Improved performance on Minecraft 26.1

**Particles**

- `1.8-family` (feature) Added an option to hide block-breaking particles separately from other block particles
- `1.8-family` (feature) Added an option to hide first-person particles
- `1.8-family` (feature) Added the ability to change particle opacity and color
- `1.8-family` (improvement) Improved the Multiplier and Scale sliders to allow lower minimum values

**Rewind**

- `1.8-family` (feature) Added entity properties and keyframes, allowing you to target and modify specific entities directly in the preview

### 2026-04-20 05:00 · v2.21.38-2617 · game · 2 entries


**Misc**

- `1.8-family` (improvement) Improved the performance and reliability of the UI rendering system significantly

**Third Party Mods**

- `1.8-family` (feature) Bumped Fabric Loader to 0.19.2

### 2026-04-23 06:00 · v3.6.7 · launcher · 9 entries


**Auth**

- `launcher` (improvement) Improved error messaging for suspended Xbox Live accounts and unowned copies of Minecraft Java Edition

**Home Page**

- `launcher` (feature) Added a profile banner to clearly show which profile is being edited
- `launcher` (feature) Added a quick access settings button to the launch container
- `launcher` (feature) Added a “Click to Play” hint on server popovers
- `launcher` (improvement) Improved the Home page with various visual and layout refinements
- `launcher` (improvement) Improved the responsiveness and repositioned Quick Play below the launch container

**Misc**

- `launcher` (feature) Added a solution for conflicting mods, allowing you to choose which mod to keep
- `launcher` (feature) Added an option to disable the “Game Closed” notification
- `launcher` (fix) Fixed an issue where “Checking for updates” notifications could repeatedly appear

### 2026-04-27 05:00 · v2.21.39-2618 · game · 7 entries


**Hosted Worlds**

- `newer-only` (fix) Fixed an issue where joining hosted worlds with mods on 1.16.5-1.20.1 could cause a timeout

**Item Customizer**

- `1.8-family` (fix) Fixed an issue where settings were being reset after the recent update

**Misc**

- `newer-only` (fix) Fixed Fullbright causing dark spots when using Night Vision on 26.1
- `1.8-family` (fix) Fixed an issue where HUD settings would not correctly scroll to child mods
- `newer-only` (fix) Fixed shiny pots having a black background on 1.21.11 and above
- `1.8-family` (fix) Fixed unbreakable items incorrectly showing in the Armor Status Mod by default

**Skyblock**

- `1.8-family` (feature) Added a Profile Viewer, allowing you to view player stats using /pv <username>

### 2026-04-27 06:00 · v3.6.8 · launcher · 2 entries


**Misc**

- `launcher` (feature) Added the ability to enable vanilla snapshot versions in Profile settings
- `launcher` (fix) Fixed a spacing issue in the Launch error modal

### 2026-04-28 05:00 · v2.21.40-2618 · game · 4 entries


**Apollo**

- `1.8-family` (fix) Fixed Server Links buttons not showing correctly at certain GUI scales
- `1.8-family` (improvement) Improved join times by reducing the time taken to initialize Apollo

**Inventory**

- `1.8-family` (feature) Added a search bar to all inventory GUIs, allowing you to quickly find items by name

**Skyblock**

- `1.8-family` (fix) Fixed the Fossil Excavator Solver not working correctly

### 2026-05-05 06:00 · v3.6.9 · launcher · 5 entries


**Accounts**

- `launcher` (feature) Added a built-in Minecraft Skin & Cape Manager to the Launcher with the following features: View and equip owned capes, or remove your cape entirely Preview your skin and cape in a live 3D viewer before applying Upload custom skins, choose defaults, search by username, or use image URLs

**Misc**

- `launcher` (feature) Added minimize, maximize, and close buttons to the Launcher login screen
- `launcher` (feature) Added the ability to view CurseForge and Modrinth project pages directly in the Launcher
- `launcher` (fix) Fixed an issue where signing in with a Microsoft email code could silently fail
- `launcher` (improvement) Improved the handling of conflicting mods with clearer solutions and better auto-fix options

### 2026-05-06 05:00 · v2.21.41-2619 · game · 8 entries


**Apollo**

- `1.8-family` (improvement) Improved the Stopwatch module with expanded functionality: Added server-side customization options Added support for multiple concurrent stopwatches and timers

**Misc**

- `1.8-family` (fix) Fixed fullscreen crashes on legacy versions on Windows caused by unusual monitor refresh rates
- `newer-only` (fix) Fixed fullscreen not working correctly after launching on 26.1 and above
- `1.8-family` (fix) Fixed the Boss Bar custom color option being incorrectly enabled by default
- `1.8-family` (fix) Fixed the biome display in the HUD and F3 not matching vanilla at biome borders
- `1.8-family` (improvement) Improved raw mouse input support for legacy versions

**Skyblock**

- `1.8-family` (feature) Added BLC Fishing parity improvements, including: Added Fishing Info HUD Added Fishing Bait List HUD Added Fishing Reel Timer HUD Added a compact double hook message Added stacking enchant progress in tooltips Added Trophy Fish exchange rate HUD and tooltip Added the option to hide chum and chumcap buckets
- `1.8-family` (feature) Added BLC Mining parity improvements, including: Added Scatha Tracker HUD Added Worm and Scatha alerts Added Pickonimbus Durability HUD Added Gemstone Mining Profit Tracker

### 2026-05-10 06:00 · v3.6.10 · launcher · 4 entries


**Auth**

- `launcher` (fix) Fixed Microsoft login hanging on macOS when the page attempted to use Touch ID
- `launcher` (fix) Fixed an issue where temporary network issues could incorrectly sign you out
- `launcher` (improvement) Improved error messaging for login failures, including banned accounts, no multiplayer access, and expired sessions

**Misc**

- `launcher` (feature) Added confirmation dialogs for clearing logs, unlinking social accounts, and resetting or deleting skins

### 2026-05-12 05:00 · v2.22.0-2620 · game · 8 entries


**Apollo**

- `1.8-family` (feature) Added support for player skull textures in the Cooldown Mod icon
- `1.8-family` (feature) Added the Cosmetics Module, allowing approved servers to equip cosmetics on NPCs and display sprays

**Main Menu**

- `1.8-family` (feature) Added our newly redesigned Main Menu with features, including: Newly designed Account Manager: Added Account Settings that allow you to control various account-related options Newly designed Theme Selector: Added an option to use the Vanilla panorama Added an option to use the Vanilla main menu UI Added proper scaling behavior to all UI elements Display of your current Lunar Client Coins balance Quick navigation buttons that can be moved or hidden Redesigned Social Linking with the ability to unlink certain socials

**Misc**

- `1.8-family` (feature) Added the ability to move, resize, and toggle full-screen for the Locker
- `1.8-family` (fix) Fixed Resource Packs with special characters not showing in the Resource Pack List on legacy versions
- `1.8-family` (fix) Fixed the Storage Overlay tooltips rendering at the wrong position when using a non-default GUI scale
- `1.8-family` (fix) Fixed the rotationless eating animation, requiring 1.7 visuals to be enabled

**Satellite**

- `1.8-family` (feature) Added Satellite support, bringing the full friends and chat experience from the Launcher directly in-game

### 2026-05-17 05:00 · v2.22.1-2620 · game · 7 entries


**Misc**

- `newer-only` (fix) Fixed cloaks not being lit correctly on 1.16.5
- `1.8-family` (fix) Fixed item tooltips being stripped from chat messages
- `1.8-family` (fix) Fixed missing nametags in Badges and Lunar+ tabs in the Locker
- `1.8-family` (fix) Fixed zoom scroll direction being broken when holding Shift on macOS
- `1.8-family` (improvement) Improved FPS when using animated cosmetics

**Skyblock**

- `1.8-family` (fix) Fixed the Quiver HUD not parsing correctly due to a Hypixel format change
- `1.8-family` (fix) Fixed the Skyblock Chat Commands not loading correctly

### 2026-05-20 06:00 · v3.6.11 · launcher · 6 entries


**Misc**

- `launcher` (feature) Added a "Clear Search" button to the Explore search bar
- `launcher` (fix) Fixed premium radio stations not appearing in the station selector
- `launcher` (fix) Fixed the version 26 card not remembering your last selected subversion

**Profiles**

- `launcher` (feature) Added a warning when importing a modpack that contains unverified files
- `launcher` (feature) Added quick access to create a profile from the Wizard or import from a file via right-click on the Create Profile button

**Servers**

- `launcher` (feature) Added a newly redesigned layout to the Servers Page

### 2026-05-21 05:00 · v2.22.2-2621 · game · 15 entries


**Misc**

- `1.8-family` (fix) Fixed 1.7 visuals incorrectly affecting armor stands
- `1.8-family` (fix) Fixed a memory leak when using the Turbo Entities optimization
- `1.8-family` (fix) Fixed an out of memory error when loading very large Rewind recordings
- `1.8-family` (fix) Fixed cosmetic visibility settings not applying to companions
- `newer-only` (fix) Fixed first person cosmetics rendering in the wrong position when shaders are active on 1.21.11 and above
- `1.8-family` (fix) Fixed jams playing when not emoting, such as when riding a horse
- `1.8-family` (fix) Fixed occasional stuttering issues affecting gameplay
- `newer-only` (fix) Fixed the Boss Bar displaying the wrong color on 1.12 and above
- `newer-only` (fix) Fixed the Combo Counter not resetting when getting hit on 1.7-1.18.2
- `1.8-family` (fix) Fixed the mouse click sound playing twice with the vanilla overlay enabled

**Skyblock**

- `1.8-family` (feature) Added Harvest Feast rare drop tracker
- `1.8-family` (feature) Added Lotus Atoll island support, including: Added the option to hide Lotusfish nametags Added Trophy Frog support to Trophy Exchange Rate Added Lily Pad highlight and explosion progress display Added fishing circles overlay for hotspots and wormholes
- `1.8-family` (feature) Added M7 features, including: Added Wither Stuck alerts Added Item Ultimate Enchant display Added Terminal Stage complete alerts Added out of bounds and secret tick timers Added Relic spawn timer and time to place announcements Added Storm HUD with tick timer, enrage time, and purple pad countdown
- `1.8-family` (feature) Added the option to replace Farming Toolkit tools with their crop
- `1.8-family` (fix) Fixed various Farming HUD and Visitor Profit issues

### 2026-05-22 05:00 · v2.22.3-2621 · game · 2 entries


**Misc**

- `newer-only` (fix) Fixed a crash when using the Turbo Entities optimization on 1.20.3-1.20.6
- `1.8-family` (fix) Fixed a memory leak with cosmetics not being cleaned up correctly

### 2026-05-25 05:00 · v2.22.4-2622 · game · 5 entries


**Misc**

- `1.8-family` (fix) Fixed a freeze when opening any UI with the narrator enabled
- `1.8-family` (fix) Fixed click sounds playing twice with the vanilla menu overlay enabled
- `1.8-family` (fix) Fixed shadows and sky flickering when using full model emotes

**Skyblock**

- `1.8-family` (feature) Added Fairy Soul waypoints
- `1.8-family` (fix) Fixed Visitor Profit not working correctly when other mods add lore lines to items

### 2026-05-26 05:00 · v2.22.5-2622 · game · 5 entries


**Misc**

- `1.8-family` (feature) Added support for FancyMenu custom GUIs
- `newer-only` (fix) Fixed Sodium and Iris optimizations not being applied on 1.20.2-1.20.6
- `1.8-family` (fix) Fixed cosmetics appearing black when using Iris shaders
- `1.8-family` (fix) Fixed scoreboard team color updates not applying correctly on legacy versions
- `1.8-family` (improvement) Improved FPS on servers that use horse entities for holograms on 1.7

### 2026-06-01 05:00 · v2.22.6-2623 · game · 3 entries


**Misc**

- `1.8-family` (fix) Fixed a compatibility issue with the CookeyMod
- `1.8-family` (fix) Fixed an issue with 3D skins not displaying correctly in the Locker on legacy versions
- `1.8-family` (fix) Fixed an issue with Item Display entity rotation when using Turbo Entities

### 2026-06-04 05:00 · v2.22.7-2623 · game · 18 entries


**Apollo**

- `1.8-family` (feature) Added Waypoint Text Style API with per-waypoint customization options
- `1.8-family` (feature) Added an option to configure whether fire colors persist when a player unloads in the Colored Fire Mod
- `1.8-family` (feature) Added support for modern custom model data in the Cooldowns Mod
- `1.8-family` (feature) Added the ability for approved servers to make NPCs play emotes
- `1.8-family` (feature) Added the option to choose which blocks are visible while using the XRay Mod
- `1.8-family` (fix) Fixed Apollo provided nicks now correctly overriding user provided nicks in Nick Hider
- `1.8-family` (fix) Fixed Team View marker arrow background color bleeding
- `1.8-family` (fix) Fixed XRay Mod Tile Entities not showing and blocks appearing dark

**Attack Indicator**

- `1.8-family` (feature) Added a new Attack Indicator Mod, allowing you to fully customize the attack indicator

**Crosshairs**

- `1.8-family` (feature) Added customizable grid sizes, undo/redo, guides, and a ruler to the crosshair canvas editor
- `1.8-family` (feature) Added many new crosshair shapes and settings
- `1.8-family` (feature) Added the ability to share and import simple and shaped crosshairs including their settings

**GUI Scale**

- `1.8-family` (feature) Added a new GUI Scale Mod, allowing you to set your inventory and hotbar scale independently of your Minecraft settings

**Misc**

- `1.8-family` (feature) Added proper tab completion support for Lunar commands on modern versions
- `1.8-family` (fix) Fixed an issue with Linux users experiencing FPS drops in the Crosshair edit UI
- `1.8-family` (fix) Fixed an issue with your own nametag showing in third person when riding a vehicle
- `1.8-family` (fix) Fixed cloaks not showing in the Locker if the Show Cape option was disabled in Skin Customization
- `1.8-family` (improvement) Improved FPS on servers that use large numbers of display entities

### 2026-06-04 05:00 · v2.22.8-2623 · game · 1 entries


**Misc**

- `newer-only` (fix) Fixed the Saturation Mod options not working on 1.20-1.21.11

### 2026-06-04 06:00 · v3.6.12 · launcher · 9 entries


**Misc**

- `launcher` (feature) Added a warning when software on your computer is detected to be interfering with Lunar Client
- `launcher` (fix) Fixed an issue where Lunar versions could launch with the wrong Minecraft asset index, causing duplicate asset downloads
- `launcher` (fix) Fixed double-clicking a .lcpack file while the Launcher was already open not importing the modpack
- `launcher` (improvement) Improved launch times when validating and repairing mods in large profiles
- `launcher` (improvement) Improved the Microsoft sign-in system with a more modern authentication flow

**Mods**

- `launcher` (improvement) Improved auto-fix suggestions to handle two copies of the same mod installed on different versions

**Profiles**

- `launcher` (feature) Added profile cards which appear when clicking on friends in the sidebar or Satellite

**Settings**

- `launcher` (feature) Added more visibility options to privacy settings, including an "Everyone" option for country flag, last seen, cosmetic ownership, and radio visibility

**Skins**

- `launcher` (feature) Added skin and cape presets, allowing you to save and apply your favorite skin and cape combinations in one click

### 2026-06-07 06:00 · v3.7.0 · launcher · 2 entries


**Auth**

- `launcher` (feature) Added an error and help modal for child Microsoft accounts that haven't been added to a Microsoft Family group

**Profiles**

- `launcher` (feature) Added isolated profile folders, giving each profile its own Minecraft data so profiles no longer share a single .minecraft directory

### 2026-06-08 06:00 · v3.7.1 · launcher · 6 entries


**Misc**

- `launcher` (feature) Added a clear error message and a shortcut to Storage Settings when running out of disk space during launch
- `launcher` (fix) Fixed the incompatible mods popup that showed an unfixable "(unknown)" mod entry

**Profiles**

- `launcher` (feature) Added an isolate profile toggle when creating or installing any new profile, allowing you to choose between an isolated folder or your shared .minecraft directory
- `launcher` (feature) Added the ability to clone a profile, copying its mods, configs, resource packs, and worlds into a new isolated profile
- `launcher` (fix) Fixed Badlion profiles launching against an empty game folder after the isolated profiles update
- `launcher` (fix) Fixed a crash during profile migration that could leave it unfinished

### 2026-06-09 06:00 · v3.7.2 · launcher · 3 entries


**Misc**

- `launcher` (fix) Fixed YouTube videos not loading on CurseForge pages

**Profiles**

- `launcher` (feature) Added a Files section in Settings to view and manage your game directory, with options to import saves, resource packs, and settings from .minecraft
- `launcher` (feature) Added a game directory status indicator to the version sidebar

### 2026-06-11 05:00 · v2.22.9-2624 · game · 13 entries


**Cosmetics**

- `1.8-family` (fix) Added Shader Cloaks, a new cloak type to customize your character
- `newer-only` (fix) Fixed cloaks not showing when emoting on 1.21.9+
- `newer-only` (fix) Fixed shader cloaks crashing with Iris on 1.21.1 and 1.21.3-4

**Misc**

- `1.8-family` (feature) Added a Memory Savings option to reduce allocated and used memory
- `1.8-family` (fix) Fixed companions not rendering emissive textures correctly
- `1.8-family` (fix) Fixed mod settings from one profile copying into another when switching profiles
- `1.8-family` (fix) Fixed support for the Radical Cobblemon Trainers mod
- `1.8-family` (fix) Fixed the Minimap texture accumulating over time
- `1.8-family` (fix) Fixed the resource pack list scrollbar and search not working correctly on legacy versions
- `1.8-family` (fix) Improved the resolution of Lunar branding and version text in GUIs

**Rewind**

- `1.8-family` (fix) Fixed cosmetics not appearing in Rewinds
- `1.8-family` (fix) Fixed nametags not rendering in freecam

**Skyblock**

- `1.8-family` (fix) Fixed the Fishing Circle Overlay falsely detecting hotspots when fishing in lava

### 2026-06-11 06:00 · v3.7.3 · launcher · 9 entries


**Auth**

- `launcher` (feature) Added Microsoft device code login, allowing you to sign in with a code or QR
- `launcher` (improvement) Improved the reliability of staying signed in

**Misc**

- `launcher` (fix) Fixed the Launcher freezing on boot and memory climbing over time, especially with large modpacks or an unstable connection
- `launcher` (improvement) Improved visual consistency across buttons, dropdowns, search bars, and the settings menu

**Modpacks**

- `launcher` (feature) Added support for importing Forge, NeoForge, and Quilt CurseForge modpacks
- `launcher` (improvement) Fixed modpacks set to use the global .minecraft folder incorrectly sharing mods instead of using their own

**Screenshots**

- `launcher` (feature) Added a Screenshots page to the Launcher, collecting screenshots from all profiles in one place with search, sorting, and filtering
- `launcher` (feature) Added a full-size viewer with keyboard navigation and zoom, and a built-in editor for annotating, cropping, copying to clipboard, and more

**Servers**

- `launcher` (feature) Added a new tab to the Servers page for discovering more servers, with incremental scrolling through long lists

### 2026-06-12 05:00 · v2.22.10-2624 · game · 4 entries


**Misc**

- `1.8-family` (fix) Fixed Mumble Link spamming notifications when switching profiles
- `newer-only` (fix) Fixed Weather Changer making rain and snow appear brighter than normal on 1.21.2+
- `newer-only` (improvement) Improved performance on 26.1+ by reducing lag spikes

**Third Party Mods**

- `1.8-family` (feature) Bumped Fabric Loader to 0.19.3

### 2026-06-12 06:00 · v3.7.4 · launcher · 1 entries


**Misc**

- `launcher` (fix) Fixed the Launcher window being unable to be dragged

### 2026-06-12 06:00 · v3.7.5 · launcher · 1 entries


**Misc**

- `launcher` (fix) Fixed a startup crash affecting some users with Badlion Services enabled

### 2026-06-13 06:00 · v3.7.6 · launcher · 1 entries


**Misc**

- `launcher` (fix) Fixed Discord Rich Presence repeatedly attempting to reconnect, causing log spam and performance issues

### 2026-06-16 05:00 · v2.22.11-2625 · game · 4 entries


**Misc**

- `1.8-family` (feature) Added a Freeze Time keyframe option to the Rewind editor
- `1.8-family` (fix) Improved FPS optimizations across all operating systems
- `1.8-family` (improvement) Improved the reliability of config option overrides so they apply correctly even when some have issues

**Profiles**

- `1.8-family` (feature) Added the ability to import profiles from another client when detected

### 2026-06-16 05:00 · v2.22.12-13-2625 · game · 17 entries


**Apollo**

- `1.8-family` (feature) Added automatic enabling of the X-ray Staff Mod when unlocked by Apollo, rather than just unlocking it
- `1.8-family` (fix) Fixed blocks not being lit up by X-ray on modern versions
- `1.8-family` (fix) Fixed entities not being lit up by X-ray on all versions

**Locker**

- `1.8-family` (feature) Added a preview of unowned Discord reward cosmetics, with the ability to claim them directly from the Locker

**Misc**

- `1.8-family` (fix) Fixed Chunk Fading not being disabled correctly in Rewind
- `1.8-family` (fix) Fixed a crash caused by mods using the wrong mappings when looking up names
- `1.8-family` (fix) Improved Promotion refresh logic to reduce unnecessary login requests
- `1.8-family` (improvement) Improved font loading, reducing memory usage and loading time

**Skyblock**

- `1.8-family` (fix) Fixed Party Finder incorrectly applying dungeon logic to Kuudra party listings
- `1.8-family` (fix) Fixed Tab Widgets not resetting correctly when switching profiles
- `1.8-family` (fix) Fixed fragged items showing the wrong price
- `1.8-family` (fix) Fixed inventory buttons being clickable through the Storage Overlay
- `1.8-family` (fix) Fixed party join messages breaking when the party owner's username ends in "s"
- `1.8-family` (fix) Fixed sub-command hotkeys clashing with top-level commands of the same name
- `1.8-family` (fix) Fixed teammate health alerts triggering for dead players
- `1.8-family` (fix) Fixed the Fishing Circle Overlay's hotspot detection
- `1.8-family` (fix) Fixed the Spirit Leap menu not ordering dead teammates correctly

### 2026-06-17 06:00 · v3.7.7 · launcher · 11 entries


**Misc**

- `launcher` (feature) Added a confirmation before overwriting a screenshot in the editor
- `launcher` (fix) Fixed a typo in the wrapped leaderboard privacy setting
- `launcher` (fix) Fixed announcement popups jumping around while the image loads
- `launcher` (fix) Fixed clearing the cache not updating the storage size until restarting the Launcher
- `launcher` (fix) Fixed dialogs opened from profile settings not blocking the window underneath
- `launcher` (fix) Fixed native file pickers leaving the Launcher clickable behind them on Windows
- `launcher` (fix) Fixed the Launcher freezing while checking mods before launch, especially on slower drives or large modpacks

**Modpacks**

- `launcher` (feature) Added a breakdown of worlds, mods, resource packs, and more before confirming a modpack delete
- `launcher` (fix) Fixed isolated game directories reverting back to .minecraft every time the Launcher restarted
- `launcher` (fix) Fixed mod names containing a / showing garbled text in delete prompts
- `launcher` (fix) Fixed the modpack icon missing from the launch button

### 2026-06-23 06:00 · v3.7.8-9 · launcher · 2 entries


**Profiles**

- `launcher` (feature) Added a per-profile Servers tab to add, edit, remove, and reorder servers in the Launcher
- `launcher` (feature) Added a warning when importing a shared profile with specific launch settings

### 2026-06-24 05:00 · v2.22.14-2626 · game · 13 entries


**Apollo**

- `1.8-family` (feature) Added an enabledByDefault option for servers, so staff mods granted by Apollo are unlocked but not auto-enabled unless requested
- `1.8-family` (fix) Fixed custom nametags showing even when the Nametags mod is disabled

**Hitbox**

- `1.8-family` (feature) Added line colors for when a target is hittable or taking damage

**Misc**

- `1.8-family` (fix) Fixed a crash when rendering cloaks while emoting on modern versions
- `1.8-family` (fix) Fixed blog post thumbnails not matching their new aspect ratio
- `1.8-family` (fix) Fixed home navigation spray counts displaying incorrectly

**Rewind**

- `1.8-family` (fix) Fixed Rewind sometimes getting stuck loading forever
- `1.8-family` (fix) Fixed a freeze when entering the Rewind editor
- `1.8-family` (fix) Fixed chunk loading being visible when rendering a video in Rewind
- `1.8-family` (fix) Fixed the Lunar+ icon not appearing in Rewind
- `1.8-family` (improvement) Improved fast-forwarding speed

**Scoreboard**

- `1.8-family` (feature) Added a keybind to toggle the Scoreboard's visibility

**Skyblock**

- `1.8-family` (fix) Fixed several features being hidden, including Adblock, Hide Magic Soup Messages, Hide Others' Gifts, and more

### 2026-06-26 05:00 · v2.22.15-2626 · game · 3 entries


**Misc**

- `1.8-family` (fix) Fixed a crash related to mouse position handling
- `1.8-family` (fix) Fixed the Ping Mod occasionally causing connection issues with some servers
- `1.8-family` (fix) Fixed the mouse position bugging in Rewind on macOS

### 2026-07-01 05:00 · v2.22.16-17-2626 · game · 18 entries


**Apollo**

- `1.8-family` (feature) Added configurable Server Link button placement in the pause menu
- `1.8-family` (feature) Added the Markers Module, allowing servers to place custom markers in-game
- `1.8.9` (feature) Added the ability for servers to allow digging blocks while using items on 1.8+
- `1.8.9` (feature) Added the ability for servers to disable the block miss penalty on 1.8+

**Misc**

- `1.8-family` (feature) Added lyrics to Jams in the Locker
- `1.8-family` (feature) Added support for Flashback on versions 26.X
- `1.8-family` (fix) Fixed nametags displaying incorrectly on servers using Text Display Entities
- `1.8-family` (improvement) Improved the Bossbar Mod to automatically disable itself when MythicHUD shaders are detected
- `1.8-family` (improvement) Improved the Ping Mod to automatically hide in singleplayer

**Rewind**

- `1.8-family` (feature) Added Render Region as an export setting, allowing you to render only a selected part of the timeline
- `1.8-family` (improvement) Improved the timeline with better performance and interactions

**Skyblock**

- `1.8-family` (feature) Added a Raffle Tasks HUD for the Century Celebration, listing incomplete tasks with a live countdown
- `1.8-family` (feature) Added a Smooth Teleport option
- `1.8-family` (feature) Added a Storage Hover Preview, displaying the contents of personal compactors, cake bags, backpacks, and more on hover
- `1.8-family` (feature) Added an Enhanced Minion Menu
- `1.8-family` (feature) Added team-cake player highlighting during the Century Celebration
- `1.8-family` (feature) Added the ability to move menu overlays such as the Bits Shop Helper and Chocolate Factory Stats
- `1.8-family` (fix) Fixed the SkyMart helper not displaying in the Farming Essentials tab

### 2026-07-07 05:00 · v2.22.18-2628 · game · 18 entries


**Misc**

- `1.8-family` (fix) Fixed a crash when launching fireworks with the Particle Changer's firework multiplier lowered
- `1.8-family` (fix) Fixed a crosshair issue when using shaders
- `1.8.9` (fix) Fixed text turning blurry mid-session on 1.8-1.12
- `newer-only` (fix) Fixed the Inventory HUD showing while a GUI is open on 26.1+
- `newer-only` (fix) Fixed the Scrollable Tooltips background being the wrong size when scaling on 1.7-1.12
- `1.8-family` (improvement) Improved FPS on servers that use large numbers of armor stand entities

**Rewind**

- `1.8-family` (feature) Added folder support and renaming in the Rewind media tab
- `newer-only` (fix) Fixed Rewind playback speed on 1.20.1-1.20.6 Fabric
- `1.8-family` (fix) Fixed XP bar level not recording in Rewind
- `1.8-family` (fix) Fixed a crash when deleting a Rewind project
- `1.8-family` (fix) Fixed images imported into Rewind not updating when edited externally
- `1.8-family` (fix) Fixed the Sprint Status HUD not recording correctly in Rewind
- `1.8-family` (fix) Fixed the delete button on keyframes not working
- `1.8-family` (fix) Fixed the vignette not rendering in Rewind

**Skyblock**

- `1.8-family` (feature) Added a Vitality stat HUD
- `1.8-family` (feature) Added hotkey support to the equipment and loadout menus
- `1.8-family` (fix) Fixed items in the Storage Hover Preview not displaying their correct model
- `1.8-family` (fix) Fixed the Raffle Tasks HUD staying active through the extended Century Celebration ending July 9th

### 2026-07-09 06:00 · v3.7.10-11 · launcher · 17 entries


**Explore**

- `launcher` (feature) Added a confirmation screen when installing modpacks via a deeplink
- `launcher` (feature) Added an install queue, allowing you to browse and queue multiple downloads at once

**Misc**

- `launcher` (feature) Added the ability to open global and profile settings directly from Mission Control
- `launcher` (fix) Fixed a crash in the friends and chat window
- `launcher` (fix) Fixed new players seeing a migration screen on a fresh install
- `launcher` (fix) Fixed some friends always showing as "last seen just now"
- `launcher` (fix) Fixed the join button accidentally opening a player's profile card
- `launcher` (fix) Fixed the reinstall popup not reappearing after being dismissed

**Modpacks**

- `launcher` (feature) Added the ability to migrate a modpack to a different Minecraft version, with compatible content updating automatically
- `launcher` (fix) Fixed .mrpack imports not correctly installing resource packs and shaders alongside mods
- `launcher` (fix) Fixed modpacks and fabric profiles launching as plain vanilla when Lunar features are disabled
- `launcher` (fix) Fixed modpacks with unusual version names failing to install or launch

**Profiles**

- `launcher` (feature) Added a warning when cloning or exporting a profile with custom launch commands
- `launcher` (fix) Fixed a blank JVM arguments override reverting on restart
- `launcher` (fix) Fixed profile creation and launching breaking on flaky or offline networks

**Screenshots**

- `launcher` (feature) Added multi-select, bulk delete, file metadata, and more editing options
- `launcher` (improvement) Improved performance and scrolling on large screenshot libraries

### 2026-07-10 05:00 · v2.22.19-2628 · game · 15 entries


**26.2 Support**

- `newer-only` (new version) Added support for Minecraft 26.2

**Misc**

- `newer-only` (fix) Fixed Mob Size's Player Size option pushing the inventory model down instead of shrinking it on 1.21.11+
- `1.8-family` (fix) Fixed companions freezing after a resource pack was applied or reloaded
- `1.8-family` (fix) Fixed cosmetics briefly disappearing when switching to third-person after being in first-person for a while
- `1.8-family` (fix) Fixed the Render Nametags option not working on some servers
- `1.8-family` (fix) Fixed the game freezing when trying to import files on Linux
- `1.8-family` (improvement) Improved FPS for users with Nvidia GPUs on Windows
- `1.8-family` (improvement) Improved resource pack reload speed by removing the Mojang fade animation by default

**Scoreboard**

- `1.8-family` (fix) Fixed the scoreboard glitching on some Hypixel game modes when Nick Hider's Hide Lobby ID was enabled
- `1.8-family` (feature) Fixed the scoreboard looking squished when Hide Numbers is enabled on servers that already hide their scoreboard numbers

**Skyblock**

- `1.8-family` (fix) Fixed Show Levels as Stack Size overriding the loadout hotkey overlay
- `1.8-family` (feature) Fixed dungeon detection breaking after a Hypixel update
- `1.8-family` (feature) Fixed fragged item values showing incorrectly
- `1.8-family` (fix) Fixed loadout hotkeys not working with renamed loadouts
- `1.8-family` (fix) Fixed the Raffle Tasks HUD now staying active through the extended Century Celebration ending July 12th

### 2026-07-10 05:00 · v2.22.20-2629 · game · 25 entries


**Chat**

- `1.8-family` (fix) Fixed hover image previews appearing in the wrong position on modern versions
- `1.8-family` (fix) Fixed right-click copy copying the wrong message when the cursor wasn't over a chat line

**Inventory**

- `1.8-family` (feature) Added an Always Search Lore option
- `1.8-family` (feature) Added the ability to close the search bar by pressing the search keybind again

**Knockback Trainer**

- `1.8-family` (feature) Added a Knockback Trainer mod for practicing jump resets

**Misc**

- `1.8.9` (fix) Fixed Chinese, Japanese, and Korean characters displaying incorrectly in nametags, tooltips, and chat on 1.8
- `1.8-family` (fix) Fixed Reach Display not working with spears
- `1.8-family` (fix) Fixed a crash caused by applying a shader pack, locking the Rewind project from being opened again
- `newer-only` (fix) Fixed a crash on 26.2 with Vulkan when an Auto Text Action displayed a title
- `1.8-family` (fix) Fixed a crash on launch for players with certain cosmetics equipped
- `1.8-family` (fix) Fixed being unable to click main menu buttons after a resource pack failed to load
- `1.8-family` (fix) Fixed cloth cloaks not positioning correctly when flying and sneaking
- `1.8-family` (fix) Fixed incompatible resource packs crashing the game when launching on a legacy version
- `1.8-family` (improvement) Improved FPS with additional rendering optimizations

**Overlay Mod**

- `1.8-family` (feature) Added an option to change the Fire Block height
- `1.8-family` (feature) Added options to customize the Totem pop animation

**Skyblock**

- `1.8-family` (feature) Added a custom GUI scale option to Floor 7 Terminal Solvers
- `1.8-family` (fix) Fixed Middle Click Menus not working in renamed loadout menus
- `1.8-family` (fix) Fixed Show Levels as Stack Size overriding the loadout hotkey overlay
- `1.8-family` (fix) Fixed items with custom textures not displaying in the Storage Hover Preview
- `1.8-family` (fix) Fixed the Spirit Leap menu causing lag and the Better Map rendering behind the vignette

**Third Party Mods**

- `newer-only` (feature) Added ReplayMod support for 26.2
- `newer-only` (feature) Added support for Sodium 0.8.12 on 1.21.1

**TierTagger**

- `1.8-family` (feature) Added a /lctiers command to look up player tiers
- `1.8-family` (feature) Added an option to show a second tier on the nametag

### 2026-07-16 06:00 · v3.7.12 · launcher · 9 entries


**Misc**

- `launcher` (fix) Fixed a crash when opening a chat from the friends list
- `launcher` (fix) Fixed dragging and dropping files not importing anything across all dropzone types
- `launcher` (improvement) Improved loading placeholder consistency across the Launcher

**Profiles**

- `launcher` (feature) Added support for importing .dawnpack profile packs by dragging them in or double-clicking them
- `launcher` (fix) Fixed imported modpacks putting their mods in the wrong folder when sharing your main .minecraft
- `launcher` (fix) Fixed snapshot versions swapping back to the latest release when launching
- `launcher` (fix) Fixed the game directory notice incorrectly labeling a custom folder as the global .minecraft
- `launcher` (fix) Fixed the mods tab showing no mods on Lunar version profiles even though they were installed and working
- `launcher` (fix) Fixed user-added mods, resource packs, and shaders being removed when a modpack updates to a new version

### 2026-07-18 05:00 · v2.22.21-2630 · game · 10 entries


**Misc**

- `1.8-family` (fix) Fixed Toggle Sprint/Sneak triggering other actions bound to the same key
- `1.8-family` (fix) Fixed a black screen when using Rewind on macOS
- `1.8-family` (fix) Fixed a crash when playing with certain third-party mods that modify player skins
- `newer-only` (fix) Fixed a crash with emotes when wearing certain head items on 1.21.4+
- `1.8-family` (fix) Fixed companions staying visible when the player has an Invisibility Potion active
- `1.8-family` (improvement) Improved Bedwars Level Head colors and stars to match Hypixel's current prestige schemes
- `newer-only` (improvement) Improved FPS on 26.2 with various rendering optimizations

**Potion Counter**

- `1.8-family` (feature) Added back the Potion Counter Mod, showing how many healing potions or mushroom stews you're holding

**SkyBlock**

- `1.8-family` (feature) Added a Vanilla Item Models setting that restores the classic item look before, with a /lcitem command to customize individual items
- `1.8-family` (improvement) Improved the Skyblock mod settings with better categories and more visible labels

### 2026-07-18 05:00 · v2.22.22-2630 · game · 3 entries


**Chat**

- `1.8-family` (feature) Added a Chat Peek keybind, allowing you to hold it to view recent chat without opening the chat box or giving up movement control

**Main Menu**

- `1.8-family` (feature) Added a Server Discovery screen, recommending servers we think you'll enjoy!

**Misc**

- `newer-only` (fix) Fixed a crash on 26.2 caused by nearby players wearing 3D cosmetics

### 2026-07-24 05:00 · v2.22.23-2630 · game · 17 entries


**Misc**

- `1.8-family` (feature) Added an Auto Reconnect option that automatically reconnects you to a server after being disconnected
- `1.8-family` (feature) Added an Enchantment QuickDisplay to the Inventory Mod, showing an overlay on enchanted items
- `1.8-family` (fix) Fixed Toggle Sprint not working on 1.7 when the Sprint key is bound to a mouse button
- `newer-only` (fix) Fixed a brief freeze when tabbing out of the game on 26.1+
- `newer-only` (fix) Fixed a rendering issue with Apollo beams on 1.21.2+ with Sodium
- `1.8-family` (fix) Fixed certain settings resetting after switching between legacy and modern versions
- `newer-only` (fix) Fixed enchanted shields and items turning invisible on 26.2 with a shield or item cosmetic equipped
- `newer-only` (fix) Fixed shield cosmetics not raising when blocking with a shield in each hand on 26.2
- `1.8.9` (fix) Fixed the Overlay Mod showing unsupported options on 1.7 and 1.8
- `1.8-family` (improvement) Improved FPS with multiple rendering optimizations

**Mod Menu**

- `1.8-family` (feature) Added the ability to favorite mods, pinning them to the top of the mod list

**Screenshots**

- `1.8-family` (feature) Added a Delete option to the Screenshot Uploader chat message
- `1.8-family` (feature) Added screenshot copying on macOS
- `1.8-family` (fix) Fixed screenshots opening in the browser instead of an image app on legacy versions

**Skyblock**

- `1.8-family` (fix) Fixed the custom chime volume setting having no effect
- `1.8-family` (improvement) Improved the Diana burrow beam to now fade out as you approach it

**Turbo Block Entities**

- `1.8-family` (feature) Added Turbo Block Entities, improving FPS on servers with large numbers of block entities such as chests and signs

### 2026-07-31 05:00 · v2.22.24-2631 · game · 13 entries


**Chat Mod**

- `1.8-family` (feature) Added Chat Heads, showing player heads next to their messages
- `1.8-family` (feature) Added Emojis to the Chat Mod, with autocomplete support for shortcuts like :smile:

**F3 Display Mod**

- `1.8-family` (feature) Added Chunks and Allocation Rate fields to the F3 Mod

**Hitbox Mod**

- `1.8-family` (feature) Added an "Only Show When Hittable" option that only shows hitboxes when you're close enough to hit the target

**Misc**

- `1.8-family` (fix) Fixed Nick Hider causing rendering issues with nametags on 26.x
- `1.8-family` (fix) Fixed Nick Hider using the wrong player model after switching accounts in-session
- `1.8-family` (fix) Fixed equipped cosmetics sometimes disappearing
- `1.8-family` (fix) Fixed the enchant glint on Shield cosmetics changing speed and pattern when swapping held items
- `1.8-family` (improvement) Improved FPS on servers that use large numbers of display entities
- `1.8-family` (improvement) Improved the Menu Blur, Motion Blur, and Color Saturation mods to be compatible with each other and Minecraft Post Shaders

**Rewind**

- `1.8-family` (fix) Fixed clicking a keyframe not moving the playhead to that position

**SkyBlock**

- `1.8-family` (fix) Fixed a crash when entering the Garden with pest plot borders enabled

**Waypoints Mod**

- `1.8-family` (feature) Added a keybind to instantly create a waypoint at your current location

### 2026-07-31 06:00 · v3.7.13 · launcher · 23 entries


**Home Page**

- `launcher` (feature) Added a right-click context menu on news posts to mark them as read or unread
- `launcher` (improvement) Improved Launcher alerts to now appear on every page instead of just the home screen

**Misc**

- `launcher` (feature) Added 4K resolution support and presets for in-game settings
- `launcher` (fix) Fixed clicking the Lunar Client dock icon on macOS now restoring the last focused window
- `launcher` (fix) Fixed dragging and dropping mods not working on Windows
- `launcher` (fix) Fixed the JVM arguments save button floating in the wrong position
- `launcher` (fix) Fixed the clone profile option appearing on Lunar and vanilla versions

**Mission Control**

- `launcher` (fix) Fixed confirmation popups appearing in every open window instead of just the one you're in
- `launcher` (fix) Fixed the console randomly stopping auto-scroll during heavy log bursts

**Modpacks**

- `launcher` (feature) Added a warning when installing suspicious third-party content
- `launcher` (fix) Fixed Forge and NeoForge modpacks crashing instantly at launch
- `launcher` (fix) Fixed modpack zips failing to import when re-zipped from a folder
- `launcher` (fix) Fixed sorting modpacks by newest now using your import date instead of the original publish date

**Profiles**

- `launcher` (feature) Added a Worlds tab to manage and import worlds across profiles
- `launcher` (feature) Added the ability to copy worlds, mods, resource packs, shaders, and data packs from one profile into another
- `launcher` (feature) Added the ability to import profiles from Modrinth, CurseForge, Prism, MultiMC, GDLauncher, ATLauncher, and Dawn
- `launcher` (fix) Fixed Forge and NeoForge modpacks launching with the wrong loader version
- `launcher` (fix) Fixed a modpack update wiping all mods and launching the game without them
- `launcher` (fix) Fixed modpacks using a shared .minecraft folder, causing the Launcher to run out of open files
- `launcher` (fix) Fixed mods and content lists not updating when files were added directly to a custom game directory
- `launcher` (improvement) Improved lcpack exports, allowing you to choose which files to include, such as configs, options, and server lists
- `launcher` (improvement) Improved the profiles page with new redesigned vertical cards

**Satellite**

- `launcher` (feature) Added the ability to pin conversations to the top of your chat list

### 2026-08-02 05:00 · v2.22.25-2631 · game · 5 entries


**Misc**

- `newer-only` (fix) Fixed player nameplates breaking on 1.21.3-1.21.8 when cosmetics or emotes were active
- `1.8-family` (fix) Fixed the main menu appearing extremely zoomed in on High-DPI displays when using FancyMenu
- `1.8-family` (improvement) Improved compatibility with the CobbleVerse modpack, including fixes for the Trainer Card, VanillaBackport, and WorldEdit CUI mods

**SkyBlock**

- `1.8-family` (feature) Added support for the Torrhus Canyon update, including: Added a foraging beacon solver Added a caught Critters list HUD Added Safari rainbow bell waypoints Added Sparkling Critter alerts and waypoints Added an option to mute Beeheemoth sounds Added new locations and legendary and mythic sea creatures
- `1.8-family` (fix) Fixed the Croesus HUD breaking after a Hypixel update

### 2026-08-06 05:00 · v2.22.26-2632 · game · 17 entries


**Bossbar**

- `1.8.9` (fix) Fixed text position not working on 1.7 and 1.8
- `1.8-family` (fix) Fixed the name in preview mode being incorrect

**Chat**

- `1.8-family` (fix) Fixed a server-sent GUI close being blocked while chat was open
- `1.8-family` (fix) Fixed emojis leaking outside of chat into tab lists, scoreboards, nametags, and holograms
- `newer-only` (fix) Fixed the Copy Chat keybind not working on 1.21.11 and newer

**GUI Scale**

- `1.8-family` (fix) Fixed Enchantment QuickDisplay numbers drifting off their items with Inventory Scale
- `1.8-family` (fix) Fixed clicks in the Custom Storage Overlay landing in the wrong position when using Inventory Scale
- `1.8-family` (fix) Fixed the enchanting table book and inventory player model rendering offset or blurry with Inventory Scale

**Misc**

- `1.8-family` (fix) Fixed Hypixel Ravengard automatically disabling the Scoreboard Mod, Tab Editor Mod, and GUI Scale Mod
- `1.8-family` (fix) Fixed companion shadows lagging behind while moving and not respecting the Entity Shadow setting
- `1.8-family` (fix) Fixed several crashes related to Turbo Block Entities
- `newer-only` (fix) Fixed shield colors applying to the wrong shield in F5 on 1.21.9+
- `1.8-family` (improvement) Improved FPS across multiple rendering optimisations
- `1.8-family` (improvement) Improved the Lunar Client logo in nametags to a higher resolution

**Potion Effects**

- `1.8-family` (feature) Added a Vanilla HUD option to the Potion Effects Mod

**Resource Packs**

- `newer-only` (improvement) Improved resource pack load and reload times significantly on 1.21.11+

**SkyBlock**

- `1.8-family` (improvement) Improved the Etherwarp Overlay to be more accurate and reliable

### 2026-08-07 05:00 · v2.22.27-2632 · game · 8 entries


**Misc**

- `1.8-family` (feature) Added an option to offset cosmetics vertically when wearing a chestplate
- `1.8-family` (fix) Fixed Rewind being able to execute clickable chat events, such as opening links, while viewing a recording
- `newer-only` (fix) Fixed a crash preventing some 1.21.11 Fabric players from launching the game
- `1.8-family` (fix) Fixed server links being able to open unsafe file paths and system shortcuts
- `1.8-family` (fix) Fixed the Lunar Client logo and badges rendering with no depth in nametags on legacy versions
- `1.8-family` (fix) Fixed the Mod List Layout toggle applying incorrect sizing, particularly in the main menu
- `1.8-family` (improvement) Improved FPS with multiple rendering optimizations

**Third Party Mods**

- `1.8-family` (fix) Fixed a crash issue with Client Tweaks, Elytra Autopilot, and AsyncParticles

### 2026-08-09 06:00 · v3.7.14 · launcher · 10 entries


**Misc**

- `launcher` (fix) Fixed the confirm action modal's loading state to use a spinner instead of animated dots
- `launcher` (fix) Fixed the content warning modal being unusable with long flagged content lists
- `launcher` (fix) Fixed unintended browser-style tooltips appearing on some icons
- `launcher` (improvement) Improved tooltip styling and consistency across the Launcher

**Mods**

- `launcher` (feature) Added dependency version disclosure to the mod install modal, letting you see and opt out of what will be installed
- `launcher` (fix) Fixed dependencies installing the wrong version instead of what the mod actually supports
- `launcher` (fix) Fixed the sync button on user modpacks always opening the migrate dialog

**Profiles**

- `launcher` (feature) Added an error toast when importing a broken or invalid profile pack, instead of failing silently
- `launcher` (fix) Fixed mods being removed from the Launcher when they're removed from the base modpack
- `launcher` (fix) Fixed the featured image not showing for user modpacks in the profile gallery

### 2026-08-12 05:00 · v2.22.28-2633 · game · 16 entries


**Action Bar**

- `1.8-family` (feature) Added a new Action Bar mod, letting you move and scale the action bar

**Cosmetics**

- `1.8-family` (fix) Fixed height-adjustable headwear being able to use values outside the slider's range

**Crosshair**

- `1.8-family` (feature) Added an Elytra indicator, with an optional firework propulsion indicator

**Light Overlay**

- `1.8-family` (feature) Added a new Light Overlay mod, which shows the light levels of blocks where mobs can spawn

**Misc**

- `newer-only` (fix) Fixed a crash with Sodium on 1.21.2
- `newer-only` (fix) Fixed the title screen rendering twice on 26.2
- `1.8-family` (improvement) Improved FPS performance while using Sodium
- `1.8-family` (fix) Improved Reduced Debug Info to properly hide coordinates and direction in the Coordinates, MiniMap, and Direction HUD mods
- `1.8-family` (improvement) Improved base modpack mod versions and removed ReplayMod and Noxesium

**Rewind**

- `1.8-family` (fix) Fixed keyframing the speed property, changing the value of other speed keyframes
- `1.8-family` (fix) Fixed the Editor UI appearing fully black on some versions
- `1.8-family` (fix) Fixed undo/redo sometimes not updating the UI right away

**Third Party Mods**

- `newer-only` (feature) Bumped Fabric API to 0.157.0 on 26.2
- `1.8-family` (feature) Fixed a crash caused by the latest Mod Menu release
- `1.8-family` (fix) Fixed a crash on the main menu with the CobbleVerse modpack

**TierTagger**

- `1.8-family` (feature) Added support for PvPHQ

### 2026-08-12 06:00 · v3.7.15 · launcher · 5 entries


**Misc**

- `launcher` (fix) Fixed right-clicking one item then another making the second context menu vanish instantly
- `launcher` (fix) Fixed the launch button showing "Install & Play" for modpacks that were already installed
- `launcher` (improvement) Improved icon and tooltip consistency across the Launcher

**Mission Control**

- `launcher` (feature) Added a Screenshots tab, scoped to the running instance, with a shortcut to the full all-instances page

**Search**

- `launcher` (feature) Added a global search palette, opened with Cmd/Ctrl+K or the new topbar search icon, to jump to any page, setting, or action

### 2026-08-17 05:00 · v2.22.29-2634 · game · 25 entries


**Apollo**

- `1.8-family` (feature) Added Inventory and Chat Buttons, letting servers display clickable buttons around your inventory and above chat
- `1.8-family` (feature) Added a nametag visibility override for servers using text-display nametag setups
- `1.8-family` (feature) Added an option to disable Server/Apollo notifications

**Minimap**

- `1.8-family` (feature) Added an option to automatically save rendered map sections as images

**Misc**

- `1.8-family` (feature) Added a cancel button to Auto Reconnect's countdown on the disconnect screen
- `1.8-family` (feature) Added a keybind option to toggle mods on and off
- `1.8-family` (fix) Fixed 3D Skins disabling the second skin layer when using Suit Cosmetics
- `1.8-family` (fix) Fixed TierTagger's /lctiers command showing points and overall rank swapped
- `1.8-family` (fix) Fixed a crash on launch when using certain mods, such as Essential
- `1.8-family` (fix) Fixed broken TikTok links in Server Discovery
- `1.8-family` (fix) Fixed some mods losing their settings when switching to a version that doesn't support a sub-feature
- `1.8-family` (fix) Fixed the main menu and UIs appearing too large on macOS on Modern versions

**Rewind**

- `newer-only` (fix) Fixed Chroma Keying not working on 1.21.6+
- `newer-only` (fix) Fixed a crash when exiting a Rewind project on 26.2 with Sodium
- `1.8-family` (improvement) Improved the canvas resize animation to stay smooth regardless of framerate
- `1.8-family` (improvement) Improved the render region overlay's resizing and in/out point behavior

**Skyblock**

- `1.8-family` (feature) Added Murkbat Shard support
- `1.8-family` (feature) Added the ability to highlight Hideons in the Safari with Foraging Mob Highlights
- `1.8-family` (fix) Fixed Critters HUD title showing unique count instead of total
- `1.8-family` (fix) Fixed Foraging features not working on Moonglade Marsh
- `1.8-family` (fix) Fixed Mute Beeheemoth Sounds not muting all sounds
- `1.8-family` (fix) Fixed attribute shards not showing their price in lore in the Bazaar orders menu
- `1.8-family` (fix) Fixed the Caught Critters HUD not detecting Hideyho
- `1.8-family` (fix) Fixed the Fishing Reel Timer HUD not always displaying the timer
- `1.8-family` (improvement) Improved Sparkling Critter alerts and waypoints to be more accurate

### 2026-08-24 05:00 · v2.22.30-2635 · game · 28 entries


**Action Bar**

- `1.8-family` (fix) Fixed the action bar shifting position depending on the message when previewing

**Armor Status**

- `1.8-family` (feature) Added Armor Bars, showing armor type in the hotbar
- `1.8-family` (feature) Added a Vanilla HUD option

**Height Limit**

- `1.8-family` (feature) Added a standalone Height Limit mod with a block overlay and HUD display

**Inventory**

- `1.8-family` (feature) Added a Clear Search On Close option to Inventory Search
- `1.8-family` (fix) Fixed opening the search bar in Inventory Search with a keybind typing a character into it

**Misc**

- `1.8-family` (fix) Fixed Better Sounds missing most sounds and showing internal names
- `1.8-family` (fix) Fixed Lunar keybinds in Options missing until rebound
- `1.8-family` (fix) Fixed a crash on the multiplayer screen for offline accounts, most commonly with Essential installed
- `1.8-family` (fix) Fixed a crash when opening Minecraft's Controls screen
- `1.8-family` (fix) Fixed a crash when opening a cosmetic's settings
- `1.8-family` (fix) Fixed item display entities incorrectly using Turbo rendering when glowing
- `1.8-family` (fix) Fixed servers being unable to force color and dropdown settings with Apollo
- `1.8-family` (fix) Fixed skin layers being forced on or off incorrectly and applying your local settings to other players
- `newer-only` (fix) Fixed some block entities not rendering on 1.21.8 with Sodium 0.7+
- `1.8-family` (fix) Fixed the mouse cursor not resetting in UIs on legacy versions
- `1.8-family` (fix) Fixed typing decimals into a slider's number box not applying
- `1.8-family` (fix) Fixed various settings missing from specific mods

**Overlay**

- `1.8-family` (feature) Added Custom GUI Colors, letting you change container and hotbar colors
- `1.8-family` (feature) Added Headless Camel and Headless Llama options

**Rewind**

- `newer-only` (fix) Fixed Chroma Keying not working on 1.21.6+
- `1.8-family` (fix) Fixed GUI Scale Mod integration
- `newer-only` (fix) Fixed a crash when exiting a project on 26.2 with Sodium
- `1.8-family` (fix) Fixed color settings in the editor not applying
- `1.8-family` (fix) Fixed the resource packs option not applying
- `1.8-family` (improvement) Improved performance with location handling in singleplayer

**SkyBlock**

- `1.8-family` (fix) Fixed features using the profile ID not working until swapping lobbies
- `1.8-family` (fix) Fixed the Skill Progress HUD causing issues with skill-related features

### 2026-08-24 05:00 · v2.22.31-2635 · game · 15 entries


**Block Overlay**

- `1.8-family` (fix) Fixed the Darken mode inverting block colours instead of darkening them

**Inventory**

- `1.8-family` (feature) Added Item Drop Protection, letting you protect specific items from being accidentally tossed out

**Misc**

- `1.8-family` (fix) Fixed a compatibility issue with the Freelook mod
- `1.8-family` (fix) Fixed a crash when a nearby player was wearing a Mini-Me cosmetic
- `newer-only` (fix) Fixed a crash when joining a world with Iris shaders on 1.21-1.21.5
- `newer-only` (fix) Fixed a crash when player heads finished downloading on 1.21.4 and 1.21.5
- `1.8-family` (fix) Fixed a crash when rendering nametags with TierTagger enabled
- `1.8-family` (fix) Fixed a crash when toggling Flawless Frames with Sodium
- `newer-only` (fix) Fixed cosmetics showing as a placeholder texture on 1.21.4 and 1.21.5
- `1.8-family` (fix) Fixed emote particles from other players also appearing on your own character
- `1.8-family` (fix) Fixed emote particles not resizing correctly with the Mob Size mod
- `1.8-family` (fix) Fixed server-forced color settings not applying or applying the wrong color
- `1.8-family` (improvement) Improved compatibility with various mods

**Rewind**

- `1.8-family` (fix) Fixed a crash when hiding an entity in the editor

**Screenshots**

- `1.8-family` (fix) Fixed screenshots occasionally losing their world details when players were joining or leaving

### 2026-08-24 06:00 · v3.7.16 · launcher · 21 entries


**Misc**

- `launcher` (fix) Fixed chat messages in Satellite flickering and the app slowing down when sending messages quickly
- `launcher` (fix) Fixed launching pinned snapshot versions starting the latest release instead
- `launcher` (fix) Fixed the launcher crashing when the inbox receives a notification it can't read
- `launcher` (fix) Fixed the quickplay server popover not showing its background image
- `launcher` (fix) Fixed the wrong version's launch button updating when launching a non-first version
- `launcher` (improvement) Improved confirmation dialogs to state what will actually happen

**Modpacks**

- `launcher` (feature) Added an Install Modpack option to the profile wizard
- `launcher` (feature) Added the ability to install modpacks from any loader via deeplinks and pasted links
- `launcher` (fix) Fixed deleting a modpack while it's running, which could delete files out from under the game
- `launcher` (fix) Fixed picking an older modpack version being overridden by an update prompt
- `launcher` (fix) Fixed the release channel setting not actually filtering versions

**Screenshots**

- `launcher` (feature) Added Copy File Name and Copy File Path options
- `launcher` (feature) Added favoriting, a date filter, and viewer keyboard shortcuts
- `launcher` (feature) Added shift-click range selection and Ctrl/Cmd+A select-all
- `launcher` (fix) Fixed Mission Control's Screenshots tab staying empty until the game had been launched

**Storage**

- `launcher` (feature) Added a Storage overview showing your total storage usage
- `launcher` (feature) Added a per-profile breakdown to the Storage overview
- `launcher` (feature) Added cleanup actions for cached files and leftover profile folders

**Topbar**

- `launcher` (feature) Added a rebindable keybind to open Lunar FM, Search, and Back & Forward
- `launcher` (feature) Added back/forward navigation arrows
- `launcher` (feature) Added tooltips to the coins, inbox, search, and Lunar FM buttons

### 2026-08-31 06:00 · v3.7.17 · launcher · 21 entries


**Downloads**

- `launcher` (feature) Added a failure reason to the downloads panel when an install fails
- `launcher` (fix) Fixed modpack install progress sitting at 0% while the pack archive downloads
- `launcher` (fix) Fixed the downloads panel covering the content warning when installing a less popular mod

**Misc**

- `launcher` (fix) Fixed scrollbars in settings text boxes and menus not matching the rest of the Launcher
- `launcher` (fix) Fixed several typos and product name misspellings across the Launcher
- `launcher` (fix) Fixed some emojis in Satellite showing incorrectly on Windows
- `launcher` (fix) Fixed sorting CurseForge results by Followers actually sorting by category
- `launcher` (improvement) Improved keyboard and screen reader support for window controls and breadcrumbs
- `launcher` (improvement) Improved the launcher to respect your system's Reduce Motion accessibility setting

**Profiles**

- `launcher` (feature) Added Mod count and World count sorting options
- `launcher` (feature) Added multi-select to the Modpacks tab, with bulk clone and delete
- `launcher` (feature) Added the ability to export a profile as a Modrinth, CurseForge, or MultiMC pack, or as a plain Minecraft folder
- `launcher` (fix) Fixed an imported profile briefly showing another modpack's mods
- `launcher` (fix) Fixed deleting a profile with Isolate Profile enabled failing on Windows
- `launcher` (fix) Fixed newly created un-isolated profiles all sharing one mods folder

**Servers**

- `launcher` (feature) Added a Favorites tab, region and gamemode filters, and infinite scroll to the Servers page
- `launcher` (feature) Added a redesigned server info panel with live ping from your machine
- `launcher` (feature) Added the ability for servers to require their modpack to join instead of just recommending it

**Settings**

- `launcher` (feature) Added a rebindable shortcut for opening Settings, with conflict detection and swapping
- `launcher` (fix) Fixed the Visualize on Screen preview being oversized and spilling onto other monitors on Windows with display scaling
- `launcher` (fix) Fixed the settings menu losing your scroll position when switching tabs or reopening it

### 2026-09-01 05:00 · v2.22.32-33-2636 · game · 18 entries


**Apollo**

- `1.8-family` (fix) Fixed Team View markers getting stuck showing outdated player positions
- `1.8-family` (fix) Fixed inventory buttons overlapping the recipe book
- `newer-only` (fix) Fixed server features not working at all on 1.16.5-1.20.1 with Fabric

**Attack Indicator**

- `1.8-family` (fix) Fixed the Darken mode inverting block colours instead of darkening them

**Height Limit**

- `1.8-family` (fix) Fixed the barrier overlay ignoring the chosen barrier color

**Misc**

- `newer-only` (fix) Fixed a crash when opening Lunar menus with wings equipped on 1.21.6+
- `1.8-family` (fix) Fixed cosmetics disconnecting from the arm when Iris shaders are active
- `1.8-family` (fix) Fixed misleading crashes caused by a mod failing to load in the background
- `1.8-family` (fix) Fixed the Audio Subtitles Text Color setting not applying in-game
- `1.8-family` (fix) Fixed the main menu panorama freezing on Lunar themes when using the vanilla menu style
- `1.8-family` (improvement) Improved FPS when zoomed in and when moving the camera at high render distance
- `1.8-family` (improvement) Improved FPS while emoting in crowded areas

**Overlay**

- `1.8-family` (feature) Added a Fishing Bobber Overlay opacity slider

**Potion Effects**

- `1.8-family` (feature) Added Effect Duration Bars, showing potion effect duration bars in the inventory and HUD

**SkyBlock**

- `1.8-family` (fix) Added Upgrade Signal Strength support to the Foraging Beacon Solver
- `1.8-family` (feature) Added better HUD preview for Skyblock HUDs in the editor
- `1.8-family` (fix) Fixed several HUD elements rendering invisible

**Third Party Mods**

- `1.8-family` (improvement) Improved compatibility with the CustomSkinLoader mod

### 2026-09-03 06:00 · v3.7.18 · launcher · 8 entries


**Misc**

- `launcher` (feature) Added crash attribution for native game crashes on Windows, such as a crashing GPU driver
- `launcher` (fix) Fixed profile usage double-counting a shared game folder

**Mission Control**

- `launcher` (feature) Added a Notes tab to Mission Control for global or per-instance markdown notes

**Modpacks**

- `launcher` (feature) Added the content warning to modpack installs from a server's join prompt
- `launcher` (fix) Fixed clicking a newly installed modpack in the downloads panel not highlighting it
- `launcher` (fix) Fixed version settings showing blank fields for Forge, NeoForge, Quilt, and OptiFine profiles

**Versions**

- `launcher` (fix) Fixed a version card's launch button launching the wrong subversion
- `launcher` (fix) Fixed launching a selected vanilla snapshot starting the latest release instead

### 2026-09-05 05:00 · v2.22.34-2636 · game · 21 entries


**Cosmetics**

- `1.8-family` (feature) Added the ability to preview store packages in-game before purchasing

**Inventory**

- `1.8-family` (feature) Added a Hotbar Key Overlay showing hotbar slot keybinds directly on the hotbar

**Misc**

- `1.8-family` (fix) Fixed Host World defaulting to the wrong game mode, difficulty, and cheat settings
- `1.8-family` (fix) Fixed a Light Overlay Mod crash with Sodium
- `1.8-family` (fix) Fixed a crash caused by Apollo sending packets on a dead connection
- `1.8-family` (fix) Fixed mention sounds not playing for normal player chat messages
- `1.8-family` (fix) Fixed mod hotkeys still triggering while their mod was disabled
- `newer-only` (fix) Fixed the Rewind editor shifting down and leaving a black bar after minimizing the game on 1.21.5+
- `1.8-family` (fix) Fixed the loading screen appearing fully white on 1.7 with OptiFine Fast Render
- `1.8-family` (improvement) Improved mouse cursor resetting after closing menus with Custom Storage Overlay enabled

**Saturation**

- `1.8-family` (feature) Added a color option, including an inverse mode, with the outline now matching your resource pack

**Servers**

- `1.8-family` (feature) Added the ability to drag and drop reorder servers in the multiplayer list
- `1.8-family` (fix) Fixed pinned servers asking about their resource pack on every join

**SkyBlock**

- `1.8-family` (feature) Added Dungeon Notifications with room cleared, secrets, and kill blood alerts, plus a searchable sound picker
- `1.8-family` (feature) Added a Dungeon Waypoints overhaul with per-room storage, style presets, an edit mode, and sharing, including boss floor waypoints
- `1.8-family` (feature) Added dynamic timer colors to the dungeon tick timer and Storm HUDs
- `1.8-family` (feature) Added options to hide unpopped Invincibility items and keep the Dungeon Map visible with the player list open
- `1.8-family` (feature) Added prince tracking to the Better Map score
- `1.8-family` (feature) Added support for the Chocolate Factory Improvements update
- `1.8-family` (feature) Added terminal interaction box highlighting with a "looked at" color
- `newer-only` (fix) Fixed a crash on 1.16 and 1.17 caused by Dungeon Waypoints

### 2026-09-11 05:00 · v2.22.35-2637 · game · 19 entries


**Misc**

- `newer-only` (fix) Fixed Item Drop Protection only showing potions on 1.12.2 with Forge
- `1.8-family` (fix) Fixed TNT Countdown not showing for TNT held by Sulfur Cubes
- `1.8-family` (fix) Fixed a crash related to Turbo Entity rendering
- `1.8-family` (fix) Fixed mods that read the game version crashing the client at Launch
- `1.8-family` (fix) Fixed shader cloak normals looking incorrect while emoting
- `1.8-family` (fix) Fixed some Fabric mods crashing the client at Launch
- `1.8-family` (fix) Fixed the wrong row highlighting after scrolling in mod settings lists
- `newer-only` (improvement) Improved FPS performance on versions 1.21.6+
- `1.8-family` (improvement) Improved Launch speed performance

**Overlay**

- `1.8-family` (feature) Added Menu Button and Menu Text color options to Custom GUI Colors

**Rewind**

- `1.8-family` (fix) Fixed a crash when exporting from the render queue to a different drive
- `1.8-family` (fix) Fixed the Camera FOV property resetting when reopening projects
- `1.8-family` (improvement) Improved Flawless Frames to wait for chunk rendering to finish on modern, fixing chunk loading being visible in videos
- `1.8-family` (improvement) Improved video export accuracy, fixing sped up audio at lowered export framerates

**SkyBlock**

- `1.8-family` (fix) Fixed being unable to select an item for SkyBlock Inventory Buttons
- `1.8-family` (fix) Fixed terminal interaction boxes not covering both armor stands and highlighting correctly

**Third Party Mods**

- `1.8-family` (feature) Bumped Fabric Loader to 0.19.5
- `1.8.9` (feature) Bumped ReplayMod to 2.6.24 on 1.8.9 and 1.12.2
- `1.8-family` (fix) Fixed compatibility issues with the Gnetum mod

### 2026-09-14 05:00 · v2.22.36-2638 · game · 7 entries


**Language**

- `1.8-family` (feature) Added an option to use Minecraft's language menu instead of Lunar's
- `1.8-family` (fix) Fixed the Japanese Glyph Variants toggle missing from the language menu settings

**Misc**

- `1.8-family` (fix) Fixed a Chat crash caused by mods that use the Adventure library
- `1.8-family` (improvement) Improved Apollo's packet handling performance

**Rewind**

- `1.8-family` (feature) Added a new Depth of Field option

**SkyBlock**

- `1.8-family` (improvement) Improved the F7 terminal solvers to predict your clicks and cope with lag, with new Pending Color and Prediction Timeout options

**Team View**

- `1.8-family` (fix) Fixed player markers changing size when adjusting render distance

### 2026-09-15 05:00 · v2.22.37-2638 · game · 7 entries


**GUI Scale Mod**

- `1.8-family` (improvement) Added a default option to GUI Scale mod for vanilla's auto scale handling

**Hosted Worlds**

- `newer-only` (fix) Fixed hosts losing command access when disabling Allow Cheats on 26.2

**Misc**

- `newer-only` (fix) Fixed block outlines rendering at the wrong time with shaders on 26.2
- `1.8.9` (fix) Fixed the 1.8 Visuals Mod breaking arm swinging in third person when the Items category was disabled

**SkyBlock**

- `1.8-family` (fix) Fixed the Storage Hover Preview not displaying item stack sizes

**Third Party Mods**

- `1.8-family` (fix) Fixed a crash with the Sodium Chloride mod

**Time Changer**

- `1.8-family` (fix) Fixed sprint FOV zooming in roughly twice as fast while Time Passage is enabled

### 2026-09-16 05:00 · v2.22.38-2638 · game · 13 entries


**Apollo**

- `1.8-family` (fix) Fixed player markers and block highlights shaking and appearing offset at high coordinates

**Item Customizer**

- `1.8-family` (feature) Added Item Groups, letting you customize items like Swords, Bows, or Potions in bulk instead of one at a time
- `1.8-family` (feature) Added a Hands option with Both, Main Hand, Off Hand, and Separate values
- `1.8-family` (fix) Fixed list settings jumping to the bottom of the page when the settings page refreshes
- `1.8-family` (fix) Fixed newly added items and groups not appearing until reopening settings when opened from the main menu

**Misc**

- `1.8-family` (fix) Fixed Static FOV and dynamic FOV settings not working on Forge
- `newer-only` (fix) Fixed a kick to the title screen when toggling Motion Blur, Menu Blur, or Color Saturation on 1.21.3 and 1.21.4
- `1.8-family` (improvement) Improved FPS performance in particle-heavy areas
- `newer-only` (improvement) Improved rendering compatibility between Iris and the Locker on 26.2+

**Rewind**

- `1.8-family` (feature) Added the ability to edit multiple keyframes at once
- `1.8-family` (fix) Fixed layers bugging out when copy pasting them

**SkyBlock**

- `1.8-family` (feature) Added an option to hide flying wood and leaves while foraging

**TierTagger**

- `1.8-family` (feature) Added Multi Source support, with independent Primary and Secondary tier sources shown on either side of the nametag

### 2026-09-18 05:00 · v2.22.39-2638 · game · 17 entries


**Armor Status**

- `1.8-family` (feature) Added an Only Show In Inventory option for the Protection HUD
- `1.8-family` (fix) Fixed the Protection percentage showing the same value for different Protection levels

**Misc**

- `1.8-family` (fix) Fixed Fullbright conflicting with shaders, now pausing while shaders are active
- `1.8-family` (fix) Fixed a crash caused by a mod jar loading order conflict
- `1.8-family` (fix) Fixed a rare crash related to GUI rendering
- `1.8-family` (fix) Fixed the Crab Hat cosmetic not equipping
- `newer-only` (improvement) Improved FPS on Sodium when moving or rotating the camera on 26.2

**Pack Display**

- `1.8-family` (feature) Added a new option to ignore server Resource Packs

**Ping**

- `1.8-family` (feature) Added a new static background size option

**Rewind**

- `1.8-family` (fix) Fixed issues with timeline scrolling, media insertion, linked layer selection, and notification accuracy

**Third Party Mods**

- `newer-only` (fix) Fixed the main menu not loading during the initial resource reload with the RRLS mod installed on 1.21.11

**Toggle Sprint**

- `1.8-family` (feature) Added a new Always Sprint option

**Waypoints**

- `1.8-family` (feature) Added a complete rewrite of the Waypoints system, including export/import of waypoint groups and support for duplicate names
- `1.8-family` (fix) Fixed SkyBlock waypoints ignoring your location choice and resetting on edit
- `1.8-family` (fix) Fixed several situations where waypoints wouldn't save or update properly, or one broken waypoint breaking the whole system
- `1.8-family` (fix) Fixed waypoints from different worlds merging together when the world names matched

**Weather Changer**

- `newer-only` (fix) Fixed the Rain/Snow Strength slider working backwards on 1.21.3+

### 2026-09-20 06:00 · v3.7.19-20 · launcher · 16 entries


**Explore**

- `launcher` (fix) Fixed resource pack versions always showing as incompatible with your profile
- `launcher` (fix) Fixed shader pages only listing OptiFine instead of every loader the pack supports
- `launcher` (fix) Fixed the search box and filters appearing empty after navigating back to a previous search

**Misc**

- `launcher` (feature) Added a Garbage Collector setting for Minecraft 26.1+, with Automatic, ZGC, and G1 options
- `launcher` (fix) Fixed Quick Play's keyboard navigation reaching servers you couldn't see
- `launcher` (fix) Fixed the Settings tab opening the wrong profile after using back/forward navigation
- `launcher` (fix) Fixed the back and forward shortcuts navigating behind an open dialog
- `launcher` (fix) Fixed vanilla, Forge, NeoForge, and Fabric profiles failing to launch with error code 1

**Modpacks**

- `launcher` (feature) Added Profile Groups on the Modpacks page, letting you organize installed profiles into named, collapsible, and reorderable groups
- `launcher` (feature) Added a new option to compress Resource, Shader, and Data Pack folders
- `launcher` (feature) Added the ability to remove Lunar Client's built-in recommended modpacks from your list
- `launcher` (fix) Fixed CurseForge modpacks skipping their shader packs on install
- `launcher` (fix) Fixed large profile exports failing due to Windows file limits
- `launcher` (fix) Fixed switching a modpack between two installed versions failing, and made a failed switch restore your files
- `launcher` (fix) Fixed updating a linked modpack resetting your mod settings
- `launcher` (fix) Fixed your selected modpack being lost when switching tabs, including custom profiles

### 2026-09-22 05:00 · v2.22.40-2639 · game · 12 entries


**Apollo**

- `1.8-family` (feature) Added an option for servers to restrict fly boost outside creative mode

**Chat**

- `1.8-family` (feature) Fixed Copy Chat copying empty or incorrect text from older messages after chat setting changes or reconnecting

**Misc**

- `1.8-family` (fix) Fixed being unable to re-enable a pinned server's resource pack after declining it
- `1.8-family` (fix) Fixed inventory freezes and missing skin parts when opening the inventory on 1.7
- `1.8-family` (fix) Fixed text and menus rendering as solid colored bars while a marker was visible on legacy versions
- `1.8-family` (fix) Fixed the Drop Stack keybind not working in inventories, only the hotbar
- `1.8-family` (fix) Fixed the Particle Changer's Apply To All button not applying Custom Color settings
- `1.8-family` (fix) Fixed the Saturation Mod not updating immediately when using a spear with the Lunge enchantment
- `newer-only` (improvement) Improved FPS performance on 26.2 for users with Nvidia GPUs
- `1.8-family` (improvement) Improved Turbo Entities to keep working while the games tick is frozen

**Rewind**

- `1.8-family` (fix) Fixed an issue with Waypoints not working correctly in Rewind playback

**SkyBlock**

- `1.8-family` (feature) Added glow effects for blocks and entities

### 2026-09-23 05:00 · v2.22.41-2639 · game · 16 entries


**26.3 Support**

- `newer-only` (feature) Added full support for Minecraft 26.3

**Misc**

- `newer-only` (fix) Fixed Glint Colorizer coloring the whole item instead of just its glint on 26.3
- `newer-only` (fix) Fixed Smooth Teleport making the world slide too far on 26.3
- `newer-only` (fix) Fixed World Options missing from the pause menu on 26.3
- `1.8-family` (fix) Fixed a crash when flying with the Elytra crosshair on Fabric
- `newer-only` (fix) Fixed beds losing their Block Outline on versions before 26.3
- `1.8-family` (fix) Fixed pack display showing Fabric mods and internal Lunar packs

**Overlay**

- `1.8-family` (feature) Added a No Map Bobbing option, disabling view bobbing while holding a map in first person

**Rewind**

- `newer-only` (fix) Fixed a crash when joining a world after using 26.3
- `newer-only` (fix) Fixed random freezing when entering on 26.2+
- `newer-only` (fix) Fixed swing animation not being recorded on 26.3

**SkyBlock**

- `1.8-family` (feature) Added Kernels to the Harvest Feast tracker
- `1.8-family` (feature) Added a Builder's tool overlay
- `1.8-family` (feature) Added a Next Jacob's Contest HUD
- `1.8-family` (feature) Added a Stat Enchantment HUD, displaying your Legion and Bobbin' Time boost
- `1.8-family` (feature) Added a power orb and flare Deployment HUD

### 2026-09-23 06:00 · v3.7.21 · launcher · 6 entries


**Misc**

- `launcher` (fix) Fixed NeoForge 1.21.9 profiles failing to launch with a "patched Minecraft jar is missing" error
- `launcher` (improvement) Improved memory usage by releasing closed popups and Mission Control wiki pages after they're closed
- `launcher` (improvement) Improved performance by pausing the Quick Play rotation on the home page when the Launcher isn't focused

**Notifications**

- `launcher` (fix) Fixed special characters like slashes and ampersands showing as character codes in toast notifications
- `launcher` (improvement) Improved default notification settings to reduce spam

**Profiles**

- `launcher` (feature) Added distinct icons for Prism, MultiMC, Dawn, GDLauncher, and ATLauncher when importing profiles

### 2026-09-25 05:00 · v2.22.42-2639 · game · 10 entries


**Forge**

- `1.8.9` (feature) Added Forge mod loading for 1.8 and 1.12

**Inventory**

- `1.8-family` (feature) Added Hotbar Customizer, letting you move your hotbar around and switch it to a vertical layout

**Misc**

- `1.8-family` (fix) Fixed 3D Skins not applying to mannequins
- `1.8.9` (fix) Fixed Keep Chat History clearing chat when returning to the vanilla main menu on 1.7 and 1.8
- `1.8-family` (fix) Fixed Nick Hider's Show Real Skin keeping your old skin after changing it in Skin Changer
- `1.8-family` (fix) Fixed desktop notifications adding duplicate Lunar Client icons to the Windows system tray
- `newer-only` (fix) Fixed dropped items bobbing and floating above the ground with Item Physics on 26.1+
- `1.8-family` (fix) Fixed glass, leaves, and other see-through blocks flickering in containers when HUD Caching was on

**Rewind**

- `newer-only` (fix) Fixed the editor ignoring your mouse while the recording had chat, an inventory, or a container open on 1.7-1.12

**View Angle**

- `1.8-family` (feature) Added a new View Angle Mod to display useful info for Elytra flying

### 2026-09-29 05:00 · v2.22.43-2640 · game · 18 entries


**Borderless Fullscreen**

- `1.8-family` (improvement) Improved Borderless Fullscreen to behave as a true borderless window, fixing black screens and flickering when tabbing out with mismatched monitors

**Misc**

- `newer-only` (fix) Fixed 1.20.2 profiles failing to launch
- `1.8-family` (fix) Fixed Auto Who not running when a Hypixel Bed Wars game starts
- `1.8-family` (fix) Fixed Static FOV not applying while underwater
- `1.8-family` (fix) Fixed a crash and profile reset bug where default mods stayed active after being disabled
- `newer-only` (fix) Fixed dropped items appearing twice with 2D Items and shaders on 1.21.9+
- `newer-only` (fix) Fixed main menu buttons not responding when 26.2 opened in fullscreen
- `1.8.9` (fix) Fixed other players' Jams continuing to play after disconnecting on 1.7, 1.8, and 1.12
- `1.8-family` (fix) Fixed some text, such as the Ender Dragon's boss bar, showing a translation key instead of translated text on legacy
- `1.8-family` (fix) Fixed the Crosshair Mod's crosshair sitting slightly off-center
- `1.8-family` (fix) Fixed the Minimap's Full View not centering on the player
- `newer-only` (fix) Fixed your player model flickering or disappearing in the inventory while wearing armor with F1 on 1.20.5-1.21.1
- `1.8-family` (improvement) Improved FPS performance when using Menu Blur

**Particle Changer**

- `1.8-family` (feature) Added separate customization for Normal, Large, and Huge Explosion particles

**Profiles**

- `1.8-family` (feature) Added the ability to import Dawn client profiles

**SkyBlock**

- `1.8-family` (fix) Fixed Kuudra Pearl Waypoints rendering in the wrong position
- `1.8-family` (fix) Fixed the Higher or Lower dungeon solver sometimes highlighting blazes in the wrong order

**Third Party Mods**

- `1.8-family` (fix) Fixed compatibility with the BetterFps and MinecraftCapes mods

### 2026-09-30 06:00 · v3.7.22 · launcher · 7 entries


**Misc**

- `launcher` (fix) Fixed account settings opening to the wrong category from a deep link
- `launcher` (fix) Fixed global notes incorrectly saying they belong to one instance
- `launcher` (fix) Fixed the in-game checkout appearing tiny on monitors using Windows display scaling
- `launcher` (improvement) Improved dropdown styling consistency across the Launcher

**Modpacks**

- `1.8.9` (feature) Added Lunar Features support for Forge on 1.8.9 and 1.12.2, previously Fabric-only
- `launcher` (feature) Added a modal for when a Lunar modpack updates, asking before overwriting mods you've changed yourself
- `launcher` (fix) Fixed local .mrpack imports always being created as Fabric regardless of the pack's actual loader

### 2026-10-01 05:00 · v2.22.44-2640 · game · 11 entries


**Inventory**

- `1.8-family` (feature) Added Container Animations, adding opening/closing effects to containers and item movement

**Locator Bar**

- `newer-only` (feature) Added a new Locator Bar Mod for editing the player locator bar on 1.21.6+

**Misc**

- `1.8-family` (feature) Added support for Function keys in keybinds
- `newer-only` (fix) Fixed Lunar sounds, such as the theme transition and spray sounds, not playing on 1.12
- `1.8-family` (fix) Fixed Rewind not working on Forge
- `1.8-family` (fix) Fixed blurry text in Lunar Client menus on 1440p and 4K screens
- `1.8-family` (fix) Fixed the GUI Scale mod causing inventories to scale incorrectly or vanish when resizing the window or toggling fullscreen
- `newer-only` (fix) Fixed the game crashing on launch with some Fabric mods on 26.3
- `1.8-family` (improvement) Improved FPS performance when using Turbo optimizations

**SkyBlock**

- `1.8-family` (feature) Added Composter Helper, Greenhouse Water Highlight, Greenhouse Growth HUD, Vacuum Features, and pest counts above infested plots
- `1.8-family` (feature) Added a Safari Critter Checklist HUD

### 2026-10-05 06:00 · v3.7.23 · launcher · 21 entries


**Misc**

- `launcher` (fix) Fixed Fabric profiles being blocked from launching with a false "incompatible mods" error
- `launcher` (fix) Fixed Open Game Logs sometimes opening the previous session's logs after switching profiles
- `launcher` (fix) Fixed completed downloads for deleted profiles having a broken navigation action
- `launcher` (fix) Fixed empty radio station lists showing a blank panel instead of an error with retry
- `launcher` (fix) Fixed environment variables not showing a delete button with only one row
- `launcher` (fix) Fixed invalid deeplinks closing silently instead of showing an error
- `launcher` (fix) Fixed searching installed mods showing the wrong empty state when nothing matched
- `launcher` (fix) Fixed selecting Vanilla 26 losing its selection after changing snapshot visibility
- `launcher` (fix) Fixed the "Exit to Dock" option not working on macOS
- `launcher` (fix) Fixed the Enter key not selecting the main action in pop-ups
- `launcher` (fix) Fixed the closing-game notification not clearing when the game closed
- `launcher` (fix) Fixed the server info dialog staying open after clicking Play, and launch notifications not expiring

**Modpacks**

- `launcher` (feature) Added a low memory warning when launching large modpacks with 200+ enabled mods
- `launcher` (fix) Fixed CurseForge modpacks turning on mods the pack author had disabled
- `launcher` (fix) Fixed the bulk delete action not pluralizing for multiple selected modpacks

**Profiles**

- `launcher` (feature) Added more context menu actions, including Export Profile, View Mods, and Show in File Explorer
- `launcher` (fix) Fixed blank profile names being saved instead of rejected
- `launcher` (fix) Fixed mods being left behind when moving a game directory to or from .minecraft

**Screenshots**

- `launcher` (feature) Added typed start and end date fields to the date filter, in your region's date format

**Settings**

- `launcher` (feature) Added a Logs Type dropdown to Open Logs, letting you choose Launcher or Game Logs
- `launcher` (fix) Fixed the resolution preview being unreadable and not keyboard accessible

### 2026-10-06 05:00 · v2.23.1-2641 · game · 18 entries


**Armor Status**

- `newer-only` (fix) Fixed durability bars using outdated colors on 1.12 and newer

**Block Overlay**

- `newer-only` (fix) Fixed Block Overlay not showing with shaders on 1.20.1 and newer

**F3 Display**

- `newer-only` (feature) Added a Show Tags option to Targeted Entity on 26.1+

**Hit Color**

- `1.8-family` (fix) Fixed armor trims not changing color with Should Color Armor

**Item Counter**

- `1.8-family` (fix) Fixed a stray border appearing with Show Item Icon off
- `1.8-family` (fix) Fixed the Grouped option moving items out of place
- `1.8-family` (fix) Fixed the scroll bar flickering in settings

**Misc**

- `1.8-family` (feature) Added icons for Locator Bar, Momentum, Playtime, and WAILA
- `1.8-family` (fix) Fixed Apply To All and Copy from Normal dropping Chroma from colors
- `1.8-family` (fix) Fixed Donkey stats rendering in the wrong place with a chest equipped
- `newer-only` (fix) Fixed a crash joining a world on 1.21.11 with an older version of Sodium
- `1.8.9` (fix) Fixed the Lunar+ color preview not updating on 1.8.9
- `newer-only` (improvement) Improved FPS near the camera on 1.21.11+ with a texture filtering optimization

**Rewind**

- `1.8.9` (fix) Fixed entity highlight rendering in the wrong spot on 1.8-1.21.1

**Screenshots**

- `1.8-family` (fix) Fixed taking screenshots from unbound or unrecognized keys

**SkyBlock**

- `1.8-family` (fix) Fixed a lag spike when joining SkyBlock
- `1.8-family` (fix) Fixed the Higher or Lower dungeon solver's blaze ordering

**Toggle Sprint**

- `1.8-family` (fix) Fixed the mod hiding the tooltip of worn animated-dye armor on Hypixel SkyBlock

### 2026-10-09 05:00 · v2.23.2-2641 · game · 11 entries


**Apollo**

- `1.8-family` (fix) Fixed a crash when servers send invalid icons
- `1.8.9` (fix) Fixed servers not detecting Lunar Client on Forge 1.8.9 and 1.12.2

**Inventory**

- `1.8-family` (feature) Added |, & and ! operators to Inventory Search

**Item Counter**

- `1.8-family` (fix) Fixed potions showing incorrect glint or a dark box with Shiny Pots

**Misc**

- `newer-only` (fix) Fixed 1.21.2 crashing on launch with Sodium
- `1.8-family` (fix) Fixed a crash with third-party graphics backends such as mcopt on macOS
- `newer-only` (fix) Fixed a launch crash on 26.3 with resource packs that recolor menus
- `newer-only` (improvement) Improved FPS on vanilla 26.3 by caching chunk renders

**Rewind**

- `1.8-family` (fix) Fixed Rewind going out of sync while a world loads
- `1.8-family` (fix) Fixed the loading screen covering replays and exports after a pause

**Third Party Mods**

- `newer-only` (fix) Fixed a crash on 1.21.11 when minimizing with Dynamic FPS installed

### 2026-10-09 06:00 · v3.7.24 · launcher · 9 entries


**Misc**

- `launcher` (fix) Fixed back and forward not restoring each categoryâ€™s last used profile
- `launcher` (fix) Fixed blank stream names being accepted in Settings
- `launcher` (fix) Fixed disabled packs showing a .disabled suffix in their names
- `launcher` (fix) Fixed popups not opening from context menu items
- `launcher` (fix) Fixed rapid friend request toggles not saving your last choice
- `launcher` (fix) Fixed the Explore install target not opening the selected profile
- `launcher` (fix) Fixed the inbox tooltip showing over Search after closing it

**Modpacks**

- `launcher` (fix) Fixed older NeoForge modpacks crashing at launch

**Performance**

- `launcher` (improvement) Improved modded profile launch times by 5%

### 2026-10-12 05:00 · v2.23.3-2642 · game · 15 entries


**HUD Mods**

- `1.8-family` (feature) Added a Lock to Vanilla Position option to vanilla HUD mods
- `1.8-family` (feature) Added a Use Minecraft GUI Scale option to more HUD mods

**Hypixel Stats**

- `1.8-family` (feature) Added a new Hypixel Stats Mod covering Bedwars, Duels, Skywars, and Murder Mystery, replacing the old Bedwars stats

**Misc**

- `1.8-family` (fix) Fixed Auto Tip and Auto Who sending their commands several times per server switch
- `1.8-family` (fix) Fixed Shields playing the explosion sound twice in singleplayer
- `1.8-family` (fix) Fixed Skin Changer failing with an error when changing your skin
- `newer-only` (fix) Fixed a crash on versions before 1.21.5 caused by a rendering issue
- `newer-only` (fix) Fixed glowing entities rendering as solid silhouettes on 26.2
- `newer-only` (improvement) Improved FPS performance on versions 26.2+

**Rewind**

- `1.8-family` (fix) Fixed Rewind free camera moving faster than real time
- `newer-only` (fix) Fixed Rewind replay size on 1.21.5+

**SkyBlock**

- `newer-only` (fix) Fixed 1.12 Arrow Align counting item frame clicks twice
- `1.8-family` (fix) Fixed Goldor terminal and Storm purple pad countdown timings

**Third Party Mods**

- `1.8-family` (improvement) Improved Raised mod compatibility with Hotbar Customizer

**Vulkan**

- `newer-only` (feature) Added support for Vulkan Mod on 1.21.9-26.1.2

### 2026-10-14 05:00 · v2.23.4-2642 · game · 18 entries


**Apollo**

- `1.8-family` (feature) Added BHop and Staff Nametags mods for server staff
- `1.8-family` (fix) Added a Totem Counter module so servers can set the real totem pop count
- `1.8.9` (fix) Fixed the Mod Options button covering the Options button on Forge 1.8.9 and 1.12.2 when servers add Server Links

**Cosmetics**

- `1.8-family` (fix) Fixed Cloth Cloak turning off when switching cloaks
- `1.8-family` (feature) Fixed nearby players losing their Lunar logo after joining a server

**Media Player**

- `1.8-family` (feature) Added a new Media Player mod for viewing and controlling music or video playing on your computer

**Misc**

- `1.8-family` (feature) Added hex text color support for legacy versions
- `1.8-family` (fix) Fixed Horse Stats not showing in Rewind recordings
- `newer-only` (fix) Fixed Smooth FOV Transition in FOV Changer moving in visible steps on 1.19+
- `1.8-family` (fix) Fixed dragging servers in the multiplayer list being choppy on legacy versions
- `1.8-family` (fix) Fixed â€œPacket handling errorâ€ disconnects caused by scoreboard updates on some servers

**Radio**

- `1.8-family` (improvement) Improved the Radio HUD to follow the Media Players UI and an option to use the Minecraft font

**SkyBlock**

- `1.8-family` (feature) Added a new option for Slayer Boss Alert
- `1.8-family` (fix) Added crosshair lines to Hoppityâ€™s Egg Hunt, Metal Detector Solver, Slayer Miniboss Alert, and M7 Dragon Features
- `1.8-family` (fix) Fixed Magic Soup expiry showing when it should be hidden
- `1.8-family` (fix) Fixed the Gemstone Profit HUD color settings not applying
- `1.8-family` (fix) Fixed the Slayer Miniboss Alert not showing

**Third Party Mods**

- `1.8-family` (improvement) Improved Raised mod compatibility with Hotbar Customizer

### 2026-10-17 05:00 · v2.23.5-2642 · game · 24 entries


**Apollo**

- `1.8-family` (feature) Added BHop and Staff Nametags mods for server staff
- `1.8-family` (fix) Added a Totem Counter module so servers can set the real totem pop count
- `1.8.9` (fix) Fixed the Mod Options button covering the Options button on Forge 1.8.9 and 1.12.2 when servers add Server Links

**Armor Status**

- `1.8-family` (feature) Added an Auto option for Damage Position, now the default
- `1.8-family` (fix) Fixed Damage Position resetting to Left after restarting the game

**Chat**

- `1.8-family` (fix) Fixed Stack Spam Messages stacking blank lines with Timestamps on
- `1.8.9` (fix) Fixed typed chat messages being cleared on resize or fullscreen on 1.7, 1.8, and 1.12

**Custom Sky**

- `1.8-family` (feature) Added a new Custom Skies mod to replace the overworld sky or use a sky copied from a Resource Pack on any version

**Hide Foliage**

- `1.8-family` (feature) Added seagrass, roots, nether sprouts, bushes, dry grass, and leaf litter to the hidden plants

**Misc**

- `newer-only` (fix) Fixed End flashes not appearing on 26.3 with Time Changer on
- `newer-only` (fix) Fixed Shulker Box Preview item counts showing grey on 1.16-1.19.4
- `newer-only` (fix) Fixed Time Changer leaving the wrong time after a profile swap on 26.1+
- `1.8-family` (fix) Fixed Water Fog Density not working on 1.7 with OptiFine
- `newer-only` (fix) Fixed a crash on 26.3 with 1.7 Visuals Glint Rendering on
- `newer-only` (fix) Fixed a crash when reloading Resource Packs that change post-processing shaders on 1.21.6+
- `newer-only` (fix) Fixed hosted world state being lost when joining a friendâ€™s world on 1.20.5+
- `newer-only` (fix) Fixed menu cursor alignment on Linux 26.3
- `1.8-family` (fix) Fixed the Direction HUD marker value ignoring 0 opacity
- `1.8-family` (fix) Fixed the WorldEdit CUI selection staying visible after joining another server
- `1.8-family` (improvement) Improved FPS by optimizing how graphics are processed

**Potion Effects**

- `newer-only` (fix) Fixed Permanent Effects not hiding capped effects on 1.16-1.18
- `1.8-family` (fix) Fixed very long effects showing as a number instead of infinite

**Third Party Mods**

- `1.8-family` (fix) Fixed Borderless Fullscreen getting stuck after leaving it from a maximized window with Ixeris
- `1.8-family` (fix) Fixed Visual Workbench crashing the game on launch

### 2026-10-18 06:00 · v3.7.25 · launcher · 21 entries


**Explore**

- `launcher` (fix) Fixed modpack pages hiding versions that didnâ€™t match the selected profile
- `launcher` (fix) Fixed shaders not being deleted when uninstalled from Explore
- `launcher` (fix) Fixed the uninstall confirmation closing immediately

**Misc**

- `launcher` (fix) Fixed Modrinth modpacks missing their client-only files, which crashed some packs at launch
- `launcher` (fix) Fixed Quick Play servers reacting to the mouse while a modal is open
- `launcher` (fix) Fixed clicks on a modalâ€™s dimmed background reaching things underneath
- `launcher` (fix) Fixed player cards in the server info modal offering to open it again
- `launcher` (fix) Fixed the launcher crashing in the background when downloads keep stalling
- `launcher` (fix) Fixed the profile card sitting on top of the About and Settings modals
- `launcher` (fix) Fixed the screenshot editor highlighting Discard Changes on open
- `launcher` (fix) Fixed the server info modal closing when scrolling the play menu

**Profiles**

- `launcher` (feature) Added a new content list to every profile content tab, with inline version switching, updates, bulk actions, and sorting
- `launcher` (feature) Added a profile icon editor with symbol libraries, gradients, and randomization
- `launcher` (feature) Added a search bar to the Create New Profile menu
- `launcher` (fix) Fixed .webp images failing as a profile icon or featured image
- `launcher` (fix) Fixed a â€œcouldnâ€™t find settingâ€ message flashing after unlinking a modpack
- `launcher` (fix) Fixed dragging images onto the icon and background upload not working
- `launcher` (fix) Fixed failed modpack unlinks showing no error
- `launcher` (fix) Fixed other profilesâ€™ content being locked while a game is running
- `launcher` (fix) Fixed the highlight ring being clipped at the edge of lists
- `launcher` (fix) Fixed the profile card showing Close Game instead of Cancel Launch while starting

### 2026-10-21 05:00 · v2.23.6-2643 · game · 15 entries


**Attack Indicator**

- `newer-only` (fix) Fixed the hotbar turning gray with HUD Caching off on 1.21 and 1.21.1

**HUD Mods**

- `1.8-family` (feature) Added a Rounded Corners option to HUD mod backgrounds, with Apply To All in General settings

**Knockback Trainer**

- `1.8-family` (improvement) Improved the jump timing text to be movable and resizable in the HUD editor

**Misc**

- `1.8-family` (fix) Fixed a crash when closing the client after using cloth cloaks
- `newer-only` (improvement) Improved FPS performance on Sodium 26.3

**PVP Info**

- `newer-only` (fix) Fixed Bow Accuracy not counting hits on 1.21.2+
- `newer-only` (fix) Fixed Gapples Used not counting on 1.12
- `newer-only` (fix) Fixed Health Potions Used not counting thrown Splash Potions of Healing on 1.19.4+
- `newer-only` (fix) Fixed Hits Taken only counting hits from players on 1.19.4+
- `1.8-family` (fix) Fixed Lost Health and Regenned Health not tracking correctly
- `1.8-family` (fix) Fixed Melee Accuracy not counting hits on mobs

**Third Party Mods**

- `newer-only` (feature) Bumped Fabric Loader to 0.20.1

**WAILA**

- `1.8-family` (fix) Fixed WAILA showing Air when looking at fire
- `newer-only` (fix) Fixed broken End Portal and End Gateway names on 1.7-1.12
- `1.8.9` (fix) Fixed mob spawn eggs missing on 1.7 and showing as a plain egg on 1.8

### 2026-10-21 05:00 · v2.23.7-2643 · game · 3 entries


**Chat**

- `newer-only` (fix) Fixed clickable chat messages that run custom actions or open dialogs doing nothing on 1.21.6+

**Hit Color**

- `1.8-family` (feature) Added a separate held item hit color option

**Misc**

- `1.8-family` (fix) Fixed a crash on 1.7 when launching or playing the game

### 2026-10-23 05:00 · v2.23.8-2643 · game · 4 entries


**3D Skins**

- `1.8-family` (fix) Fixed the outer skin layer disappearing near the edge of Detail Distance

**Rewind**

- `1.8-family` (fix) Fixed a crash when no working audio device is available
- `1.8-family` (fix) Fixed the Loading level screen covering gameplay forever after switching warps

**Third Party Mods**

- `1.8-family` (fix) Fixed a crash on 1.7 when launching or playing the game

### 2026-10-26 05:00 · v2.23.9-10-2644 · game · 16 entries


**3D Skins**

- `newer-only` (fix) Fixed first-person sleeves being hidden by nearby blocks or drawn behind the arm on 26.3

**Misc**

- `1.8-family` (fix) Fixed 1.7.10 crashes when placing markers, raycasting entities, receiving a world border, or opening the creative inventory
- `1.8-family` (fix) Fixed a Hypixel Stats error on the Bed Wars sidebar
- `1.8-family` (fix) Fixed a Resource Display error with mod-provided resource packs
- `1.8-family` (fix) Fixed tab logos missing after reconnecting to Lunar Client services
- `1.8-family` (fix) Fixed the F3 allocation rate stalling or reading 0 MB/s
- `1.8-family` (improvement) Improved entity rendering to boost FPS performance

**Rewind**

- `1.8-family` (feature) Added Apollo cosmetics and emotes support
- `newer-only` (fix) Fixed a crash on 1.21.5+ when the preview didnâ€™t fit the window
- `1.8-family` (fix) Fixed missing view bobbing on legacy versions
- `1.8-family` (fix) Fixed the initial snapshot being mostly skipped
- `1.8-family` (fix) Fixed weird camera animations caused by position drifting

**Shields**

- `1.8-family` (fix) Fixed Inactive Shield Color showing on the wrong player or not at all

**Third Party Mods**

- `newer-only` (feature) Added support for ReplayMod on 26.3
- `newer-only` (fix) Fixed a launch crash on 1.19.2-3 with More Culling 0.17.0
- `newer-only` (fix) Fixed item frames and signs rendering incorrectly with More Culling and Turbo on 1.21.2+

### 2026-10-26 06:00 · v3.7.26 · launcher · 18 entries


**Explore**

- `launcher` (feature) Added result counts to the search bar

**Launch**

- `launcher` (fix) Fixed cancelling a launch mid-download crashing or hanging the launcher
- `launcher` (fix) Fixed joining a server with an out-of-date modpack failing instead of offering an update
- `launcher` (improvement) Improved CPU usage when checking game files before launch

**Misc**

- `launcher` (feature) Added a banner on the Capes tab pointing to the in-game locker for Lunar cosmetics
- `launcher` (fix) Fixed chat and friends not reconnecting after your connection drops
- `launcher` (fix) Fixed page lists getting cut off above the bottom of the window
- `launcher` (fix) Fixed stuck close buttons, loading spinners, and error messages across the launcher
- `launcher` (fix) Fixed the Minecraft wiki opening your browser in other languages in Mission Control
- `launcher` (fix) Fixed unlinking a social account from an external link skipping confirmation

**Profiles**

- `launcher` (feature) Added an empty state with create and install buttons when you have no profiles
- `launcher` (feature) Added syncing of game settings, servers, packs, and command history across profiles
- `launcher` (fix) Fixed clearing a custom pre-launch command running the global one
- `launcher` (fix) Fixed enabling a disabled mod overwriting another copy of it
- `launcher` (fix) Fixed hovering a profile briefly showing another profileâ€™s mods
- `launcher` (fix) Fixed mods being flagged as missing MixinExtras on Lunar profiles
- `launcher` (fix) Fixed the loader icon missing in the versions sidebar for profiles using the vanilla loader

**macOS**

- `launcher` (feature) Added dynamic native menus for accounts, notifications, radio, settings, and support

### 2026-10-26 06:00 · v3.7.27 · launcher · 2 entries


**Misc**

- `launcher` (fix) Fixed Badlion Client launches getting stuck and never opening the game
- `launcher` (fix) Fixed launch issues caused by non-English OS languages

### 2026-10-27 05:00 · v2.23.11-2644 · game · 10 entries


**Hosted Worlds**

- `newer-only` (fix) Fixed players being unable to join after the host stops and restarts hosting on 26.2+

**Misc**

- `1.8-family` (feature) Added new icons to the Freelook and Snaplook mods
- `1.8.9` (fix) Fixed the first server join sometimes failing with a NullPointerException on 1.8.9 and 1.12.2
- `1.8-family` (improvement) Improved FPS in various situations across all versions
- `1.8-family` (improvement) Improved overall Cosmetic performance impact
- `1.8-family` (improvement) Improved startup time, especially on newer versions

**SkyBlock**

- `1.8-family` (feature) Added a Compact option to the dungeon mapâ€™s Score Info setting
- `newer-only` (fix) Fixed custom waypoint fills disappearing on 26.3 with Show Through Walls off
- `1.8-family` (fix) Fixed dungeon score estimates, including bat bonus counting one bat per run instead of one per player

**Speclook**

- `1.8-family` (feature) Added a new Speclook mod, a free camera available only in singleplayer worlds

### 2026-10-29 05:00 · v2.23.12-2644 · game · 11 entries


**Chat**

- `1.8-family` (fix) Fixed being disconnected by certain server action bar messages
- `1.8-family` (fix) Fixed chat messages from some mods skipping features like message stacking

**Cosmetics**

- `1.8-family` (fix) Fixed a rare crash when a player started or stopped an emote
- `newer-only` (fix) Fixed a rare crash when a shader cloak loaded on 1.7-1.12
- `1.8-family` (fix) Fixed jittery pet cosmetic animations

**Misc**

- `1.8-family` (fix) Fixed Fabric failing to start on fabric-loader 0.17.3 and older
- `newer-only` (fix) Fixed chunks flickering on 26.2+ when using Shaders

**Performance**

- `newer-only` (feature) Added HUD Caching support for 1.21.6+
- `1.8.9` (fix) Fixed a performance issue with Fast Nametags on 1.8-1.12
- `newer-only` (improvement) Improved FPS with Smooth Chat and chroma text on 1.7-1.12

**Third Party Mods**

- `newer-only` (fix) Fixed a crash with the latest ReplayMod on 1.21-1.21.8

### 2026-10-30 06:00 · v3.7.28 · launcher · 12 entries


**Launch**

- `launcher` (fix) Fixed Java installs on Windows getting stuck after antivirus briefly blocks a file
- `launcher` (fix) Fixed incompatible Fabric mods booting and crashing instead of showing a warning
- `launcher` (fix) Fixed launch errors from failed downloads saying Unexpected Error
- `launcher` (fix) Fixed texture and cosmetic updates sometimes failing to download

**Misc**

- `launcher` (feature) Added an Add a friend shortcut to the end of the Friends List
- `launcher` (improvement) Improved Launcher performance while in the background
- `launcher` (improvement) Improved Launcher security and memory usage

**Modpacks**

- `launcher` (fix) Fixed mods updated past their modpackâ€™s version offering a downgrade

**Multi-Instancing**

- `launcher` (feature) Added a running instances list in the sidebar with per-instance close
- `launcher` (feature) Added an instance switcher with per-instance logs to Mission Control
- `launcher` (feature) Added the ability to run more than one instance of the game at once

**Servers**

- `launcher` (feature) Added a Statistics tab showing a serverâ€™s player count history

### 2026-10-31 06:00 · v3.7.29 · launcher · 3 entries


**Launch**

- `launcher` (fix) Fixed the Launcher refusing to launch an instance because it thought one was already running

**Misc**

- `launcher` (improvement) Improved performance across background usage, modpack browsing, and content installs

**Profiles**

- `launcher` (fix) Fixed new modpack mods showing as removed after switching versions

### 2026-11-01 06:00 · v2.23.13-2644 · game · 10 entries


**1.7 Visuals**

- `1.8-family` (fix) Fixed Hypixelâ€™s sword blocking overlapping the Block Hitting animation
- `1.8-family` (fix) Fixed a punch animation playing when eating or drinking on Hypixel

**FPS**

- `1.8-family` (feature) Added a Show FPS Text option to show just the number without the label

**Misc**

- `1.8-family` (feature) Added hover tooltips showing the command a QuickPlay or SkyBlock Commands button runs
- `1.8-family` (fix) Fixed a crash with the Minimap mod caused by a black minimap texture
- `newer-only` (fix) Fixed a lag spike on the first hit after launching on 1.21.11+
- `1.8-family` (improvement) Improved compatibility with server Resource Packs that build custom HUDs
- `1.8-family` (improvement) Improved in-game performance and stability across all versions

**SkyBlock**

- `1.8-family` (fix) Fixed the Stat Enchantment HUD showing the wrong boost with animated armor

**Waypoints**

- `1.8-family` (improvement) Improved the Waypoint Menu keybind and removed its conflicting default keybind

### 2026-11-02 07:00 · v3.7.30-31 · launcher · 7 entries


**Launch**

- `launcher` (feature) Added re-detecting games that are still running after a launcher restart
- `launcher` (feature) Added the ability to launch a running profile a second time from a temporary copy thatâ€™s deleted when it closes
- `launcher` (feature) Fixed running games showing the wrong rank colour or account under Running Instances

**Linux**

- `launcher` (fix) Fixed the launcher appearing oversized and cut off when display scaling is on

**Misc**

- `launcher` (fix) Fixed log uploads failing after playing
- `launcher` (fix) Fixed missing player heads on group chats and hosted world invite notifications
- `launcher` (improvement) Improved Launcher performance and memory usage

### 2026-11-04 06:00 · v2.23.14-2645 · game · 10 entries


**Apollo**

- `newer-only` (fix) Fixed server-enabled features sometimes turning off after switching servers with Fabric on 1.21.9+

**Misc**

- `1.8-family` (fix) Fixed a black screen flashing between the loading screen and the main menu when launching with Fabric mods
- `1.8-family` (fix) Fixed freezes when adding Resource Packs with the Pack Organizer

**Rewind**

- `1.8-family` (improvement) Improved the missing mods warning to scroll instead of running off the screen

**SkyBlock**

- `1.8-family` (feature) Added Garden pest, rare Diana mob, and selected sea creature outlines
- `1.8-family` (feature) Added red outlines for wrong Three Weirdos chests
- `1.8-family` (fix) Fixed Voidgloom and Inferno Demonlord slayer features not detecting your boss after Hypixelâ€™s nametag change
- `1.8-family` (fix) Fixed attribute levels not showing as stack sizes on numbered Attribute Menu pages
- `1.8-family` (fix) Fixed timers counting up instead of down with Use Tick Timers off
- `1.8-family` (improvement) Improved dungeon and slayer highlights to use glow outlines

### 2026-11-04 07:00 · v3.7.32 · launcher · 9 entries


**Misc**

- `launcher` (fix) Fixed a Launcher crash when a game file download gets cut off
- `launcher` (fix) Fixed a Linux crash when the terminal that started the Launcher closes
- `launcher` (fix) Fixed an error when a game exits while the Launcher is disconnected
- `launcher` (fix) Fixed an error when the Launcher loads profiles before the version list downloads
- `launcher` (fix) Fixed missing player heads on group-chat and hosted-world invite notifications

**Mission Control**

- `launcher` (feature) Added a Content tab for managing a running instanceâ€™s mods, resource packs, and shaders
- `launcher` (fix) Fixed an error when a log tooltip is open while the log list scrolls
- `launcher` (fix) Fixed launching a second instance or opening a second Mission Control window failing

**Profiles**

- `launcher` (fix) Fixed the profile import window jumping off-screen when selecting profiles or mods

### 2026-11-06 06:00 · v2.23.15-2645 · game · 12 entries


**Markers**

- `1.8-family` (fix) Fixed shared markers not showing the marked playerâ€™s name and the correct item variant

**Misc**

- `1.8-family` (fix) Fixed crashes from unusual text components sent by mods or servers
- `1.8-family` (fix) Fixed crashes when the connection to Lunar Client services times out
- `1.8-family` (fix) Fixed errors from the Dungeon Blessing HUD and Kill Sounds with an empty tab footer or title
- `1.8-family` (fix) Fixed invalid crosshair import codes crashing or freezing the game
- `1.8-family` (fix) Fixed invalid hover tooltips crashing the client on legacy versions
- `1.8-family` (fix) Fixed the Launcher showing a deleted account for a running game after deleting it in-game
- `1.8-family` (fix) Fixed the game crashing in the Storage Overlay with a small window
- `newer-only` (fix) Fixed the resourcepacks.gg button being invisible in the Resource Packs menu on 1.21.6+

**Profile Sharing**

- `1.8-family` (feature) Added profile sharing by code, so you can share a profile and import profiles from others

**Rewind**

- `1.8-family` (fix) Fixed Rewind crashing when the UI loads late after stopping
- `1.8-family` (fix) Fixed Rewind video exports getting stuck while riding another entity

### 2026-11-08 06:00 · v2.23.16-2645 · game · 9 entries


**Inventory**

- `1.8-family` (feature) Added Potion QuickDisplay, showing each potionâ€™s effect icon and strength on its slot

**Misc**

- `1.8-family` (feature) Added instructions in the Locker for unlocking the Discord server tag reward
- `1.8-family` (fix) Fixed a crash when joining a server from the friends list
- `1.8-family` (fix) Fixed the boss bar, action bar, and scoreboard not displaying correctly with custom shaders and HUD Caching on
- `1.8-family` (improvement) Improved FPS in a wide range of situations across many supported versions

**Rewind**

- `1.8-family` (fix) Fixed emotes recorded in snapshots stopping instantly
- `newer-only` (fix) Fixed hidden entitiesâ€™ shadows still rendering with shaders on 1.21.9+

**SkyBlock**

- `1.8-family` (improvement) Improved fishing by removing the unneeded Fix Fishing Bobber in Lava option

**Third Party Mods**

- `newer-only` (fix) Fixed a crash when joining worlds with beta Sodium versions on 26.3

### 2026-11-09 13:00 · v3.7.33 · launcher · 20 entries


**Explore**

- `launcher` (feature) Added author and organization pages for Modrinth and CurseForge

**Interface**

- `launcher` (feature) Added a Help & Support menu to the topbar
- `launcher` (improvement) Improved profile action hover states and the readability of player counts and tooltips
- `launcher` (improvement) Improved the layout with a slimmer sidebar, tighter spacing, and a simpler topbar

**Linux**

- `launcher` (feature) Added an offer to move the AppImage out of Downloads
- `launcher` (feature) Added the Launcher to your app menu, and kept it there across updates
- `launcher` (fix) Fixed Launch on Startup not working
- `launcher` (fix) Fixed Lunar Client links not opening the Launcher until the second launch
- `launcher` (fix) Fixed the Launcher closing immediately on startup on some older processors and virtual machines

**Misc**

- `launcher` (fix) Fixed a Launcher crash when the game writes a very large log
- `launcher` (fix) Fixed mods installed from Modrinth showing as CurseForge in your mods list
- `launcher` (improvement) Improved the Allow Launching a Profile More Than Once setting to be an advanced setting

**Search**

- `launcher` (feature) Added actions to search, such as launching profiles, changing settings, joining servers, and installing mods
- `launcher` (feature) Added shortcuts to start creating a profile or focus the search field

**Updater**

- `launcher` (feature) Added a â€œLauncher Updatedâ€ notification showing the installed version after an update
- `launcher` (feature) Added an update badge in the sidebar that shows download progress and installs when clicked
- `launcher` (improvement) Improved Launcher updates to install at startup or when idle, instead of restarting while youâ€™re using it
- `launcher` (improvement) Improved Windows update downloads to show progress

**Windows**

- `launcher` (feature) Added a tray menu with account switching, inbox, Lunar FM, and quick links
- `launcher` (fix) Fixed enabling, disabling, or updating mods failing when the file is briefly locked by antivirus

### 2026-11-10 07:00 · v3.7.34 · launcher · 1 entries


**Profiles**

- `launcher` (fix) Fixed profile descriptions, Java arguments, environment variables, and launch commands looking saved when saving failed

### 2026-11-11 06:00 · v2.23.17-2646 · game · 18 entries


**1.7 Visuals**

- `1.8-family` (fix) Fixed the block hit animation playing while placing blocks from the offhand

**Cosmetics**

- `1.8-family` (fix) Fixed neckwear being out of place while emoting
- `1.8-family` (fix) Fixed the Show Over Helmet, Chestplate, Leggings, and Boots options not working

**HUD Mods**

- `1.8-family` (fix) Fixed an extra space in PvP Infoâ€™s Eggs / Snowballs line
- `1.8-family` (fix) Fixed stray spaces in Stopwatch and Playtimeâ€™s â€œ12h 34mâ€ format
- `1.8-family` (fix) Fixed the WAILA Size Options heading missing a space

**Misc**

- `1.8-family` (fix) Fixed Apply To All buttons missing spaces between words
- `1.8-family` (fix) Fixed Global Toggle options squeezing two to a row in General settings
- `1.8-family` (fix) Fixed the Edit Profile screen showing placeholder labels
- `1.8-family` (fix) Fixed the Global Background heading in General settings missing spaces

**Performance**

- `1.8-family` (improvement) Improved FPS across many situations and supported versions

**Rewind**

- `1.8-family` (fix) Fixed projects getting stuck on a black preview when opened
- `1.8-family` (fix) Fixed video exports getting stuck at a server transfer
- `1.8-family` (fix) Fixed your player moving on its own after using the editor

**SkyBlock**

- `1.8-family` (feature) Added an Experimental Water Board mode with faster, community-made solutions
- `1.8-family` (fix) Fixed the Water Board solver not advancing when teammates flip levers
- `1.8-family` (fix) Fixed the Water Board solver skipping a step when a lever is shift-clicked without flipping

**Third Party Mods**

- `newer-only` (fix) Fixed Rewind world snapshots failing with AntiXray on 1.18+

### 2026-11-11 07:00 · v3.7.35 · launcher · 5 entries


**Launching**

- `launcher` (feature) Added a warning before launching a profile more than once, showing what can conflict when both games share a folder
- `launcher` (improvement) Improved launching a profile more than once to start right away instead of copying the whole profile first

**Modpacks**

- `launcher` (fix) Fixed local imports getting stuck at 0% when thereâ€™s nothing to download or a download fails

**Profiles**

- `launcher` (fix) Fixed memory, resolution, and garbage collector settings looking saved when saving failed
- `launcher` (fix) Fixed mods, resource packs, and shaders silently coming back when they couldnâ€™t be uninstalled

### 2026-11-11 07:00 · v3.7.36 · launcher · 1 entries


**Windows**

- `launcher` (fix) Fixed the Launcher failing to open on some PCs with an â€œApplication Control policy has blocked this fileâ€ error

### 2026-11-13 06:00 · v2.23.18-2646 · game · 4 entries


**Performance**

- `1.8-family` (improvement) Improved FPS and memory usage across many situations and supported versions

**Third Party Mods**

- `newer-only` (fix) Fixed Menu Blur darkening Cobblemonâ€™s Summary screen and other mod screens on 1.20.5+
- `newer-only` (fix) Fixed a crash when joining worlds with the Sodium 0.9.3 beta on 26.3
- `1.8-family` (fix) Fixed startup crashes with certain Fabric and Forge mods

### 2026-11-16 06:00 · v2.23.19-2647 · game · 16 entries


**Armor Status**

- `1.8-family` (fix) Fixed the enchantment glint drawing as a box with Move Armor Pieces Individually on 1.7

**Cosmetics**

- `newer-only` (fix) Fixed armor disappearing while riding a boat with a pet equipped on 1.21.9-26.1.2
- `1.8.9` (fix) Fixed the game freezing when exiting a preview on 1.8 and 1.12

**HUD Caching**

- `newer-only` (fix) Fixed the tab list looking see-through on Forge 1.12
- `1.8.9` (fix) Fixed translucent items and fading titles drawing too dark on 1.8 and 1.12

**Key Strokes**

- `1.8-family` (feature) Added a Mouse Tracker that shows your mouse movement
- `1.8-family` (feature) Added an option to show only click counts on the LMB and RMB keys

**Misc**

- `1.8-family` (fix) Fixed nametags sometimes staying invisible after spawning until you turn the camera
- `1.8-family` (fix) Fixed obfuscated nametag text showing as readable
- `1.8-family` (fix) Fixed players in boats losing their lower half with Turbo Entities
- `newer-only` (fix) Fixed the scoreboard keeping your real nameâ€™s width after changing your nick on 26.1+

**Performance**

- `1.8-family` (improvement) Improved FPS and menu performance across many supported versions

**Rewind**

- `1.8-family` (fix) Fixed the editor showing an error screen after adding the Chat property

**Third Party Mods**

- `1.8-family` (fix) Fixed compatibility issues with Punchy

**Vulkan**

- `1.8-family` (fix) Fixed a crash when using the color pickerâ€™s eyedropper

**Waypoints**

- `1.8-family` (fix) Fixed long names overflowing the waypoint and group delete confirmations

### 2026-11-16 07:00 · v3.7.37 · launcher · 10 entries


**Gift Gauntlet**

- `launcher` (feature) Added friendsâ€™ gift requests, so you can gift them straight from the Launcher
- `launcher` (feature) Added your rank and progress next to your coins, with the top gifters on click

**Misc**

- `launcher` (feature) Added a Login via Link option to the guest Click to Login button and search
- `launcher` (fix) Fixed the Launcher sometimes getting stuck while closing

**Profiles**

- `launcher` (fix) Fixed loader version, update channel, Lunar features, and pack folder compression looking saved when saving failed
- `launcher` (fix) Fixed mods from Modrinth sometimes showing the name and author of an unrelated CurseForge re-upload
- `launcher` (fix) Fixed pack folder compression resetting after restarting the Launcher
- `launcher` (improvement) Improved the Mods, Resource Packs, and Shaders tabs by combining them into one Content tab
- `launcher` (improvement) Improved the tab bar to match the rest of the Launcher, with Settings on its own button

**Skin Changer**

- `launcher` (feature) Added a nametag editor to change your logo color, Lunar+ color, and badge

### 2026-11-18 06:00 · v2.23.20-2647 · game · 13 entries


**Misc**

- `1.8-family` (feature) Added optional momentum scrolling in client menus
- `1.8-family` (fix) Fixed favorite colors saving as a different color than the one selected
- `newer-only` (fix) Fixed joining a server sometimes failing with â€œStatus: 429â€ right after launching on 1.20.2+
- `1.8-family` (improvement) Improved mouse wheel scrolling in client menus

**Overlay Mod**

- `1.8-family` (feature) Added Custom Health Color and Custom Hunger Color to recolor your hearts and hunger bar
- `1.8-family` (feature) Added Water Source Outline and Lava Source Outline to outline the top of source blocks
- `1.8-family` (feature) Added individual color options for every block outline

**Performance**

- `1.8-family` (feature) Added a macOS option to disable Retina resolution for higher FPS
- `1.8-family` (improvement) Improved FPS and menu performance across many supported versions

**Security**

- `1.8-family` (fix) Fixed the recently disclosed Java vulnerability immediately after it was made public

**SkyBlock**

- `1.8-family` (fix) Fixed Spirit Leap class highlighting skipping teammates with long names

**Team View**

- `1.8-family` (fix) Fixed the automatic party check showing its reply in chat on Hypixel

**Vulkan**

- `newer-only` (fix) Fixed a crash when tabbing out of exclusive fullscreen on 26.2+

### 2026-11-18 07:00 · v3.7.38 · launcher · 11 entries


**Launching**

- `launcher` (fix) Fixed the Out of Memory fix button always saying Increase Memory, even when it lowers your allocated memory

**Linux**

- `launcher` (fix) Fixed Lunar Client doing nothing when double-clicked on newer Ubuntu-based distros

**Notes**

- `launcher` (fix) Fixed Shift+Tab typing a tab instead of outdenting a bullet or moving out of the note
- `launcher` (fix) Fixed moving the last note out of an instance leaving an Untitled copy behind
- `launcher` (fix) Fixed notes still showing Locked after unlocking them
- `launcher` (fix) Fixed switching, renaming, or moving notes losing text that couldnâ€™t be saved
- `launcher` (fix) Fixed the Markdown source not matching the saved note and rewriting it when switching back

**Profiles**

- `launcher` (fix) Fixed a crash when searching content if a Forge mod lists more than one author
- `launcher` (improvement) Improved the content filter to remember your choice, even after restarting the Launcher

**Skin Changer**

- `launcher` (fix) Fixed the page crashing when your device canâ€™t show the 3D preview, with a note on how to get it back

**Store**

- `launcher` (feature) Added the Lunar Client Store inside the Launcher, signed in with your account, with checkout finishing in your browser

### 2026-11-19 07:00 · v3.7.39 · launcher · 1 entries


**Windows**

- `launcher` (fix) Fixed the installer failing to download Lunar Client on new installs and reinstalls

### 2026-11-19 07:00 · v3.7.40 · launcher · 1 entries


**Performance**

- `launcher` (improvement) Improved Launcher performance, with faster startup, launches, downloads, and installs, and lower usage while idle

### 2026-11-21 06:00 · v2.23.21-2647 · game · 14 entries


**Chat**

- `1.8-family` (feature) Added a Send as Shortcodes option that sends emojis as text shortcodes
- `1.8-family` (feature) Added an emoji picker, opened from a button at either end of the chat input, with search, favorites and your most-used emojis
- `1.8-family` (improvement) Improved emoji suggestions to match anywhere in the name and show your most-used emojis first

**Cosmetics**

- `1.8-family` (fix) Fixed the Show Cloth Cloaks setting description saying the opposite of what it does

**Linux**

- `newer-only` (fix) Fixed borderless fullscreen opening on the wrong monitor on 1.7-1.12
- `1.8-family` (fix) Fixed the bottom of the game being cut off under the desktopâ€™s top bar

**Misc**

- `newer-only` (improvement) Improved the Coordinates and Minimap mods to show biome names in your game language on 1.13+
- `1.8-family` (improvement) Improved the main menu to show a loading screen while the interface starts, instead of a background that ignored input

**Performance**

- `1.8-family` (fix) Fixed the Texture Resolution option behaving differently without Sodium
- `1.8-family` (improvement) Improved FPS on newer supported versions

**Rewind**

- `1.8-family` (feature) Added automatic markers for key gameplay moments in recordings

**SkyBlock**

- `1.8-family` (feature) Added a Ruby Gemstone route

**Sticky Notes**

- `1.8-family` (feature) Added the Sticky Notes mod for quick notes and checklists that stay on screen until you remove them, with lots of customization options

**Third Party Mods**

- `newer-only` (fix) Fixed a crash on 26.3 when joining a world or server with mods like ViaFabricPlus

### 2026-11-23 07:00 · v3.8.0 · launcher · 48 entries


**Content**

- `launcher` (feature) Added a marker on Resource Packs and Shaders made for a different Minecraft version, so you know why one might not look right
- `launcher` (feature) Added showing which mods depend on each other, and which required mods are missing, on Fabric profiles
- `launcher` (fix) Fixed auto fix suggesting mod versions that still wonâ€™t load
- `launcher` (fix) Fixed the Launcher crashing instead of showing the incompatible mods screen when a modâ€™s name contains â€œwithâ€
- `launcher` (fix) Fixed updating a mod while its profile is launching or running breaking the game, the Launcher now asks you to close the game first
- `launcher` (improvement) Improved auto fix to fix crashes caused by a mod bundled inside another mod

**Home**

- `launcher` (feature) Added greetings based on the time of day, plus special ones for New Yearâ€™s Day, Minecraftâ€™s birthday, Spooky Season and Christmas

**Interface**

- `launcher` (fix) Fixed menus staying open when a window opens over them
- `launcher` (fix) Fixed the selection toolbar hiding behind the running instances bar
- `launcher` (improvement) Improved keyboard navigation with clear focus outlines

**Launching**

- `launcher` (fix) Fixed custom JVM arguments with quoted values containing spaces
- `launcher` (fix) Fixed joining online servers on Minecraft 1.6.4 and older
- `launcher` (fix) Fixed missing sounds and languages on Minecraft 1.7.2 and older
- `launcher` (fix) Fixed rate-limited downloads failing instead of waiting and retrying
- `launcher` (improvement) Improved Badlion launch errors with clearer sign-in and multiplayer instructions and a help link

**Linux**

- `launcher` (fix) Fixed the Launcher passing its own internal library paths to the game

**Mission Control**

- `launcher` (feature) Added a Hide IP Addresses option to show IPs while keeping the rest of your details hidden
- `launcher` (fix) Fixed compact log density in the console packing rows together
- `launcher` (improvement) Improved Sensitive Mode in the game console to hide every IP address

**Modpacks**

- `launcher` (feature) Added an â€œAdded by youâ€ badge for mods, Resource Packs and Shaders you add to a modpack profile, with a filter to show only the modpackâ€™s content or only yours
- `launcher` (feature) Added importing a modpack by pasting a link to it
- `launcher` (feature) Added opening .mrpack files straight into Lunar Client
- `launcher` (fix) Fixed CurseForge NeoForge modpacks running on Forge
- `launcher` (fix) Fixed modpack installs not keeping the version you picked
- `launcher` (fix) Fixed modpack links to regular mods (like Sodium) opening the install modpack dialog
- `launcher` (fix) Fixed some CurseForge modpacks importing without their config files
- `launcher` (fix) Fixed the Install Mods button being off-center when adding a modpackâ€™s mods to a profile
- `launcher` (fix) Fixed uninstalling a shared modpack not showing every affected profile

**Performance**

- `launcher` (improvement) Improved in-game responsiveness in some situations

**Profile Sync**

- `launcher` (fix) Fixed game options with non-English characters getting corrupted

**Profiles**

- `launcher` (feature) Added an option to download a new profileâ€™s game files as soon as you create it, for a faster first launch
- `launcher` (feature) Added desktop shortcuts that launch a profile and can join a server directly
- `launcher` (fix) Fixed Forge and NeoForge profiles with â€œIsolateâ€ unticked launching without their mods
- `launcher` (fix) Fixed Lunar profiles not being customizable before their first launch
- `launcher` (fix) Fixed Visualise on Screen not showing the resolution set on the profile
- `launcher` (fix) Fixed new Quilt profiles crashing on launch by using a years-old loader
- `launcher` (fix) Fixed the profile creator showing the wrong supported Minecraft versions for each loader
- `launcher` (improvement) Improved the loader version list to show the newest first

**Settings**

- `launcher` (fix) Fixed links changing sensitive Launcher settings without asking you first

**Skin Changer**

- `launcher` (fix) Fixed switching capes quickly freezing the cape list, showing â€œno capesâ€ or saving the wrong cape

**Social**

- `launcher` (fix) Fixed new group chats showing twice and notifying you that you added yourself

**Store**

- `launcher` (fix) Fixed Preview in Game not working

**Windows**

- `launcher` (fix) Fixed Windows blocking one of the Launcherâ€™s files, which made launches slower on some Windows 11 PCs
- `1.8.9` (fix) Fixed vanilla 1.8 and 1.8.1 opening at the wrong window size

**Worlds**

- `launcher` (fix) Fixed copying a world while a game is using it, which could produce a broken copy
- `launcher` (fix) Fixed the â€œopening worlds folderâ€ message showing when the folder couldnâ€™t be opened

**macOS**

- `launcher` (fix) Fixed Cmd+W not closing the window
- `launcher` (improvement) Improved the Intel version on Apple Silicon Macs to warn you and still run the game natively for much better performance

### 2026-11-24 06:00 · v2.23.22-2648 · game · 21 entries


**Cosmetics**

- `1.8-family` (feature) Added a Nametag tab to the Locker for changing your logo color, Lunar+ color and badge in one place, with a live preview
- `1.8-family` (feature) Added an option to hide locked and expired cosmetics in the Locker
- `1.8-family` (fix) Fixed cloaks glitching when flying at high speed
- `1.8-family` (improvement) Improved expired badges to show as locked, with the reason they expired

**Misc**

- `1.8-family` (fix) Fixed coins and sprays not updating after a purchase until you reconnected
- `newer-only` (fix) Fixed the game sometimes crashing while quitting on 26.2 and 26.3

**Notifications**

- `1.8-family` (feature) Added live progress to screenshot upload notifications
- `1.8-family` (feature) Added notification buttons to accept or decline friend requests, open chats, join hosted worlds, invite friends, restart a finished stopwatch, and re-enable emotes or sprays
- `1.8-family` (feature) Added notifications for group chat messages
- `1.8-family` (feature) Added â€œDonâ€™t show againâ€ to reminder notifications, and a Reminders section in General settings
- `1.8-family` (fix) Fixed friend request and chat message notifications not appearing
- `1.8-family` (fix) Fixed main menu notifications covering the exit button
- `1.8-family` (improvement) Improved in-game notifications with a new design, a close button and a countdown that pauses while you hover one

**Performance**

- `newer-only` (fix) Fixed hitboxes (F3+B) lowering FPS on older AMD graphics cards in 1.21.11
- `1.8-family` (improvement) Improved FPS and menu performance across many supported versions

**Rewind**

- `1.8-family` (fix) Fixed SkyBlock messages from a watched replay being sent in chat the next time you joined Hypixel
- `1.8-family` (fix) Fixed recordings sometimes failing to start, failing to save, or skipping part of the replay

**Security**

- `1.8-family` (fix) Fixed the recently disclosed Minecraft Resource Pack vulnerability

**Third Party Mods**

- `1.8-family` (feature) Added support for Fresh Animations with Lunarâ€™s cosmetics
- `newer-only` (fix) Fixed a startup crash on 1.21.1 with the Better OneBlock modpack and other modpacks that include RUOK

**WAILA**

- `1.8-family` (fix) Fixed pets, companions and other cosmetics looking much darker than they do in game

### 2026-11-24 07:00 · v3.8.1 · launcher · 8 entries


**Content**

- `launcher` (fix) Fixed switching a modâ€™s version saying an installed dependency is missing

**Launching**

- `launcher` (fix) Fixed a second vanilla Fabric profile failing to launch while another one is running
- `launcher` (fix) Fixed closing the game crash popup flashing a â€œfailed to launchâ€ popup
- `launcher` (fix) Fixed game crashes like running out of memory showing up as â€œincompatible Fabric modsâ€

**Modpacks**

- `launcher` (feature) Added importing your FTB App modpacks with their mods, Resource Packs and Shaders

**Notifications**

- `launcher` (fix) Fixed the taskbar and dock notification count staying on when the inbox is empty

**Profiles**

- `launcher` (fix) Fixed going back to a profileâ€™s page showing the last profile you had selected instead

**Servers**

- `launcher` (fix) Fixed server cards showing â€œ0 onlineâ€ when the player count isnâ€™t available, like when browsing as a guest

### 2026-11-25 06:00 · v2.23.23-2648 · game · 19 entries


**Chat**

- `1.8-family` (feature) Added popups for friend, party, guild, duel and teleport requests that you can accept or deny with one click
- `1.8-family` (feature) Added the ability to search for chat messages
- `1.8-family` (feature) Added the ability to use tabs to sort your chat
- `1.8-family` (improvement) Improved Unlimited Chat to keep about 8,000 messages instead of 1,000

**Cosmetics**

- `1.8-family` (fix) Fixed Armor Overlays not showing up when emoting
- `1.8-family` (fix) Fixed companions flickering when Turbo Block Entity Mode or Turbo Entity Mode was enabled, or while the Locker was open

**Gift Gauntlet**

- `other` (feature) Added a Gift Gauntlet button to the main menu showing your rank, progress toward the next Gauntlet Pass reward and the top gifters while a Gift Gauntlet is running

**Horse Stats**

- `1.8-family` (fix) Fixed Horse Stats showing nothing when the game is set to Dutch

**Misc**

- `newer-only` (fix) Fixed a crash on 26.3 when joining some servers with Resource Packs while Turbo Entities is enabled
- `1.8-family` (fix) Fixed the Graphics API resetting to Default when switching versions

**Performance**

- `1.8-family` (improvement) Improved FPS on macOS around players wearing cosmetics

**Third Party Mods**

- `1.8-family` (fix) Fixed a crash on startup when Elytra Physics is installed
- `1.8-family` (fix) Fixed a crash on the main menu with modpacks that add custom biomes, such as Prominence II
- `1.8-family` (fix) Fixed a crash when modded NPCs or companions that look like players came into view
- `1.8-family` (fix) Fixed a crash when viewing modded items named like armor pieces that canâ€™t be worn as armor
- `newer-only` (fix) Fixed a startup crash with CodeChickenLib and mods that depend on it on Forge 1.12.2
- `1.8-family` (fix) Fixed a startup crash with Mouse Tweaks and other mods on legacy Forge
- `1.8-family` (fix) Fixed the game crashing on startup with some Fabric mods whose key names contain a % sign
- `1.8-family` (fix) Fixed the game crashing on startup with some mods, such as TierTagger, Remove Reloading Screen with Sodium, and Paladinâ€™s Furniture with Iris

### 2026-11-25 07:00 · v3.8.2 · launcher · 40 entries


**Accounts**

- `launcher` (feature) Added a remove button to every account in Switch Account, not just the one youâ€™re signed in with
- `launcher` (feature) Added the ability to drag your accounts into the order you want in the Switch Account menu
- `launcher` (improvement) Improved the Switch Account menu to clearly mark accounts that need you to sign in again

**Launching**

- `launcher` (feature) Added --show-window to keep the Launcher open after --launch starts the game, and --dir to start the Launcher with a separate data folder
- `launcher` (feature) Added a short summary of your system and launch settings to the top of game logs, so support can help you faster
- `launcher` (fix) Fixed no crash screen showing when the game crashed after the Launcher updated or restarted while you were playing
- `launcher` (fix) Fixed the Version picker on Lunar versions not changing the version you launch after coming from a modpack
- `launcher` (improvement) Improved Lunar launches to show progress while downloading the gameâ€™s asset index

**Misc**

- `launcher` (fix) Fixed the Launcher doing nothing and blocking new launches, instead of showing an error and closing, when its profile database canâ€™t be opened
- `launcher` (fix) Fixed the Launcher showing English instead of your chosen language when opened offline

**Modpacks**

- `launcher` (feature) Added .packignore support to keep specific files out of every modpack export, and a Show in Folder button when an export finishes
- `launcher` (feature) Added the ability to choose a modpackâ€™s optional files before installing, with skipped files still downloaded so you can turn them on later from the mods page
- `launcher` (feature) Added the ability to import packwiz modpacks from a link, folder or zip, and export any profile as a packwiz pack
- `launcher` (feature) Added the ability to preview everything a modpack will install, including mods, Resource Packs and Shaders with their sizes, and search and filter the list
- `launcher` (fix) Fixed Update All swapping back mods you chose to keep during a modpack update
- `launcher` (fix) Fixed a modpackâ€™s description getting stuck loading when saving it while offline
- `launcher` (fix) Fixed pasting a modpack link that canâ€™t be loaded (removed file, unknown pack or no connection) doing nothing
- `launcher` (fix) Fixed the add-mods popup for modpack files closing by itself when you dropped a second pack after installing one
- `launcher` (improvement) Improved Modrinth modpack installs to no longer install server-only mods
- `launcher` (improvement) Improved modpack exports so you can set the packâ€™s name, version and summary, with your last choices remembered for each profile
- `launcher` (improvement) Improved modpacks with no optional files to install straight from the version list, with a View Contents button to see whatâ€™s inside first
- `launcher` (improvement) Improved the add-mods popup to stay open until its own mods are installed, and show an error with a button to try again if they canâ€™t be
- `launcher` (improvement) Improved the modpack update prompt to show the changelog of each version youâ€™ll get, for both Modrinth and CurseForge modpacks

**Profile Sync**

- `launcher` (fix) Fixed creative hotbar sync not saying which profile has the damaged hotbar file, and suggesting another source when the source was fine

**Profiles**

- `launcher` (feature) Added Repair Profile to the profile menu and Files settings, which fixes missing or damaged game files and shows a report, without touching your worlds, settings or own mods
- `launcher` (fix) Fixed profile settings failing to save without showing an error
- `launcher` (fix) Fixed search not finding profiles with accented names when the accent was typed with a different Unicode spelling
- `launcher` (fix) Fixed the Fix button missing for incompatible Fabric mods when your computer is set to a language other than English
- `launcher` (fix) Fixed uninstalling a Resource Pack or Shader deleting its disabled copy when the enabled file was already gone
- `launcher` (fix) Fixed unticking a category with Space in Import from .minecraft still importing it
- `launcher` (improvement) Improved renaming a profile to also rename its folder to match

**Screenshots**

- `launcher` (fix) Fixed Escape closing the editor and losing your text while typing a text annotation, instead of only cancelling the text

**Settings**

- `launcher` (fix) Fixed profile game resolution accepting 0 or negative sizes
- `launcher` (fix) Fixed the game resolution width jumping to the display size or back to the old value while typing
- `launcher` (fix) Fixed the shortcut reset message always saying the shortcut clashed with another one, even when its saved value was invalid

**Skin Changer**

- `launcher` (feature) Added the ability to drag your saved looks into the order you want or move them with the keyboard, with the order kept after restarting the Launcher

**Social**

- `launcher` (feature) Added a â€œnew messagesâ€ line in chats above the first message you havenâ€™t read yet
- `launcher` (fix) Fixed the chat window always showing English

**Store**

- `launcher` (fix) Fixed Launch & Preview in the Preview in Game popup not being reachable with the keyboard

**macOS**

- `launcher` (fix) Fixed games failing to launch for players with many modpacks installed

### 2026-11-26 06:00 · v2.23.24-2648 · game · 12 entries


**Chat**

- `newer-only` (fix) Fixed emojis in commands showing as a box in the chat bar on 1.21.9+

**Key Strokes**

- `1.8-family` (fix) Fixed the Apply To All buttons not copying settings to the other keys

**Misc**

- `1.8.9` (fix) Fixed a crash on 1.8.9 startup caused by reading microphone device names
- `1.8-family` (fix) Fixed a rare â€œattempted duplicate class definitionâ€ crash when joining a server, opening an inventory or loading chunks
- `1.8-family` (fix) Fixed the hosted world player list and online count sometimes not updating when a player joins
- `newer-only` (fix) Fixed the main menu panorama slowing down at low FPS on 1.16-1.21.1

**Performance**

- `1.8-family` (improvement) Improved FPS across many situations and supported versions

**Rewind**

- `1.8-family` (fix) Fixed replayed screens closing when pressing Escape in the Rewind Editor
- `newer-only` (fix) Fixed skipping through recordings from servers that use Polymer on Fabric 26.1+

**SkyBlock**

- `1.8-family` (fix) Fixed the Chronomatron solver sometimes showing the wrong pattern when the server lags

**Third Party Mods**

- `1.8-family` (fix) Fixed crashes on startup with some Fabric mods that load fine outside Lunar Client

**Waypoints**

- `1.8-family` (fix) Fixed the menu crashing when importing waypoint groups from invalid clipboard text or a cancelled file pick

### 2026-11-29 06:00 · v2.23.25-2648 · game · 10 entries


**Apollo**

- `newer-only` (fix) Fixed the Transfer Request prompt not appearing when a server tries to transfer you on 1.18 and newer

**Borderless Fullscreen**

- `1.8-family` (feature) Added a Compatibility Mode option on Windows for setups where the screen flickers when switching windows
- `newer-only` (fix) Fixed Borderless Fullscreen not applying when turned on or off while in fullscreen on 1.16 and newer
- `1.8-family` (improvement) Improved input latency when using Borderless Fullscreen on Windows

**Cosmetics**

- `1.8-family` (fix) Fixed the settings button in the Locker being shorter than the Equip and Unequip buttons next to it

**Gift Gauntlet**

- `other` (feature) Added your friendsâ€™ gift requests to the friends list during a Gift Gauntlet, so you can see what they want and gift it from the store

**HUD Mods**

- `1.8-family` (feature) Added a Square Connected HUD Corners option so rounded HUDs placed next to each other join into one panel

**Misc**

- `1.8-family` (feature) Added double-clicking the top of a movable window, such as the Waypoints menu, to reset its position and size

**Performance**

- `1.8-family` (improvement) Improved FPS across many situations and supported versions

**Third Party Mods**

- `1.8-family` (fix) Fixed Forge mods that use Scala not working

### 2026-12-01 06:00 · v2.23.26-2649 · game · 11 entries


**Apollo**

- `1.8.9` (fix) Fixed beams lowering FPS on 1.8.9 and 1.12.2
- `1.8-family` (fix) Fixed holograms appearing half a block too low on 1.7

**Cosmetics**

- `newer-only` (fix) Fixed a crash when holding an enchanted shield with a Shield cosmetic on 26.3 and 26.4

**Misc**

- `1.8-family` (fix) Fixed favorited colors being cut off and unclickable in the color picker for some mod settings
- `1.8-family` (fix) Fixed the holiday main menu themes, like Christmas snow and the Santa hat, not showing

**Performance**

- `1.8.9` (fix) Fixed Render Regions staying off on 1.8.9 even though it showed as on
- `1.8-family` (fix) Fixed a crash rendering chests, signs and other block entities with Turbo Block Entities on
- `1.8-family` (improvement) Improved FPS in more situations on newer supported versions
- `1.8-family` (improvement) Improved the Performance settings by merging the rendering and memory optimizations into one Turbo Boost toggle

**SkyBlock**

- `1.8-family` (fix) Fixed slayer features like the Blaze Slayer HUD not working for players whose username ends in â€œsâ€
- `1.8-family` (fix) Fixed the dungeon split timer sometimes not starting

### 2026-12-01 07:00 · v3.8.3 · launcher · 34 entries


**Accounts**

- `launcher` (fix) Fixed the account list not scrolling while reordering accounts

**Content**

- `launcher` (fix) Fixed auto fix setting the Fabric loader to a version that doesnâ€™t exist, leaving the profile unable to launch
- `launcher` (fix) Fixed importing Resource Packs or Shaders from another profile duplicating a pack already there
- `launcher` (fix) Fixed the dependency badge showing behind the toggle and settings buttons in narrow windows
- `launcher` (fix) Fixed the dependency list being cut off and not scrollable for mods that many other mods require
- `launcher` (fix) Fixed the import picker listing the profileâ€™s own folder as a source

**Home**

- `launcher` (improvement) Improved the greetings with space-themed lines and more holidays, like Valentineâ€™s Day and Halloween

**Interface**

- `launcher` (fix) Fixed icons in dialogs, menus and the top bar being draggable
- `launcher` (fix) Fixed text being selectable in Settings, Profile Settings and other dialogs

**Launching**

- `launcher` (fix) Fixed launches failing with a â€œresource busy or lockedâ€ error after an update ran out of disk space

**Modpacks**

- `launcher` (fix) Fixed CurseForge modpack zips with an uppercase .ZIP extension not being recognized when dropped
- `launcher` (fix) Fixed Modrinth packs with an uppercase or mixed-case .mrpack extension not importing
- `launcher` (fix) Fixed dropping several Modrinth packs at once only installing the first one
- `launcher` (fix) Fixed modpack config files losing to the shared copy on macOS when their names have accented characters
- `launcher` (fix) Fixed some CurseForge mods and modpack files failing to download when their names contain # or %

**Notes**

- `launcher` (fix) Fixed creating a note with an accented name failing when a note with the same name already existed
- `launcher` (fix) Fixed deleting a note after switching profiles closing the dialog without saying why the note stayed
- `launcher` (fix) Fixed notes search finding nothing when one of your notes folders couldnâ€™t be read
- `launcher` (fix) Fixed notes search not finding accented words typed a different way
- `launcher` (fix) Fixed renaming a note showing no sign it was saving
- `launcher` (fix) Fixed renaming or moving a note sometimes making Restore bring back another noteâ€™s text

**Profiles**

- `launcher` (feature) Added a Close Instance option to the Open Mission Control dropdown on a profileâ€™s page to close a running game
- `launcher` (fix) Fixed a failed profile clone leaving a half-copied modpack behind without an error
- `launcher` (fix) Fixed exporting a profile with an unreadable folder selected making an incomplete pack without a warning
- `launcher` (fix) Fixed profile names with emoji or accented characters hitting the 32 character limit early
- `launcher` (fix) Fixed the export window closing right after picking a format in profile settings
- `launcher` (fix) Fixed the loader version loading forever when versions canâ€™t be fetched, it now shows a Try Again button

**Servers**

- `launcher` (fix) Fixed saved server search missing accented names typed a different way

**Skin Changer**

- `launcher` (fix) Fixed Slim skins showing the Classic model after quickly reopening the Skin Changer

**Social**

- `launcher` (feature) Added an Open Chat button to friend message, added to chat and now playing notifications
- `launcher` (fix) Fixed right-click options on group members showing up behind the member list

**Worlds**

- `launcher` (feature) Added renaming and deleting worlds from a profileâ€™s Worlds tab, with deleted worlds going to the trash
- `launcher` (improvement) Improved the Worlds tab to sort worlds by when you last played them

**macOS**

- `launcher` (fix) Fixed random password prompts for updates in protected install folders, it now asks when you click the update

### 2026-12-02 06:00 · v2.23.27-2649 · game · 15 entries


**Apollo**

- `1.8-family` (fix) Fixed capes, head items, stuck arrows and cosmetics disappearing on 1.7.10 when a playerâ€™s right arm is hidden
- `newer-only` (fix) Fixed held items staying visible on 1.21.9+ when the arm holding them is hidden
- `newer-only` (fix) Fixed players flipped upside down staying upright on 1.21.9 and newer
- `newer-only` (fix) Fixed rainbow sheep not showing on 1.21.11 and newer

**Cosmetics**

- `1.8.9` (fix) Fixed Companions filling log files with errors and using up disk space on Forge 1.8.9 and 1.12.2
- `1.8-family` (fix) Fixed a duplicate tooltip on the player model when hovering equipped cosmetics in the Locker
- `1.8-family` (fix) Fixed hats growing when you equip a helmet with Scale Hat With Headwear off
- `newer-only` (fix) Fixed lighting on 3D hats and bodywear on 1.20.5+, which was wrong in the inventory and ignored head movement
- `1.8-family` (improvement) Improved compatibility so more cosmetics can be worn together
- `1.8-family` (improvement) Improved hats to fit over helmets and your skinâ€™s hat layer instead of clipping through them

**Gift Gauntlet**

- `other` (improvement) Improved the main menu podium to always show the top giftersâ€™ names instead of only on hover

**Misc**

- `1.8-family` (fix) Fixed missing game sounds and a gray main menu background for players on older Launcher versions

**Nick Hider**

- `newer-only` (fix) Fixed the game freezing every few seconds in server lobbies on 26.1 and newer

**Performance**

- `1.8-family` (improvement) Improved FPS and startup times across many supported versions

**SkyBlock**

- `1.8-family` (fix) Fixed the dungeon map and room detection on dungeon simulator servers

### 2026-12-03 06:00 · v2.23.28-2649 · game · 7 entries


**Cosmetics**

- `1.8-family` (fix) Fixed other playersâ€™ sprays showing as a missing texture when you donâ€™t own that spray

**Misc**

- `newer-only` (fix) Fixed a rare crash while rendering text on 26.1 and newer
- `1.8-family` (fix) Fixed freezes when joining a friend from a singleplayer world or when a mod conflict is reported at startup
- `newer-only` (fix) Fixed freezes with entity optimizations in singleplayer and when zooming in on 26.3
- `1.8-family` (fix) Fixed the game crashing on older CPUs while the home screen shows the snow, fireworks or cherry blossom theme

**Performance**

- `1.8-family` (improvement) Improved FPS and overall performance across many supported versions

**Third Party Mods**

- `newer-only` (fix) Fixed the game crashing when joining a world on 26.1.2 and 26.2 with Sodium 0.9.4

### 2026-12-03 07:00 · v3.8.4 · launcher · 33 entries


**Content**

- `launcher` (fix) Fixed dropping a mod, Resource Pack or Shader with the same name as an installed one replacing it

**Interface**

- `launcher` (fix) Fixed arrow keys not highlighting menu items that open a submenu

**Launching**

- `launcher` (feature) Added a Copy Details button to the launch error screen to share the error with support
- `launcher` (feature) Added the Minecraft version and mod loader as variables in pre-launch, wrapper and post-exit commands
- `launcher` (feature) Added variables like ${INST_DIR} and ${INST_MC_VERSION} to JVM Arguments, so one set works on every profile
- `launcher` (fix) Fixed Badlion versions failing to launch with â€œfailed to setup badlion processâ€ until you reinstalled
- `launcher` (fix) Fixed the game failing to start on Windows when your user folder has Korean, Chinese or Cyrillic letters

**Mission Control**

- `launcher` (feature) Added copying the logs youâ€™re viewing, or saving them as a zip to send to support
- `launcher` (feature) Added your crash reports and the Launcherâ€™s own log to the console
- `launcher` (fix) Fixed the content list jumping or showing a blank gap after switching tabs
- `launcher` (improvement) Improved shared logs to hide your account token, IP addresses and your computerâ€™s username

**Modpacks**

- `launcher` (fix) Fixed CurseForge packs with only local files getting stuck while installing
- `launcher` (fix) Fixed an uninstalled modpackâ€™s folder coming back after hovering its card right before uninstalling
- `launcher` (fix) Fixed the install dialog getting stuck with no error when installing a dropped modpack fails

**Profiles**

- `launcher` (feature) Added a Files tab to profiles to view and edit config files, logs and crash reports
- `launcher` (feature) Added an Options tab to profiles to change game settings and key binds without launching the game
- `launcher` (feature) Added importing MultiMC and Prism Launcher instance exports, bringing over your mods, settings and worlds
- `launcher` (fix) Fixed going back to a deleted profileâ€™s page showing another profileâ€™s mods and settings

**Screenshots**

- `launcher` (fix) Fixed favorite stars moving to a different screenshot with the same name
- `launcher` (fix) Fixed screenshot changes in one window not showing up in the other
- `launcher` (fix) Fixed screenshots replaced on disk getting deleted, renamed or overwritten by mistake

**Servers**

- `launcher` (feature) Added ping and online player counts to each profileâ€™s server list, with a button to refresh them

**Settings**

- `launcher` (feature) Added Network settings to use a proxy, limit download speed and tune downloads
- `launcher` (feature) Added a field to type an exact Allocated Memory value in MB, with a warning when itâ€™s out of range
- `launcher` (feature) Added keyboard controls to the Allocated Memory slider, arrow keys move a step and Page Up/Down move 1 GB
- `launcher` (feature) Added the ability to pause and resume installs
- `launcher` (fix) Fixed the Settings sidebar footer getting cut off at the bottom of the window
- `launcher` (improvement) Improved the Allocated Memory slider to snap to even steps, with marks at every GB

**Social**

- `launcher` (feature) Added Tic Tac Toe to chat to challenge friends in DMs or group chats and take your turn whenever you like

**Store**

- `launcher` (fix) Fixed gifts missing from your Launcher inbox after you received them
- `launcher` (fix) Fixed store links, like Gift Gauntlet, opening in your browser instead of the Launcherâ€™s Store
- `launcher` (fix) Fixed the list of friendsâ€™ gift requests not scrolling

**Worlds**

- `launcher` (fix) Fixed worlds disappearing from the Worlds tab when their icon file canâ€™t be read

### 2026-12-05 06:00 · v2.23.29-2649 · game · 14 entries


**Armor Status**

- `1.8-family` (feature) Added an optional warning, sound and message for when your armor is about to break

**Gift Gauntlet**

- `other` (fix) Fixed the Gift Gauntlet podium showing in the Locker

**Locator Bar**

- `1.8-family` (improvement) Improved Show XP Bar to also show the horse jump bar

**Misc**

- `1.8-family` (fix) Fixed the Lunar Support button sending you back to the main menu or game instead of the screen you were on

**Performance**

- `1.8-family` (improvement) Improved FPS and rendering performance across many supported versions

**Radio**

- `1.8-family` (fix) Fixed vanilla main menu music playing over the Lunar radio
- `1.8-family` (improvement) Improved the main menu music player to keep playing when you go into other menus

**Rewind**

- `1.8-family` (fix) Fixed Rewind sometimes missing from the main menu after launching
- `newer-only` (fix) Fixed the Rewind preview looking pixelated when resized on 1.21.5 and newer

**SkyBlock**

- `1.8-family` (fix) Fixed Burrow Sharing not sending coordinates when you dig out a Diana mob with third party mods
- `1.8-family` (improvement) Improved mod search to show Sphinx Helper when you search for Diana

**Third Party Mods**

- `newer-only` (fix) Fixed Fabric 1.21.11 failing to launch with the Mod Menu 17.1 beta installed
- `newer-only` (fix) Fixed being disconnected when joining a server with some Fabric mods on 1.20.5 and newer

**Toggle Sneak**

- `1.8-family` (feature) Added the option to use a separate keybind for fly boost

### 2026-12-05 07:00 · v3.8.5 · launcher · 11 entries


**Content**

- `launcher` (fix) Fixed turning a mod off while it updates leaving two copies of it
- `launcher` (fix) Fixed unzipped Resource Packs breaking or getting unselected when the Launcher zips them

**Explore**

- `launcher` (fix) Fixed mod and modpack descriptions showing tables, links and badges as plain text or oversized images

**Launching**

- `launcher` (feature) Added Join on Launch to open a server or singleplayer world as soon as a profile starts
- `launcher` (feature) Added Minimum Memory and Game Arguments settings, for all profiles or a single profile
- `launcher` (feature) Added a Start Maximized option to Game Resolution
- `launcher` (feature) Added an Account setting to always play a profile on one of your signed-in accounts
- `launcher` (feature) Added settings to quit Lunar Client or bring it back to the front when your game closes

**Linux**

- `launcher` (feature) Added Launch Options for GameMode, MangoHud, the discrete graphics card, and system GLFW and OpenAL

**Speedrunning**

- `launcher` (feature) Added Draftout leaderboards, matches, runner profiles and match replays to the Speedrunning tab
- `launcher` (feature) Added a Speedrunning tab to install and play Draftout in one click

### 2026-12-07 06:00 · v2.23.30-31-2650 · game · 24 entries


**Cosmetics**

- `1.8-family` (feature) Added Scale Over Skin Layer settings for each hat and all hats, so your skinâ€™s second layer stops poking through
- `1.8-family` (feature) Added a Scale With Helmet setting to each hat in the Locker
- `1.8-family` (fix) Fixed bandannas, Blushi Ice Crown, Krtzyy Face Beanie, Sand Bucket Hat and Sand Castle Hat clipping into your hat layer
- `1.8-family` (fix) Fixed glasses and hat brims hiding parts of your skinâ€™s second layer they donâ€™t cover
- `1.8-family` (fix) Fixed hats leaving gaps in your skinâ€™s second layer
- `1.8-family` (fix) Fixed necklaces floating off the chest while wearing an elytra
- `1.8-family` (fix) Fixed the Locker preview showing skin details that are hidden under hats in-game
- `1.8-family` (improvement) Improved how hats fit over helmets, so hats like bunny ears no longer grow when you wear one

**Misc**

- `1.8-family` (fix) Fixed the game freezing briefly when switching tabs in the mod menu or closing it
- `1.8-family` (improvement) Improved Hypixel Autotip so it no longer gets blocked for spam

**Performance**

- `1.8-family` (improvement) Improved game launch times across all supported versions

**Rewind**

- `1.8-family` (fix) Fixed a crash in the Rewind editor that could happen after closing a replay

**SkyBlock**

- `1.8-family` (feature) Added a Compact Stash Messages option to shorten Hypixelâ€™s stash reminder to one chat line
- `1.8-family` (feature) Added an Unopened Chests HUD for SkyBlock dungeons
- `1.8-family` (feature) Added an alert option to the Invincibility HUD
- `1.8-family` (feature) Added an option to hide the settings buttons on the Spirit Leap Overlay
- `1.8-family` (feature) Added an option to hide the text in the Tick Timer HUD
- `1.8-family` (feature) Added diagonal wheel and quadrant layouts to the Spirit Leap Overlay
- `1.8-family` (feature) Added keybinds to leap to each class from the Spirit Leap Overlay
- `1.8-family` (feature) Added options to reorder classes, change class colors and scale the Spirit Leap Overlay
- `1.8-family` (improvement) Improved Garden features to support Copper being renamed to Brass
- `1.8-family` (improvement) Improved island detection to support Golemforge, the renamed Gold Mine
- `1.8-family` (improvement) Improved the Secret Bat Helper by replacing its outline with a glow effect

**Third Party Mods**

- `newer-only` (fix) Fixed a crash when rendering entities with Sodium on 1.21.10, 1.21.11 and 26.1

### 2026-12-07 07:00 · v3.8.6 · launcher · 32 entries


**Content**

- `launcher` (feature) Added the installed version, new version and changelog to Switch Version for mods, Resource Packs and Shaders
- `launcher` (fix) Fixed uninstalling a mod deleting a different version that replaced it while the confirmation was open

**Explore**

- `launcher` (feature) Added Send to Friend to share mods, modpacks, Resource Packs, Shaders and data packs in chat
- `launcher` (fix) Fixed Create accepting a blank name or losing your draft when saving fails
- `launcher` (fix) Fixed Create offering game versions and loaders the project canâ€™t run on
- `launcher` (fix) Fixed Install losing your optional dependency picks when toggling incompatible versions
- `launcher` (fix) Fixed Install offering Create for mods with no supported loader
- `launcher` (fix) Fixed Install showing â€œNo compatible profilesâ€ when your search just had no matches
- `launcher` (fix) Fixed Install showing â€œNo compatible versions foundâ€ instead of offering another profile
- `launcher` (fix) Fixed Install showing â€œNo compatible versionsâ€ when the version list failed to load
- `launcher` (fix) Fixed View on CurseForge opening a broken page for Shaders

**Interface**

- `launcher` (feature) Added a banner that tells you when Lunar Client, Minecraft or mod download services are having problems
- `launcher` (fix) Fixed arrow keys skipping options in right-click menus
- `launcher` (fix) Fixed focus getting lost after closing a dialog or right-click menu
- `launcher` (fix) Fixed some dialogs missing titles for screen readers and having buttons that Tab skipped

**Launching**

- `launcher` (feature) Added a warning before launching with more memory than your computer has free, which can cause freezes or crashes
- `launcher` (improvement) Improved CurseForge modpacks to use their recommended memory when installed, unless youâ€™ve set your own

**Mission Control**

- `launcher` (feature) Added the Hypixel Wiki while you play on Hypixel, with a setting to always or never show it
- `launcher` (fix) Fixed Sensitive Mode in the console showing your access token or username in some log lines

**Modpacks**

- `launcher` (feature) Added a Use Lunar Modpack option to custom Fabric profiles to add and update Lunarâ€™s recommended performance mods
- `launcher` (fix) Fixed imported Lunar packs turning on Lunar features for modpacks that canâ€™t run them
- `launcher` (fix) Fixed modpack author names not opening the authorâ€™s page when the modpack is in a group

**Performance**

- `launcher` (improvement) Improved loading times for Explore pages and modpack profiles

**Profiles**

- `launcher` (fix) Fixed an uninstalled profile coming back and blocking its name if removed while its Resource Packs were loading
- `launcher` (fix) Fixed an uninstalled profile still showing in storage settings
- `launcher` (fix) Fixed disabled Resource Packs from the FTB App missing from the import list but copied anyway
- `launcher` (fix) Fixed importing a moved FTB App profile or one with an unsupported loader making a broken profile
- `launcher` (fix) Fixed the FTB App import showing no profiles when its custom instance folder setting is broken

**Screenshots**

- `launcher` (fix) Fixed the screenshot right-click menuâ€™s header overlapping the Select option

**Servers**

- `launcher` (feature) Added a Video tab to server pages that plays the serverâ€™s trailer when it has one

**Social**

- `launcher` (feature) Added cards for Modrinth, CurseForge and server links in chat to view, install or join from the message
- `launcher` (fix) Fixed nothing happening when you open or paste a modpack link the Launcher canâ€™t install

### 2026-12-08 06:00 · v2.23.32-2650 · game · 8 entries


**Misc**

- `1.8-family` (fix) Fixed the game crashing on launch when your Lunar or profile folder path contains an exclamation mark

**Performance**

- `1.8-family` (improvement) Improved FPS and rendering performance on newer versions

**Third Party Mods**

- `newer-only` (fix) Fixed Turbo Block Entities and Turbo Entities becoming invisible with Iris on 1.17.1 to 1.21.5
- `newer-only` (fix) Fixed a crash when using FancyToasts on 26.2 and newer
- `1.8.9` (fix) Fixed a crash when using Patcherâ€™s extended chat history on 1.8
- `newer-only` (fix) Fixed a crash with MoreCulling on 1.18.2
- `newer-only` (fix) Fixed a crash with tier tagger mods like Tiers when a playerâ€™s name tag is hidden on 1.21.2 and newer
- `1.8-family` (fix) Fixed crashes with mods that change the tab list, chat bar or weather rendering

### 2026-12-09 06:00 · v2.23.33-2650 · game · 15 entries


**Cosmetics**

- `1.8-family` (feature) Added a None option to Lunar+ Color to hide the plus on your nametag, from the Locker or the Launcher

**Misc**

- `1.8-family` (fix) Fixed Escape closing the whole menu while a dropdown or icon picker was open
- `1.8-family` (fix) Fixed some main menu buttons activating on right click
- `1.8-family` (fix) Fixed the main menu ignoring Limit Unfocused FPS while the game is in the background

**Performance**

- `1.8-family` (improvement) Improved FPS and rendering performance across many supported versions

**Rewind**

- `newer-only` (fix) Fixed a crash when leaving a replay on 26.3
- `1.8-family` (fix) Fixed recordings sometimes showing a black screen on some servers

**SkyBlock**

- `1.8-family` (feature) Added the Profit Tracker for coins and drops you earn, with custom trackers, a HUD, session History and Lifetime stats

**Third Party Mods**

- `1.8-family` (fix) Fixed a crash when opening REI or JEI recipes during Hypixel SkyBlock experiments
- `1.8-family` (fix) Fixed a crash with Box Client when rendering armor
- `newer-only` (fix) Fixed a crash with Entity Texture Features on 1.18.2
- `newer-only` (fix) Fixed a crash with OptiFine on 1.17.1 to 1.20.6 when a Resource Pack uses custom entity textures
- `newer-only` (fix) Fixed a crash with Shiny Pots when some modsâ€™ enchanted items are in your inventory on 1.21.5 to 1.21.11
- `newer-only` (fix) Fixed a crash with Sulkan on 26.2 and newer
- `newer-only` (fix) Fixed a crash with newer ReplayMod versions on 1.16.5

### 2026-12-11 06:00 · v2.23.34-35-2650 · game · 11 entries


**Apollo**

- `1.8-family` (feature) Added support for servers to show custom item durability in Armor Status, the durability bar and tooltips

**Media Player**

- `1.8-family` (fix) Fixed the Media Player not working on Windows PCs with Smart App Control turned on

**Misc**

- `1.8-family` (feature) Added an Analytics toggle under Settings > General > Privacy to opt out of analytics and usage data
- `1.8-family` (feature) Added support for the Launcherâ€™s --world option to start your game straight in a singleplayer world
- `1.8-family` (fix) Fixed the Cycle Mod Profiles keybind resetting after changing it in a world and closing the game
- `1.8-family` (improvement) Improved the high mouse polling rate warning to only show on versions it affects

**Performance**

- `1.8-family` (improvement) Improved performance on servers that use Apollo

**Rewind**

- `1.8-family` (feature) Added opening your recordings in Quick View, or starting a project from them, from the Launcher

**SkyBlock**

- `1.8-family` (improvement) Improved profile sharing to include SkyBlock Inventory Buttons

**Tooltip Previews**

- `1.8-family` (feature) Added Tooltip Previews to show shulker box, ender chest, map and container contents in item tooltips
- `1.8-family` (feature) Added options to add the preview to the tooltip instead of replacing it, and to make it compact

### 2026-12-11 07:00 · v3.8.7 · launcher · 84 entries


**Content**

- `launcher` (feature) Added a Schematics filter to the Content tab that lists your schematics and opens your build modâ€™s folder
- `launcher` (fix) Fixed Mission Control keeping an Uninstall prompt open after switching profiles
- `launcher` (fix) Fixed Select All on Data Packs picking packs inside collapsed worlds
- `launcher` (fix) Fixed Shift-click ranges dropping packs you had already selected
- `launcher` (fix) Fixed Uninstall Selected still acting after Escape cleared the selection
- `launcher` (fix) Fixed Uninstall and Remove Unused Copies hiding why a file couldnâ€™t be removed
- `launcher` (fix) Fixed Update all overwriting or duplicating a pack that changed on disk after you confirmed
- `launcher` (fix) Fixed installing a mod not adding a required dependency you had turned off
- `launcher` (fix) Fixed installing a mod showing success when a required dependency has no compatible version
- `launcher` (fix) Fixed updating a pack with Compress Pack Folders on overwriting a folder pack with the same name

**Cosmetics**

- `launcher` (feature) Added a None option to Lunar+ Color in Edit nametag to hide your plus while keeping Lunar+

**Downloads**

- `launcher` (fix) Fixed finished downloads for a removed profile looking clickable but doing nothing
- `launcher` (fix) Fixed finished modpack downloads opening a newer install of the same pack
- `launcher` (fix) Fixed game files downloads showing the version the profile had when queued
- `launcher` (fix) Fixed opening a finished data pack download highlighting the same pack in another world
- `launcher` (fix) Fixed opening a finished download doing nothing or showing no message when it was hidden or removed
- `launcher` (fix) Fixed paused installs counting as installing and finish times not updating
- `launcher` (improvement) Improved Downloads to show the world a data pack went into

**Explore**

- `launcher` (fix) Fixed Enter on Uninstall closing the menu without asking to confirm
- `launcher` (fix) Fixed Explore forgetting expanded filters and a creatorâ€™s content type when you go Back
- `launcher` (fix) Fixed Explore offering Jump back in for a profile you uninstalled
- `launcher` (fix) Fixed Install on mod, Resource Pack and Shader pages staying clickable while queued or installing
- `launcher` (fix) Fixed modpack Install buttons showing no progress while the pack installs
- `launcher` (improvement) Improved keyboard and screen reader access to Explore authors, result buttons and project tabs

**Interface**

- `launcher` (fix) Fixed Escape after a shortcut warning, or a notificationâ€™s close button, closing Settings
- `launcher` (fix) Fixed Game Options re-arming a clicked key bind instead of setting Mouse 1, and search missing mouse binds
- `launcher` (fix) Fixed Mission Control reopening or closing your Profile Settings on its own
- `launcher` (fix) Fixed a missing keyboard focus highlight on New Profile, profile cards and featured image controls
- `launcher` (fix) Fixed broken images showing instead of player heads, mod icons and banners when youâ€™re offline
- `launcher` (fix) Fixed mouse back and forward buttons skipping two pages, or navigating while binding them
- `launcher` (fix) Fixed profile content dropdowns not animating their arrow like other dropdowns
- `launcher` (fix) Fixed screen readers not announcing Settings, Select a Preset and Mission Control confirmations
- `launcher` (fix) Fixed shortcuts, the app menu and tray opening Settings, New Profile or Station Selector behind another window
- `launcher` (fix) Fixed the Search shortcut stopping after choosing Profile Settings with no profile selected
- `launcher` (fix) Fixed tooltips staying on screen and overlapping the Launcher after scrolling a list

**Launching**

- `launcher` (feature) Added a Graphics Card setting on Windows to launch on your high performance or power saving GPU
- `launcher` (feature) Added a Process Priority setting to choose how much CPU time the game gets, for all profiles or one
- `launcher` (feature) Added a warning that stops you launching with a mod version known to break your game, with the option to remove it
- `launcher` (improvement) Improved the launch error for an unsupported version, which no longer offers to upload crash logs

**Mission Control**

- `launcher` (feature) Added a Close Mission Control When the Game Closes setting
- `launcher` (fix) Fixed the Crash Reports list using a different scrollbar from the rest of Mission Control
- `launcher` (fix) Fixed the Launch button in Mission Control starting a different profile after its game closed
- `launcher` (improvement) Improved Mission Control to stay open after its game closes, showing that gameâ€™s logs

**Modpacks**

- `launcher` (fix) Fixed Escape not canceling a profile group reorder
- `launcher` (fix) Fixed a failed modpack import leaving an empty profile behind
- `launcher` (fix) Fixed canceling New Group from a selection clearing your selected profiles
- `launcher` (fix) Fixed group changes failing silently when your settings couldnâ€™t be saved
- `launcher` (fix) Fixed importing an older modpack file installing the packâ€™s newest version instead
- `launcher` (fix) Fixed the update dialog saying removed mods stay removed after choosing to reinstall them
- `launcher` (improvement) Improved telling apart profile groups and profiles that share a name

**Profile Sharing**

- `launcher` (feature) Added Profile Sharing to share your profiles with friends from a new Share tab
- `launcher` (feature) Added invite links, owner and collaborator roles, and version history with restore for shared profiles
- `launcher` (feature) Added updates for shared profiles that let members choose whether to keep their own mods and configs

**Profiles**

- `launcher` (feature) Added play time and last played to Profiles, with sorting for both
- `launcher` (fix) Fixed Move files back replacing files with the same name without asking, including worlds that only differ in case
- `launcher` (fix) Fixed Profile Settings edits going to the wrong profile, being overwritten or re-enabling a cleared memory override
- `launcher` (fix) Fixed Reset directory asking to move files when your custom folder only had empty folders
- `launcher` (fix) Fixed changing a profileâ€™s game directory deleting a file named test in the new folder
- `launcher` (fix) Fixed game directory moves failing with â€œfiles in useâ€ when the folder was nested or a file clashed with a folder
- `launcher` (fix) Fixed long play times cutting off profile names on Profiles cards
- `launcher` (fix) Fixed server import copying a different number of servers than shown when the source changed
- `launcher` (fix) Fixed the new version dot getting cut off in Profile Settings
- `launcher` (fix) Fixed world, server and data pack imports listing a profile that shares the same folder
- `launcher` (improvement) Improved play times and launch counts with thousands separators

**Servers**

- `launcher` (fix) Fixed Import from profile adding a server that only differed by its default port
- `launcher` (fix) Fixed Save spinning forever on the first Edit server after Import from profile
- `launcher` (fix) Fixed Servers showing an empty list, a link warning or a duplicate when a profileâ€™s server list couldnâ€™t be read
- `launcher` (fix) Fixed removing and reordering servers failing without telling you why
- `launcher` (fix) Fixed the Play with a different profile menu on servers closing when you hover it
- `launcher` (improvement) Improved Servers with address checks, keyboard reordering and the address in the Remove Server prompt

**Settings**

- `launcher` (fix) Fixed Reset All showing a notification for every setting
- `launcher` (fix) Fixed an unreadable settings file being replaced without telling you or keeping a copy
- `launcher` (fix) Fixed settings changes failing silently when your settings folder is read-only
- `launcher` (fix) Fixed the screen flashing when you turn animations on
- `launcher` (improvement) Improved the Launcher to reopen its windows where they were after updating, without stealing focus from your game

**Sign-In**

- `launcher` (fix) Fixed a sign-in error after choosing your Minecraft name on a new account
- `launcher` (fix) Fixed a sign-in error when signing in again with the Enter a username prompt open
- `launcher` (fix) Fixed sign-in waiting 5 minutes after you close the Enter a username prompt
- `launcher` (fix) Fixed the Enter a username prompt not appearing the first time you sign in
- `launcher` (fix) Fixed the Enter a username prompt rejecting every name after an empty one
- `launcher` (improvement) Improved the Enter a username prompt to show which names are allowed
- `launcher` (improvement) Improved the sign-in error to tell you when Microsoft is blocking or rate limiting your network, and what to try

**Social**

- `launcher` (fix) Fixed offline friends sometimes showing as last seen â€œin a few secondsâ€
- `launcher` (fix) Fixed the gift requests window staying open over the Store after picking a gift

### 2026-12-12 06:00 · v2.23.36-2650 · game · 7 entries


**26.4**

- `newer-only` (feature) Added support for playing Minecraft 26.4 on Lunar Client

**Performance**

- `1.8-family` (improvement) Improved FPS and reduced CPU use across many supported versions

**Rewind**

- `1.8-family` (fix) Fixed a damaged or incomplete recording showing no error when added to the editor timeline
- `1.8-family` (fix) Fixed an error when a render action ran right after the replay closed
- `1.8-family` (fix) Fixed exporting a project failing when two of its media files have the same name

**Third Party Mods**

- `newer-only` (fix) Fixed a crash on 26.3 with Sodium 0.9.4 when Water Source Outline is on and water is in view

**Vulkan**

- `1.8-family` (fix) Fixed micro-stutters when VSync is on

### 2026-12-13 06:00 · v2.23.37-2650 · game · 1 entries


**Advent Calendar**

- `1.8-family` (feature) Added an Advent Calendar button to the home screen

### 2026-12-14 06:00 · v2.23.38-2651 · game · 4 entries


**Advent Calendar**

- `1.8-family` (fix) Fixed the main menu showing the Advent Calendar alongside another promotion

**Rewind**

- `1.8-family` (fix) Fixed an error when saving a project just as the replay closed

**Tooltip Previews**

- `1.8-family` (fix) Fixed Ender Chest previews showing outdated contents after quitting the game with an Ender Chest open

**Vulkan**

- `1.8-family` (fix) Fixed a stutter when opening or closing chat and other menus in a world on Vulkan

### 2026-12-14 06:00 · v2.23.39-2651 · game · 3 entries


**26.4.1**

- `newer-only` (feature) Added support for playing Minecraft 26.4.1 Release Candidate 2 on Lunar Client

**Advent Calendar**

- `1.8-family` (feature) Added an Advent Calendar button next to your coins on the vanilla title screen

**Emotes**

- `1.8-family` (fix) Fixed releasing the emote or spray wheel key sometimes not using the hovered emote or spray

### 2026-12-14 07:00 · v3.8.8 · launcher · 26 entries


**Content**

- `launcher` (feature) Added Pin Version, update filters, a reviewable Update All and Automatic Updates to control your mod updates
- `launcher` (fix) Fixed installing mods, modpacks and data packs picking a beta or alpha version by default

**Explore**

- `launcher` (fix) Fixed Explore showing the wrong siteâ€™s filters after opening a link or switching between CurseForge and Modrinth
- `launcher` (improvement) Improved breadcrumbs to show the project or creator youâ€™re viewing and its open tab

**Home**

- `launcher` (feature) Added support for several alerts at the top of the Launcher, shown one after another
- `launcher` (fix) Fixed Latest News posts on the Launchpad spreading apart with large gaps on tall Launcher windows

**Interface**

- `launcher` (improvement) Improved animations so dialogs, menus, tooltips, buttons and loading spinners feel faster and more responsive
- `launcher` (improvement) Improved the Launcher and Mission Control sidebars to sit closer to the window edges

**Launching**

- `launcher` (feature) Added a --world command-line option that starts your game straight in one of your singleplayer worlds
- `launcher` (feature) Added a warning when quitting the Launcher would close your game, stop a launch or stop downloads
- `launcher` (fix) Fixed damaged mods being removed at launch without telling you which ones
- `launcher` (fix) Fixed launches loading forever when the connection stalls partway through
- `launcher` (fix) Fixed the Launch Game button taking a moment to react after clicking it
- `launcher` (fix) Fixed the incompatible mods prompt showing an empty list when mods crashed the game

**Mission Control**

- `launcher` (fix) Fixed Mission Control windows showing each otherâ€™s maximize button state

**Modpacks**

- `launcher` (feature) Added Update from File to update a modpack you were sent by picking its newer file
- `launcher` (fix) Fixed importing profiles and modpacks larger than 2 GB failing as damaged
- `launcher` (fix) Fixed the Launcher going offline and canceling installs when downloading large modpacks on a slow connection

**Profile Sharing**

- `launcher` (fix) Fixed shared profile updates deleting a mod you chose to keep

**Profiles**

- `launcher` (feature) Added favorite profiles, so the profiles you favorite always show first on the Versions page
- `launcher` (fix) Fixed the game directory tooltip on a profile pointing at a gear button that isnâ€™t there
- `launcher` (fix) Fixed the selected loaderâ€™s checkmark in Profile Settings sitting off-center on some loaders

**Servers**

- `launcher` (fix) Fixed Servers briefly showing the wrong servers the first time you open it

**Sign-In**

- `launcher` (fix) Fixed expired Microsoft sign-ins showing Unexpected Error instead of asking you to sign in again

**Skin Changer**

- `launcher` (fix) Fixed capes from your previous account showing after switching accounts

**Social**

- `launcher` (feature) Added Connect Four to play with friends in chat, from the new games menu in the message bar

### 2026-12-15 06:00 · v2.23.40-2651 · game · 11 entries


**Hitbox**

- `newer-only` (fix) Fixed hitboxes not showing at all on 1.21.5 to 1.21.8

**Hosted Worlds**

- `other` (fix) Fixed leaving a hosted world not stopping hosting when its settings couldnâ€™t be saved

**Misc**

- `1.8-family` (fix) Fixed a crash when loading a world with a bundled Resource Pack while GPU usage was tracked

**Performance**

- `1.8-family` (improvement) Improved FPS and menu performance across many supported versions

**Rewind**

- `1.8-family` (fix) Fixed the game freezing at 0% when rendering a video
- `1.8-family` (fix) Fixed the game freezing for 30 seconds when a video finishes rendering on Vulkan

**Third Party Mods**

- `1.8-family` (fix) Fixed an error with mods that use Luminance
- `1.8.9` (fix) Fixed animated block and item fragments freezing with OptiFine Smart Animations on 1.8.9
- `1.8.9` (fix) Fixed animated inventory slot textures freezing with OptiFine Smart Animations on 1.8.9
- `1.8.9` (fix) Fixed animated portal and inside-block overlays freezing with OptiFine Smart Animations on 1.8.9

**Waypoints**

- `1.8-family` (fix) Fixed an error when opening Add Waypoint while still loading into a world

### 2026-12-16 06:00 · v2.23.41-2651 · game · 14 entries


**Cosmetics**

- `1.8-family` (fix) Fixed companions appearing behind walls or under the floor
- `1.8-family` (fix) Fixed companions getting stuck walking back and forth on the edges of slabs and stairs
- `1.8-family` (fix) Fixed companions no longer following you after resting on deep water
- `1.8-family` (fix) Fixed companions pushing against trapdoors, open doors and ladders instead of finding a way around
- `1.8-family` (fix) Fixed companions swinging left and right on the water while youâ€™re underwater
- `1.8-family` (fix) Fixed companions walking back to their old spot after you teleport far away

**Inventory**

- `1.8-family` (fix) Fixed inventory and hotbar item icons sometimes disappearing until you pressed F3+T

**Radio**

- `1.8-family` (feature) Added a skip button to the main menu music player to jump to the next song

**Rewind**

- `1.8-family` (fix) Fixed an error in Create Project and Rename when the name was reset or typed as null
- `1.8-family` (fix) Fixed exports starting without a working video encoder instead of showing an error

**SkyBlock**

- `1.8-family` (fix) Fixed Diana Mob HUD failing to find mobs hit by an Extremely Real Shuriken
- `1.8-family` (fix) Fixed Temporary Chat Waypoints not appearing for all waypoint messages

**Third Party Mods**

- `newer-only` (fix) Fixed chests disappearing with Iris Shaders and Turbo Block Entities on 26.3
- `newer-only` (fix) Fixed the Flashback button missing from the main menu on 26.4

### 2026-12-17 07:00 · v3.8.9 · launcher · 89 entries


**Content**

- `launcher` (fix) Fixed Automatic Updates installing a mod update in a shared profile without a mod it needs that you removed
- `launcher` (fix) Fixed Resource Packs, Shaders and data packs larger than 2 GB missing from their lists
- `launcher` (fix) Fixed Update All installing mod updates that stop your other mods from loading
- `launcher` (fix) Fixed a mod added to one profile not showing up when another profile changed at the same time
- `launcher` (fix) Fixed clicking an authorâ€™s picture in a content list opening their page twice
- `launcher` (fix) Fixed data packs recreating a world folder that was moved or deleted
- `launcher` (fix) Fixed the Install window saying mod instead of Resource Pack or Shader when no profile fits
- `launcher` (improvement) Improved content badges and the Origin filter for keyboard and screen reader users

**Downloads**

- `launcher` (fix) Fixed mod downloads hanging after a dropped connection

**Explore**

- `launcher` (feature) Added an Iâ€™m Feeling Lucky button that opens a random project matching your search and filters
- `launcher` (fix) Fixed installing a data pack from Explore sometimes skipping the world picker

**Home**

- `launcher` (improvement) Improved the online players dot to match the rest of the Launcher

**Interface**

- `launcher` (fix) Fixed Quick Play pages sliding and fading in on the Launchpad with Animations turned off
- `launcher` (fix) Fixed long page names breaking mid-word in the ... menu at the top of the Launcher
- `launcher` (fix) Fixed screen readers not naming sidebar pages or announcing the current one
- `launcher` (fix) Fixed the ... in the top bar path not opening its hidden pages from the keyboard
- `launcher` (fix) Fixed the Versions sidebar slideshow changing slides while you hover or tab into it
- `launcher` (fix) Fixed the keyboard and shortcuts reaching the Launcher behind the first-run privacy prompt
- `launcher` (fix) Fixed the keyboard focus outline on the page path at the top of the Launcher being cut off

**Launching**

- `launcher` (fix) Fixed Auto Fixâ€™s mod replacement being undone by the next base modpack update, bringing the error back
- `launcher` (fix) Fixed Fabric Auto Fix looping on some mod sets
- `launcher` (fix) Fixed mods built for a different Minecraft version crashing the game instead of being flagged before launch
- `launcher` (fix) Fixed the Launch Game button turning green again while offline after switching pages
- `launcher` (fix) Fixed the game not starting when your JVM arguments include options from old Minecraft or Forge guides
- `launcher` (improvement) Improved Allow Launching a Profile More Than Once so profiles sharing a game directory can run together

**Misc**

- `launcher` (fix) Fixed the system tray menu staying in English after changing the Launcher language on Linux and macOS
- `launcher` (improvement) Improved the Launcher to restart after an unexpected error while running in the background
- `launcher` (improvement) Improved the Launcher to show your news, servers and versions from last time while loading on a slow connection

**Mission Control**

- `launcher` (fix) Fixed Back and Forward turning off in the Wiki after switching tabs
- `launcher` (fix) Fixed deeply indented notes pushing the word count, save status and More actions button out of view
- `launcher` (fix) Fixed resolution presets applying to a different profile after switching profiles
- `launcher` (fix) Fixed screen readers reading icon names instead of Back, Forward, Refresh and Home in the Wiki
- `launcher` (fix) Fixed the Minecraft Wiki staying open after setting it to Never

**Notifications**

- `launcher` (fix) Fixed folder notifications showing with Opening Folder turned off
- `launcher` (fix) Fixed install notifications showing with Content Installed turned off
- `launcher` (fix) Fixed the Inbox loading forever when youâ€™re not logged in
- `launcher` (fix) Fixed the notification close button not working with the keyboard

**Performance**

- `launcher` (improvement) Improved Launcher startup and overall performance

**Profile Sharing**

- `launcher` (fix) Fixed the kept to yourself section showing no items when expanded in Publish changes

**Profiles**

- `launcher` (feature) Added an optional Storage setting that keeps one copy of mods your profiles share, saving disk space and downloads
- `launcher` (fix) Fixed Back from View Gallery or View Mods returning to the top of the Modpacks and Versions grids
- `launcher` (fix) Fixed Clone Profile in profile Settings keeping the original profile selected
- `launcher` (fix) Fixed Settings from a profileâ€™s right-click menu opening for another profile when you go back right away
- `launcher` (fix) Fixed accented letters and emoji counting as two characters in profile descriptions
- `launcher` (fix) Fixed imports silently copying or skipping changed or missing worlds and packs, and leaving half a world on failure
- `launcher` (fix) Fixed one unreadable profile hiding every profile in Import From Another Profile
- `launcher` (fix) Fixed pressing Enter on an unchanged profile name showing Profile Name Updated
- `launcher` (fix) Fixed profile gallery images looking blurry and pixelated when opened
- `launcher` (fix) Fixed the Launcher freezing when exporting a profile whose game folder holds a large skin cache
- `launcher` (fix) Fixed the profile wizard saying 32 characters or less for short names full of emoji
- `launcher` (fix) Fixed two profiles ending up with the same name through accented spellings, cloning or another window
- `launcher` (improvement) Improved long profile play times to show in days, months and years
- `launcher` (improvement) Improved the profile wizard to show when itâ€™s checking a name and let you retry after a connection error

**Search**

- `launcher` (fix) Fixed pressing Enter right after typing opening the wrong result

**Servers**

- `launcher` (fix) Fixed Clear Search also clearing your Region and Gamemode filters
- `launcher` (fix) Fixed Featured Servers sometimes showing Community servers after switching tabs quickly
- `launcher` (fix) Fixed Servers loading forever instead of showing Try again when the server list fails to load
- `launcher` (fix) Fixed filters resetting when you switch tabs or clear a search
- `launcher` (fix) Fixed search missing names with accents typed differently and addresses ending in :25565
- `launcher` (fix) Fixed the Server Statistics chart being unreachable from the keyboard and player counts ignoring your language
- `launcher` (improvement) Improved the sort menu for guests by hiding Most Players, since guests donâ€™t see player counts

**Settings**

- `launcher` (fix) Fixed Advanced Mode resetting your open Profile Settings page
- `launcher` (fix) Fixed Allocated Memory losing a typed value when quitting the Launcher right after pressing Enter
- `launcher` (fix) Fixed Game Resolution showing Overridden for a profile with the same locked resolution
- `launcher` (fix) Fixed Launcher Search showing an outdated Current choice and restart warning
- `launcher` (fix) Fixed Launcher Search, Execute Deeplink and Overridden badges not opening the exact setting
- `launcher` (fix) Fixed Licenses hiding every entry when one file canâ€™t be read
- `launcher` (fix) Fixed Licenses showing the same name for files that differ after a dot
- `launcher` (fix) Fixed Linked Socials showing in Settings for guests
- `launcher` (fix) Fixed Settings search missing results for extra spaces, choice names and Profile Files actions
- `launcher` (fix) Fixed Space doing nothing on a focused Override Global Setting checkbox
- `launcher` (fix) Fixed Tab skipping the link to help translate Lunar Client in Language settings
- `launcher` (fix) Fixed a typed Width or Height being lost when clicking Lock Aspect Ratio or Launch in Fullscreen right after
- `launcher` (fix) Fixed clearing a Settings search sending you back to Game
- `launcher` (fix) Fixed every language in Language settings showing Native Language while offline
- `launcher` (fix) Fixed resolution presets turning off Lock Aspect Ratio and Start Maximized
- `launcher` (fix) Fixed the Tooltips setting not hiding the dependency version, Switch version and Update Available tooltips
- `launcher` (fix) Fixed the Visualise on Screen preview staying open after turning on fullscreen and not closing with Escape
- `launcher` (fix) Fixed the copy buttons in About not working with the keyboard
- `launcher` (fix) Fixed the profile icon color field hiding its error border

**Sign-In**

- `launcher` (fix) Fixed the Microsoft sign-in window covering Launcher Search after you click the Launcher
- `launcher` (fix) Fixed the guest page switching to Home before you finished signing in

**Skin Changer**

- `launcher` (fix) Fixed Save Look failing for a skin found by username search

**Social**

- `launcher` (fix) Fixed Satellite in the system tray opening an empty sign-in window when you arenâ€™t logged in
- `launcher` (fix) Fixed accepting a friend request that was already accepted adding â€œLunar Client Playerâ€ as a friend
- `launcher` (improvement) Improved Satellite so every control is reachable with Tab and menus open at their button

**Speedrunning**

- `launcher` (feature) Added Lunar Client logos, Lunar+ colors and badges next to Draftout players
- `launcher` (feature) Added a Wiki tab to browse the Draftout wiki without leaving the Launcher

**Store**

- `launcher` (fix) Fixed Try Again reopening the wrong page and its error staying up after going back

### 2026-12-18 06:00 · v2.23.42-2651 · game · 18 entries


**Cosmetics**

- `newer-only` (fix) Fixed Mini Me cosmetics showing the default skin instead of your own skin on 26.4
- `1.8-family` (fix) Fixed a crash when opening the player list if cosmetics failed to load
- `newer-only` (fix) Fixed cloaks and other cosmetics disappearing with Shaders on Minecraft 26.4.1

**Misc**

- `newer-only` (fix) Fixed singleplayer worlds disappearing from the world list after Save and Quit on 26.2
- `1.8-family` (fix) Fixed text and block displays disappearing or flickering when moved in front of you from behind
- `1.8.9` (fix) Fixed the title screen briefly showing when joining a singleplayer world on 1.7, 1.8 and 1.12

**Nick Hider**

- `1.8-family` (fix) Fixed menu words that contain your username being changed, such as "Multiplayer" for a player named Player

**Overlay Mod**

- `1.8-family` (feature) Added a Cobweb Outline option to make cobwebs easier to see
- `1.8-family` (feature) Added a Hide Spawner Mobs option to remove the spinning mob inside spawners

**Performance**

- `1.8-family` (improvement) Improved FPS and performance across many supported versions

**Rewind**

- `newer-only` (fix) Fixed recording failing to start with mods such as Skyblocker on 26.4 and newer
- `newer-only` (fix) Fixed the World Rendering property not fully hiding blocks, clouds and the world border on 26.3+
- `1.8-family` (fix) Fixed the fit timeline button leaving content slightly off screen
- `1.8-family` (improvement) Improved the timeline to let you zoom out much further, up to about 10 hours

**Shaders**

- `newer-only` (fix) Fixed terrain turning white when hiding the HUD with F1 on Minecraft 1.21.1

**SkyBlock**

- `1.8-family` (fix) Fixed the Profit Tracker missing Red Gifts and other items that go straight into sacks

**Third Party Mods**

- `1.8-family` (fix) Fixed the first world join after launch being stuck on the title screen with ReplayMod on Forge

**Waypoints**

- `newer-only` (fix) Fixed waypoints not being added from some server chat messages on 1.21.9 and newer

---

## Apollo library releases

Apollo library releases recovered from the LunarClient/Apollo GitHub releases API (31 tags, 2023-10-14 to 2026-10-14) [WEB]. Bullets are the release-note lines, with PR links reduced to (author, #number).

### 2023-10-14 · Apollo v1.0.0

- View the Apollo documentation at https://lunarclient.dev/

### 2023-11-06 · Apollo v1.0.1

- Feature - Sync Lunar Client mods & options (@ItsNature, #46)
- Feature - Added *new* [configuration](https://lunarclient.dev/apollo/server-owners/config) documentation page. (@vectrixdevelops, #47)
- Fix - Set request property in json (@ItsNature, #49)

### 2023-11-16 · Apollo v1.0.2

- Feature - [Chat Module](https://lunarclient.dev/apollo/developers/modules/chat) (@ItsNature, #51)

### 2023-11-30 · Apollo v1.0.3

- Fix - Prevent window popup (@imconnorngl, #55)
- Fix - Options API Reference in Mod Settings and Server Rule Modules Page (@Moose1301, #57)
- Fix - Updated typos in FAQ (@Vaxp, #58)
- Fix - Remove Notification builder ".icon" from docs (@ItsNature, #62)
- Fix - Improve http request error logging (@vectrixdevelops, #54)
- Fix - Plugin author NPE on bungee implementation (@ItsNature, #56)
- Fix - Velocity & Bungee Platform Improvements (@Moose1301, #59)
- @Vaxp made their first contribution in https://github.com/LunarClient/Apollo/pull/58
- @Moose1301 made their first contribution in https://github.com/LunarClient/Apollo/pull/57

### 2023-12-07 · Apollo v1.0.4

- Fix - Updated Chat Module to match example code (@Moose1301, #75)
- Feature - Combat Module (@ItsNature, #74)
- Update - Updated the Lunar Client Mods & Options (@ItsNature, #67)
- Fix - Added support for both modern & legacy bungee versions (@vectrixdevelops, #73)
- Fix - Prevent config headers from being duplicated (@vectrixdevelops, #71)
- Fix - You no longer have to delay sending stuff by 1 tick (@ItsNature, #68)
- Fix - Made the Notification resource Location optional (@ItsNature, #64)

### 2023-12-18 · Apollo v1.0.5

- Feature - Glow Module (Releases with the next client deploy) (@ItsNature, #48)
- Feature - Added '/apollo' & '/apollo reload' command (@vectrixdevelops, #79)
- Fix - Resolved issue where config would reset (@vectrixdevelops, #79)

### 2024-01-01 · Apollo v1.0.6

- Update - Clean up Documentation (@TrentinTheKid, #85)
- Feature - Added a notice in console for legacy users to remove the legacy API (@vopswtf, #82)
- Feature - Add PlayerHandshakeEvent (@ItsNature, #91)
- Feature - Use Adventure for Notification title & description (@ItsNature, #87)
- Fix - Global Waypoints (@ItsNature, #84)
- Fix - Apollo worlds not being registered (@ItsNature, #88)
- @vopswtf made their first contribution in https://github.com/LunarClient/Apollo/pull/82

### 2024-01-15 · Apollo v1.0.7

- Update - Add 'ApolloPlayerHandshakeEvent' to event page documentation (@TrentinTheKid, #99)
- Fix - Grammatical error with removing waypoints (@Badbird5907, #93)
- Feature - Title scale interpolation (@ItsNature, #102)
- Feature - Packet Enrichment Module (@ItsNature, #94)
- Update - Add custom model data to item stack icons (@vectrixdevelops, #95)
- Update - Only send options if they've been changed (@vectrixdevelops, #101)
- Fix - Combat Module 'DISABLE_MISS_PENALTY' typo (@ItsNature, #97)
- @Badbird5907 made their first contribution in https://github.com/LunarClient/Apollo/pull/93

### 2024-01-16 · Apollo v1.0.8

- Remove final from OptionsImpl (@ItsNature, #106)

### 2024-02-02 · Apollo v1.0.9

- Improved - Synced Lunar Client mods and mod options
- Fix - Resolved a typo inside of the hologram module docs by @vectrixdevelops in https://github.com/LunarClient/Apollo/pull/115
- Feature - Added `/lunarclient <player>` command by @ItsNature in https://github.com/LunarClient/Apollo/pull/113
- Feature - Added more noticeable features to the example plugin by @ItsNature in https://github.com/LunarClient/Apollo/pull/114
- Feature - Added `/apollo update` to live update Apollo by @ItsNature in https://github.com/LunarClient/Apollo/pull/117
- Improved - Added range annotations & validation to improve clarity by @vectrixdevelops in https://github.com/LunarClient/Apollo/pull/116
- Improved - Issue & PR Templates by @TrentinTheKid in https://github.com/LunarClient/Apollo/pull/110
- Improved - Synced Lunar Client mods & mod options
- Fix - Resolved a typo inside of the hologram module example plugin by @vectrixdevelops in https://github.com/LunarClient/Apollo/pull/115

### 2024-02-21 · Apollo v1.1.0

- Fix - Added additional information to `ItemStackIcon` to document `CustomModelData` by @vectrixdevelops in https://github.com/LunarClient/Apollo/pull/121
- Fix - Updated the Event Listener example with a working example by @ItsNature in https://github.com/LunarClient/Apollo/pull/124
- Improved - Added additional keys to TNT Countdown & reworked custom fuse duration by @vectrixdevelops in https://github.com/LunarClient/Apollo/pull/125
- Update - Disabled the Packet Enrichment module by default by @ItsNature in https://github.com/LunarClient/Apollo/pull/123

### 2024-03-07 · Apollo v1.1.1

- Feature - Nick Hider Module by @ItsNature in https://github.com/LunarClient/Apollo/pull/134
- Feature - Added BukkitApollo#toApolloEntity utility method by @ItsNature in https://github.com/LunarClient/Apollo/pull/129
- Update - Synced Lunar Client Mods & Options in https://github.com/LunarClient/Apollo/pull/135
- Update - Added additional fields to the issue template by @TrentinTheKid in https://github.com/LunarClient/Apollo/pull/132
- Fix - GitHub Release using the incorrect commit by @ItsNature in https://github.com/LunarClient/Apollo/pull/128

### 2024-04-05 · Apollo v1.1.2

- Feature - Support SVG icons for cooldowns (@vectrixdevelops, #139)
- Feature - Rich Presence Module (@ItsNature, #141)
- Improved - Notification example to test newlines (@vectrixdevelops, #138)

### 2024-05-31 · Apollo v1.1.3

- Improved - Added preview images to module descriptions (@TrentinTheKid, #151)
- Feature - Glint Module (@ItsNature, #150)
- Fix - TNT Countdown Module on 1.20.5+ (@vectrixdevelops, #149)

### 2024-07-09 · Apollo v1.1.4

- Improved - Added docs on DNS-based transfer whitelist (@colinmcdonald22, #157)
- Fix - Color option wrapping, unwrapping & serialization (@ItsNature, #156)
- Improved - Synced Lunar Client mods & mod options in https://github.com/LunarClient/Apollo/pull/158

### 2024-09-05 · Apollo v1.1.5

- Feature - [Lightweight](https://lunarclient.dev/apollo/developers/lightweight/introduction), our brand new way to integrate Apollo (@ItsNature, #162)
- Feature - Made `ApolloPlayer` an `Audience` for better Adventure integration (@vectrixdevelops, #163)
- Fix ClassCastException when trying to use HEX strings to set colors (@Rhodless, #161)
- Improved - Sync LunarClient Mods & Options in https://github.com/LunarClient/Apollo/pull/169
- @Rhodless made their first contribution in https://github.com/LunarClient/Apollo/pull/161

### 2024-10-28 · Apollo v1.1.6

- Feature - Added [Lightweight Documentation](https://lunarclient.dev/apollo/developers/lightweight/introduction) (@ItsNature, #172)
- Improved - Added "Add From Chat" Section to Waypoints (@TrentinTheKid, #178)
- Improved - Synced Lunar Client mods and mod options
- Fix - Image Paths (@imconnorngl, #180)
- Feature - Add packet spam debug command to the example plugin (@vectrixdevelops, #177)

### 2025-03-25 · Apollo v1.1.7

- Feature - Added [Tebex Module Documentation](https://lunarclient.dev/apollo/developers/modules/tebex) by @ItsNature in #199
- Improved - Added more examples to Lightweight Documentation by @ItsNature in #186
- Improved - Various minor typos and formatting issues in the Documentation by @TrentinTheKid & @ItsNature in #185 & #188
- Feature - Added [Inventory Module](https://lunarclient.dev/apollo/developers/modules/inventory) by @ItsNature in #193
- Improved - Made Module that rely on NBT tags include a module config key by @ItsNature in #195
- Improved - Sync Lunar Client Mods & Options in #196
- Fix - Rich Presence Module Not Working on Bungee & Velocity by @ItsNature in #189

### 2025-04-25 · Apollo v1.1.8

- Feature - Added [Folia Support](https://lunarclient.dev/apollo/downloads) by @ItsNature in #201
- Feature - Added [Auto Text Hotkey Module](https://lunarclient.dev/apollo/developers/modules/autotexthotkey) by @ItsNature in #203
- Update - Removed Bukkit implementation for TNT Countdown Module by @ItsNature in #202
- Improved - Sync Luna rClient Mods & Options in #206

### 2025-09-02 · Apollo v1.1.9

- Improved - Documentation for all NBT commands (@ItsNature, #211)
- Feature - Added the ability to hide item tooltips to the Inventory Module (@ItsNature, #217)
- Feature - Added the ability to hide slot highlights to the Inventory Module (@ItsNature, #217)
- Improved - Glow Module will now default to scoreboard team colors if no color is provided (@ItsNature, #209)
- Improved - Packet Enrichment events now include the packet sender (@ItsNature, #220)
- Improved - Sync Lunar Client Mods & Options in #226
- Improved - Title Module now supports an option to clear titles on server switch (@ItsNature, #223)

### 2025-09-15 · Apollo v1.2.0

- Feature - Added [Minestom Support](https://lunarclient.dev/apollo/developers/minestom) by @ItsNature in #231
- Improved - Updated the shaded version of Adventure by @Golfing7 in #232
- Improved - Sync Lunar Client Mods & Options in #234

### 2025-12-12 · Apollo v1.2.1

- Feature - Added [PayNow Module](https://lunarclient.dev/apollo/developers/modules/paynow) (@ItsNature, #244)
- Feature - Added a [Mod Status API](https://lunarclient.dev/apollo/developers/modules/modsetting#setting-status-api) (@ItsNature, #243)
- Improved - Added a Enum Builder Method for Options (@FxMorin, #239)
- Improved - Restructured Supported Platforms (@ItsNature, #236)
- Improved - Bumped Supported Bungee Version (@ItsNature, #240)
- Improved - Synced Lunar Client mods & mod options in https://github.com/LunarClient/Apollo/pull/241
- @FxMorin made their first contribution in https://github.com/LunarClient/Apollo/pull/239

### 2026-02-19 · Apollo v1.2.2

- Feature - Added `ApolloPlayerUseItemBucketEvent` event to Packet Enrichment module (@ItsNature, #248)
- Improved - Added per event config options for the Packet Enrichment module (@ItsNature, #248)
- Improved - Documentation by replacing imgur URLs due to region restrictions (@TrentinTheKid, #246)
- Improved - Synced Lunar Client mods & mod options in https://github.com/LunarClient/Apollo/pull/249
- Due to the per event options adjustment made in this release, legacy versions of Apollo (prior to 1.2.2) will no longer be able to use the Packet Enrichment module. Each packet sent by the client now requires for its corresponding configuration key to be enabled in order for that packet to be sent to the server.
- This will allow servers to opt-in to receive only the packets they want to utilize, instead of forcing the server to receive all packets within the Packet Enrichment module.

### 2026-02-24 · Apollo v1.2.3

- Fix - Hot fix for 1.2.2 to prevent updating mod status for options not yet supported by Apollo by @ItsNature in #252

### 2026-03-26 · Apollo v1.2.4

- Feature - Added Crystal Optimizer to the Server Rule Module (@ItsNature, #257)
- Improved - Analytic error handling (@ItsNature, #258)
- Improved - Synced Lunar Client mods & mod options in https://github.com/LunarClient/Apollo/pull/262
- Fix - Updated `ApolloPlayerAttackEvent` to send the correct event (@ItsNature, #256)

### 2026-04-15 · Apollo v1.2.5

- Feature - Added serverbound & roundtrip packets examples for Lightweight (@ItsNature, #264)
- Improved - Team Module Example (@ItsNature, #265)
- Feature - Added Server Links Module (@ItsNature, #261)
- Feature - Added installed Mods API to Mod Setting Module (@ItsNature, #269)
- Feature - Added serverbound & roundtrip packets to Lightweight (@ItsNature, #264)
- Improved - Updated Team Module to allow TeamMember to have optional fields (@ItsNature, #265)
- Improved - Synced Lunar Client mods & mod options in https://github.com/LunarClient/Apollo/pull/270
- Improved - Added CooldownStyle to the Cooldown Module (@ItsNature, #267)
- Fix - Updated the License Year in JavaDocs, Documentation, and Readme (@ItsNature, #266)

### 2026-05-05 · Apollo v1.2.6

- Improved - Updated FAQs, Overviews, and changed sidebar tab indention (@ItsNature, #277)
- Feature - Added Cosmetic Module as a private module (@ItsNature, #275)
- Feature - Added the ability to use custom player skulls in Cooldown Module (@ItsNature, #274)
- Improved - Overhauled Stopwatch Module to match current Lunar Client mod (@ItsNature, #272)
- Improved - Synced Lunar Client mods & mod options in https://github.com/LunarClient/Apollo/pull/278

### 2026-06-03 · Apollo v1.2.7

- Feature - Added Emote API to the [Cosmetic Module](https://lunarclient.dev/apollo/developers/private-modules/cosmetic) (@ItsNature, #286)
- Feature - Added modern Custom Model Data for Icons (@ItsNature, #284)
- Improved - Added `PERSIST_COLORS_ON_UNLOAD` to [ColoredFire Module](https://lunarclient.dev/apollo/developers/modules/coloredfire) (@ItsNature, #281)
- Improved - Added per-waypoint HUD overrides & WaypointTextStyle option @ItsNature in https://github.com/LunarClient/Apollo/pull/283
- Fix - Resolved issues with Lunar Client player detection on Velocity (@ItsNature, #285)

### 2026-06-27 · Apollo v1.2.8

- Feature - Added [Marker Module](https://lunarclient.dev/apollo/developers/modules/marker) (@ItsNature, #293)
- Feature - Added `ALLOW_DIG_AND_USE` option to [Combat Module](https://lunarclient.dev/apollo/developers/modules/combat) (@ItsNature, #290)
- Feature - Added `DISABLE_BLOCK_MISS_PENALTY` option to [Combat Module](https://lunarclient.dev/apollo/developers/modules/combat) (@ItsNature, #297)
- Feature - Configurable Server Link Button placement (@ItsNature, #291)
- Feature - Add API option to auto-enable Staff Mods when unlocked via the [Staff Mod Module](https://lunarclient.dev/apollo/developers/modules/staffmod) by @ItsNature https://github.com/LunarClient/Apollo/pull/296
- Improved - Various Optimizations (@ItsNature, #294)
- Sync LunarClient Mods & Options

### 2026-08-17 · Apollo v1.2.9

- Feature - Added Inventory Buttons Module by @ItsNature in #304
- Feature - Added Chat Buttons Module by @ItsNature in #304
- Feature - Added Height Limit Module by @ItsNature in #300
- Improved - Inventory Module NBT keys now support snake case by @ItsNature in #301
- Improved - Added better Transfer Module API validation by @ItsNature in #302
- Improved - Added nametag visibility override key to Nametag Module by @ItsNature in #305
- Sync LunarClient Mods & Options

### 2026-10-14 · Apollo v1.3.0

- Feature - Totem Counter Module (@ItsNature, #311)
- Feature - Private Mod Status API (@ItsNature, #312)
- Improvement - Additional Staff Mods (@ItsNature, #313)
- Sync LunarClient Mods & Options (@ItsNature, #314)
- Bump to 1.3.0 (@ItsNature, #315)

---

## Cross-check against parity matrices 81/82/84/85/86

Matrices are read at their 2026-12-18 state [LOCAL]. The module status comes from 81 §2, the HUD element status from 82 §2, the launcher verdict from 85 §1.

### Ranked: Lunar module families by changelog volume x parity gap

Score = changelog entries naming the module x gap weight (MISSING 4, ROW-ONLY 3, PARTIAL 2, HUD MISSING in doc 82 = 5). Entries counted across 2023-04 to 2026-12.

| # | module | changelog entries | 81 status | 82 HUD status | our path | score |
|---:|---|---:|---|---|---|---:|
| 1 | `skyblock` | 600 | ROW-ONLY | - | - | 1800 |
| 2 | `rewind` | 320 | ROW-ONLY | - | - | 960 |
| 3 | `chat` | 106 | ROW-ONLY | PARTIAL | Java chat overlay (`OjbsHelper.java:6570`) | 318 |
| 4 | `waypoints` | 52 | ROW-ONLY | - | - | 156 |
| 5 | `nametag` | 31 | ROW-ONLY | MISSING | none | 155 |
| 6 | `minimap` | 30 | ROW-ONLY | MISSING | none | 150 |
| 7 | `inventory-mod` | 26 | ROW-ONLY | MISSING | none | 130 |
| 8 | `bossbar` | 26 | ROW-ONLY | MISSING | none | 130 |
| 9 | `waila` | 20 | ROW-ONLY | MISSING | none | 100 |
| 10 | `nick-hider` | 32 | ROW-ONLY | - | - | 96 |
| 11 | `crosshair` | 18 | ROW-ONLY | MISSING | none | 90 |
| 12 | `overlay-mod` | 26 | ROW-ONLY | - | - | 78 |
| 13 | `scrollable-tooltips` | 24 | ROW-ONLY | - | - | 72 |
| 14 | `pvp-info` | 14 | ROW-ONLY | MISSING | none | 70 |
| 15 | `hypixel-bedwars` | 20 | ROW-ONLY | - | - | 60 |
| 16 | `replaymod` | 18 | ROW-ONLY | - | - | 54 |
| 17 | `armorstatus` | 26 | PARTIAL | PARTIAL | `armor-status` | 52 |
| 18 | `tab` | 10 | ROW-ONLY | MISSING | none | 50 |
| 19 | `fov` | 10 | ROW-ONLY | MISSING | none | 50 |
| 20 | `coordinates` | 22 | PARTIAL | PARTIAL | `coordinates` | 44 |
| 21 | `tier-tagger` | 14 | ROW-ONLY | - | - | 42 |
| 22 | `one-seven-visuals` | 14 | ROW-ONLY | - | - | 42 |
| 23 | `cooldowns` | 14 | ROW-ONLY | PARTIAL | Apollo cooldown list (`OjbsHelper.java:3651`), not the Lunar element | 42 |
| 24 | `potion-effects` | 20 | PARTIAL | PARTIAL | `potion-effects` | 40 |
| 25 | `reach-display` | 12 | ROW-ONLY | PARTIAL | `reach` | 36 |
| 26 | `radio` | 12 | ROW-ONLY | - | - | 36 |
| 27 | `ping` | 18 | PARTIAL | PARTIAL | `ping` | 36 |
| 28 | `pack-display` | 12 | ROW-ONLY | - | - | 36 |
| 29 | `item-customizer` | 12 | ROW-ONLY | - | - | 36 |
| 30 | `hypixel-mod` | 12 | ROW-ONLY | - | - | 36 |
| 31 | `direction-hud` | 12 | ROW-ONLY | PARTIAL | `direction` (text only) | 36 |
| 32 | `sba` | 8 | MISSING | - | - | 32 |
| 33 | `stopwatch` | 6 | ROW-ONLY | MISSING | none | 30 |
| 34 | `item-physics` | 6 | ROW-ONLY | MISSING | none | 30 |
| 35 | `hitbox` | 10 | ROW-ONLY | - | - | 30 |
| 36 | `action-bar` | 6 | ROW-ONLY | MISSING | none | 30 |
| 37 | `scoreboard` | 14 | PARTIAL | PARTIAL | `scoreboard` | 28 |
| 38 | `item-counter` | 14 | PARTIAL | PARTIAL | `item_counter` | 28 |
| 39 | `titles` | 8 | ROW-ONLY | PARTIAL | Apollo title (`OjbsHelper.java:3636`), not the Lunar element | 24 |
| 40 | `saturation` | 12 | PARTIAL | PARTIAL | `saturation` | 24 |

### Module titles in the changelog with no 81/82 twin (not mapped)

- Misc (523)
- Apollo (129)
- Cosmetics (88)
- Third Party Mods (84)
- 3rd Party Mods (36)
- Performance (35)
- Hosted Worlds (24)
- Fabric (22)
- Emotes (18)
- Main Menu (18)
- UI (14)
- Internal 3rd Party Mods (13)
- Fabric Module (11)
- Settings (11)
- HUD Caching (10)
- Keybinds (9)
- Notifications (9)
- HUD Mods (9)
- 3rd Party Mod Updates (8)
- NotEnoughUpdates (7)
- Toolchain (7)
- Forge Module (6)
- Skin Changer (6)
- Language (5)
- Friends (5)
- Borderless Fullscreen (5)
- Social (5)
- Jams (5)
- Screenshots (5)
- Vulkan (5)
- General Settings (4)
- Sodium Module (4)
- OptiFine Module (4)
- Modern (4)
- Cosmetics & Emotes Menu (4)
- Screenshot Uploader (4)
- April Fools (4)
- Anniversary (4)
- Version 1.20.5 & 1.20.6 (4)
- Smart Disconnect (4)

### Launcher families with the most changelog attention, joined to doc 85

Doc 85's verdicts are per launcher feature (`missing`, `partial`, `parity`, `better`, `dropped`).
The join from a changelog module title to a 85 id is by hand and marked [INFERRED]; the counts
are exact.

| launcher changelog family | bullets | nearest 85 ids | verdicts | read |
|---|---:|---|---|---|
| Profiles | 142 | `profiles.list`, `profiles.select`, `profiles.manage` | partial, parity, missing | the single largest launcher surface; management still missing |
| Modpacks | 137 | `profiles.modpacks`, `content.modrinth_cf` | dropped | deliberately out of scope, so every modpack bullet is unmatched on purpose |
| Settings | 61 | `settings.*` (memory, resolution, isolate, search, language, hw_accel) | mixed; `settings.search`, `settings.hw_accel`, `settings.language` missing/dropped | the missing settings are small, discrete features |
| Launching / Launch | 64 | `launch.plan`, `launch.spawn`, `launch.pre_post_env`, `launch.priority_gpu`, `launch.java` | parity, parity, missing, missing, partial | pre/post env and GPU/priority fields are the gaps |
| Mission Control / Logs | 47 | `logs.mission_control`, `logs.filters`, `logs.search` | partial, partial, missing | log search is the named hole |
| Servers | 27 | `servers.list_edit`, `servers.status`, `servers.tiles` | parity, missing, partial | live server status missing |
| Content | 37 | `content.store`, `content.cosmetics`, `content.radio`, `content.screenshots` | dropped, dropped, missing, missing | store and cosmetics dropped by design; radio and screenshots are real gaps |
| Auth / Sign-In | 26 | `accounts.add_ms` | missing | adding a Microsoft account from our launcher is the biggest public hole (86) |
| Social / Friends | 19 | `home.friends_pane` | dropped | out of scope |
| Screenshots | 14 | `content.screenshots` | missing | browse/share in launcher absent |
| Skin Changer | 7 | `content.cosmetics` | dropped | launcher-side skin UI out of scope |
| Discord Rich Presence | 5 | `shell.discord_rpc` | missing | small, self-contained |
| Radio | 5 | `content.radio` | missing | in-game Radio exists as a row; launcher side absent |

### Why SkyBlock and Rewind lead the game ranking

SkyBlock is not one module: the changelog files Diana Mob HUD, Profit Tracker, Temporary Chat
Waypoints, SkyBlock level, dungeon maps, slayer, fishing and dozens more under "SkyBlock" or
"Hypixel Skyblock". The 600 count is the family, and 81 lists the `skyblock` module at 80 options,
ROW-ONLY. It is the correct top entry for "where Lunar keeps shipping and we have nothing
behind it", with the caveat that no single one of those 600 is a single feature we must build.
Rewind is similar: a recorder/editor with 160-320 bullets and a single registry row on our side.
Chat (106 bullets) is the most concrete: it is a listed parity target with 43 Lunar options and
a Java chat overlay that 82 scores PARTIAL.

### What the changelog says about us that the matrices already knew

- Every one of the 102 Lunar modules is PARTIAL or worse; the changelog keeps adding options and
  fixes to all of them, and 40 module families account for most of the ranked volume.
- The 16 HUD elements that draw on our side (81 §2.1) all appear in the changelog repeatedly;
  the missing HUD elements from 82 (bossbar, action bar, crosshair, hurt cam, item physics,
  team view, weather changer, combo, nametag, minimap, waila, inventory mod, stopwatch, tab, fov,
  pvp-info, ...) are exactly the modules the ranked table keeps surfacing.
- Launcher parity in 85 is 24 parity / 9 better / 14 partial / 15 missing / 9 dropped; the
  changelog's launcher bullets concentrate on the areas where 85 says missing or partial.

### Negative findings

- No changelog data is embedded in the launcher asar or in `lunar-config`; the asar only carries
  the renderer [LOCAL]. The archive is a network resource.
- The public changelog archive starts 2023-04-22 [WEB]. Nothing older is reachable: no archived
  `/changelog` before that date, and the docs/news pages are not release notes.
- The RSS feed and the HTML page expose the same 100-entry depth; `?page=`, `?type=` and
  `?offset=` do not change the server response [WEB].
- GitHub's LunarClient org publishes no game-client release notes; only Apollo and tooling have
  releases [WEB].
- Pre-2.5 game versions, the 2019-2023 era, are absent from this file. They cannot be recovered
  from the sources above; a local jar's `lunarBuildData` or Discord announcements would be needed.

### Claims ledger

| # | claim | tag | evidence | confidence |
|---:|---|---|---|---|
| 1 | 391 versions, 3559 unique bullets recovered | [WEB] | extracted from live page + 31 Wayback snapshots | high (depends on snapshot coverage) |
| 2 | The archive starts 2023-04-21 (v2.5.0-2313) | [WEB] | earliest Wayback snapshot 2023-04-22 | high |
| 3 | The archive ends 2026-12-18 (v2.23.42-2651) | [WEB] | live changelog page | high |
| 4 | 57 bullets name 1.8 explicitly | [WEB] text, [LOCAL] classification | `1.8` regex over 3559 bullets | high |
| 5 | No embedded changelog in the launcher | [LOCAL] | asar `changelog.js` is a renderer; lunar-config is defaults | high |
| 6 | Apollo has 31 releases 2023-10-14..2026-10-14 | [WEB] | GitHub releases API via gh | high |
| 7 | SkyBlock is the top unmatched family | [LOCAL] | 600 changelog mentions vs ROW-ONLY in 81 | medium (family aggregation) |
| 8 | Chat is the top concrete unmatched target | [LOCAL] | 106 mentions, 82 PARTIAL overlay | medium-high |
| 9 | Launcher profiles manage is missing | [LOCAL] | 85 `profiles.manage` verdict | high |
| 10 | No 2019-2023 release notes are reachable | [WEB] | CDX has no `/changelog` before 2023-04 | medium (public archive only) |
