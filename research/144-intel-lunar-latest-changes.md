# 144 - Lunar Client latest changes: game 2.23.4x and launcher 3.8.x

Compiled 2026-12-20.

| | |
|---|---|
| Baseline (installed) | game **2.23.41-2651**, launcher **3.8.9.21618** |
| Latest published | game **2.23.42-2651** (2026-12-18), launcher **3.8.9** (2026-12-17) |
| Delta | one game version behind; launcher is current |
| Parity targets | HUD, mod menu, Apollo, cosmetics, chat, waypoints, performance |

Tag legend: **[LOCAL]** read from artifacts on this machine, **[WEB]** from a live
source fetched 2026-12-20, **[INFERRED]** reasoned from the two but not directly
observed.

## 1. Sources

| Source | Tag | What it gave |
|---|---|---|
| `https://www.lunarclient.com/changelog` | [WEB] | official game changelog; entries 2.23.40 to 2.23.42 |
| `https://www.lunarclient.com/changelog?type=launcher` | [WEB] | official launcher changelog; 3.8.7 to 3.8.9 rendered, full archive embedded as Storyblok JSON |
| `https://www-new.lunarclient.com/changelog` | [WEB] | mirror of the same content |
| `https://releasebot.io/updates/lunarclient` | [WEB] | mirror; corroborates 2.23.40 and 3.8.8 |
| `https://api.github.com/orgs/LunarClient/repos` | [WEB] | LunarClient org repo list - no public game-client changelog repo |
| `https://api.github.com/repos/LunarClient/Apollo/releases` | [WEB] | Apollo latest release v1.3.0 (2026-10-14) |
| `%TEMP%\lunar-re\lunarBuildData.txt` | [LOCAL] | installed game build `lunarVersion=2.23.41-2651`, git hash `76adddb` |
| `%TEMP%\lunar-re` class tree | [LOCAL] | 2.23.41 jar contents, no lang resources |
| `research/data/lunar-modules-options.json` | [LOCAL] | mod catalogue from 2.23.41 Apollo classes: **102 modules, 1553 options** |
| `java/ojbs-helper/assets/lunar-lang/lang/lunar/en_US.json` | [LOCAL] | **398 feature ids, 4243 settings strings**, 16 top-level sections; no version stamp (committed 2026-12-18) |
| `%TEMP%\lunar-re\assets\conversion\V0toV1\{features,options}.json` | [LOCAL] | bundled conversion map: 141 feature ids, 888 option ids |
| `%USERPROFILE%\.lunarclient\logs\launcher\main.log` | [LOCAL] | `Current Version: 3.8.9.21618` |
| `%USERPROFILE%\.lunarclient\logs\launcher\updater.log` | [LOCAL] | was `3.8.6.19149` on 2026-12-11 |
| `%USERPROFILE%\.lunarclient\settings\launcher.json` | [LOCAL] | `migrations.version = 3.8.9-ow` |

## 2. Delta at a glance

- **[WEB]** 2.23.42 is a small release: only **two new options** (Overlay Mod
  "Cobweb Outline", "Hide Spawner Mobs"); the other 17 entries are bug fixes or
  one performance improvement.
- **[WEB]** 2.23.41 added the Radio skip button and fixed SkyBlock Temporary
  Chat Waypoints, Diana Mob HUD and six companion cosmetic behaviours.
- **[WEB]** 2.23.40/41/42 each carry one "Improved FPS and performance" entry -
  performance work is continuous, not a single feature.
- **[WEB]** No Apollo entry in 2.23.40-42. Apollo is unchanged in this window;
  the jar bundles apollo-api 1.3.0 **[LOCAL]**, matching the newest Apollo
  GitHub release v1.3.0 of 2026-10-14 **[WEB]**.
- **[WEB]** The launcher 3.8.x line is feature-heavy: Profile Sharing (3.8.7),
  favorite profiles / mod update controls / `--world` (3.8.8), shared-mod
  storage / Draftout wiki / "I'm Feeling Lucky" (3.8.9).
- **[LOCAL]** Neither 2.23.42 option exists anywhere in the 2.23.41 artifacts:
  no `cobweb`, no `spawner` string in the lang, the 102-module catalogue, the
  decompiled Apollo module sources, or a byte scan of the class tree.

## 3. Game changelog 2.23.40 to 2.23.42

Parity column: HUD, MM (mod menu), A (Apollo), C (cosmetics), CH (chat),
WP (waypoints), P (performance), `-` none/other. All rows **[WEB]**.

### game 2.23.42-2651 - published 2026-12-18

| date | area | type | change | parity |
|---|---|---|---|---|
| Dec 17 | Overlay Mod | feature | Added a **Cobweb Outline** option to make cobwebs easier to see | HUD, MM |
| Dec 17 | (unlabelled icon between Overlay Mod and SkyBlock) | feature | Added a **Hide Spawner Mobs** option to remove the spinning mob inside spawners | HUD, MM |
| Dec 18 | SkyBlock | bug fix | Profit Tracker missing Red Gifts and other items that go straight into sacks | HUD |
| Dec 16 | Shaders | bug fix | Terrain turning white when hiding the HUD with F1 on 1.21.1 | - |
| Dec 16 | Nick Hider | bug fix | Menu words containing your username being changed ("Multiplayer" for a player named Player) | HUD |
| Dec 16 | Waypoints | bug fix | Waypoints not added from some server chat messages on 1.21.9+ | WP |
| Dec 16 | Performance | improvement | Improved FPS and performance across many supported versions | P |
| Dec 16 | Cosmetics | bug fix | Crash when opening the player list if cosmetics failed to load | C |
| Dec 18 | Cosmetics | bug fix | Cloaks and other cosmetics disappearing with Shaders on 26.4.1 | C |
| Dec 18 | Cosmetics | bug fix | Mini Me cosmetics showing the default skin instead of your own on 26.4 | C |
| Dec 16 | Rewind | improvement | Timeline zoom out extended to about 10 hours | - |
| Dec 16 | Rewind | bug fix | Fit timeline button leaving content slightly off screen | - |
| Dec 18 | Rewind | bug fix | Recording failing to start with mods such as Skyblocker on 26.4+ | - |
| Dec 16 | Rewind | bug fix | World Rendering property not fully hiding blocks, clouds and world border on 26.3+ | - |
| Dec 16 | Third Party Mods | bug fix | First world join after launch stuck on title screen with ReplayMod on Forge | - |
| Dec 16 | Misc | bug fix | Singleplayer worlds disappearing from the world list after Save and Quit on 26.2 | - |
| Dec 16 | Misc | bug fix | Title screen briefly showing when joining a singleplayer world on 1.7, 1.8 and 1.12 | HUD |
| Dec 16 | Misc | bug fix | Text and block displays disappearing or flickering when moved in front of you from behind | - |

1.8.9-relevant entries: the two Overlay options, Profit Tracker, Nick Hider,
Performance, Cosmetics, Rewind, and the 1.8 title-screen fix.

### game 2.23.41-2651 - published 2026-12-16

| date | area | type | change | parity |
|---|---|---|---|---|
| Dec 15 | Radio | feature | Added a **skip button** to the main menu music player to jump to the next song | HUD |
| Dec 15 | Inventory | bug fix | Inventory and hotbar item icons sometimes disappearing until F3+T | HUD |
| Dec 15 | Rewind | bug fix | Exports starting without a working video encoder instead of showing an error | - |
| Dec 15 | Rewind | bug fix | Error in Create Project and Rename when the name was reset or typed as null | - |
| Dec 16 | SkyBlock | bug fix | Temporary Chat Waypoints not appearing for all waypoint messages | WP, HUD |
| Dec 16 | SkyBlock | bug fix | Diana Mob HUD failing to find mobs hit by an Extremely Real Shuriken | HUD |
| Dec 15 | Cosmetics | bug fix | Companions appearing behind walls or under the floor | C |
| Dec 15 | Cosmetics | bug fix | Companions no longer following you after resting on deep water | C |
| Dec 15 | Cosmetics | bug fix | Companions walking back to their old spot after you teleport far away | C |
| Dec 15 | Cosmetics | bug fix | Companions swinging left and right on the water while you are underwater | C |
| Dec 15 | Cosmetics | bug fix | Companions stuck walking back and forth on the edges of slabs and stairs | C |
| Dec 15 | Cosmetics | bug fix | Companions pushing against trapdoors, open doors and ladders instead of finding a way around | C |
| Dec 16 | Third Party Mods | bug fix | Flashback button missing from the main menu on 26.4 | - |
| Dec 16 | Third Party Mods | bug fix | Chests disappearing with Iris Shaders and Turbo Block Entities on 26.3 | - |

### game 2.23.40-2651 - published 2026-12-15

| date | area | type | change | parity |
|---|---|---|---|---|
| Dec 14 | Performance | improvement | Improved FPS and menu performance across many supported versions | P |
| Dec 14 | Hitbox | bug fix | Hitboxes not showing at all on 1.21.5 to 1.21.8 | HUD |
| Dec 14 | Waypoints | bug fix | Error when opening Add Waypoint while still loading into a world | WP |
| Dec 15 | Hosted Worlds | bug fix | Leaving a hosted world not stopping hosting when its settings could not be saved | - |
| Dec 14 | Rewind | bug fix | Game freezing at 0% when rendering a video | - |
| Dec 14 | Rewind | bug fix | Game freezing for 30 seconds when a video finishes rendering on Vulkan | - |
| Dec 14 | Third Party Mods | bug fix | Error with mods that use Luminance | - |
| Dec 14 | Third Party Mods | bug fix | Animated inventory slot textures freezing with OptiFine Smart Animations on **1.8.9** | HUD, P |
| Dec 14 | Third Party Mods | bug fix | Animated block and item fragments freezing with OptiFine Smart Animations on **1.8.9** | P |
| Dec 14 | Third Party Mods | bug fix | Animated portal and inside-block overlays freezing with OptiFine Smart Animations on **1.8.9** | P |
| Dec 14 | Misc | bug fix | Crash when loading a world with a bundled Resource Pack while GPU usage was tracked | - |

## 4. Launcher changelog 3.8.2 to 3.8.9

Our installed launcher is 3.8.9.21618 **[LOCAL]**, the newest published line
**[WEB]**. Launcher changes sit outside the seven game parity targets but feed
`research/85-launcher-parity-matrix.md`.

| version | date | headline changes | tag |
|---|---|---|---|
| 3.8.9 | 2026-12-17 | Shared-mod **Storage** setting (one copy of mods across profiles); Draftout wiki tab and Lunar+ badges; Explore "I'm Feeling Lucky"; many keyboard/screen-reader and profile-import fixes; launcher startup/performance improvement | [WEB] |
| 3.8.8 | 2026-12-14 | **Favorite profiles**; **Connect Four** in chat; content **Pin Version / update filters / reviewable Update All / Automatic Updates**; modpack **Update from File**; `--world` launch option; alerts stack; faster animations | [WEB] |
| 3.8.7 | 2026-12-11 | **Profile Sharing** (Share tab, invite links, owner/collaborator roles, version history + restore); play time / last played on Profiles; Gaming GPU and Process Priority settings; warning for known-broken mod versions; Lunar+ colour "None" | [WEB] |
| 3.8.6 | 2026-12-07 | Service-status banner; interface a11y fixes; profile/FTB import fixes; Explore "Send to Friend" | [INFERRED] from embedded changelog JSON |
| 3.8.5 | 2026-12-05 | Speedrunning tab for Draftout + leaderboards/replays; Linux launch options (GameMode, MangoHud, GPU, GLFW/OpenAL); Start Maximized; account-per-profile setting; Minimum Memory / Game Arguments; Join on Launch | [INFERRED] |
| 3.8.4 | 2026-12-03 | Mission Control crash reports + log sharing (redacted); launch variables (`${INST_DIR}` etc.); Network settings; exact Allocated Memory field; pause/resume installs | [INFERRED] |
| 3.8.3 | 2026-12-01 | Modpack import fixes (Modrinth/CurseForge), profile export fixes, notes fixes, Close Instance in Mission Control dropdown | [INFERRED] |
| 3.8.2 | 2026-11-25 | Skin Changer drag-order saved looks; Screenshots; packwiz import/export, modpack preview + optional files | [INFERRED] |

Dates for 3.8.2-3.8.6 come from the Storyblok slugs embedded in the changelog
page (`launcher-changelog-3-8-6-12-07-2026-`, etc.). Their entry text was
recovered from the embedded JSON; section boundaries were not independently
re-rendered, hence [INFERRED].

## 5. Presence in the 2.23.41 artifacts

The only game artifact on this machine is 2.23.41 **[LOCAL]**
(`lunarBuildData.txt`). The lang file in the helper assets has no version stamp
and cannot be assumed to be 2.23.41's own lang, so the module catalogue
(`research/data/lunar-modules-options.json`, built from 2.23.41 classes) is the
stronger evidence for option presence.

| item | first in docs | local evidence in 2.23.41 | verdict |
|---|---|---|---|
| Overlay Mod **Cobweb Outline** | 2.23.42 | `overlay-mod` has 64 options, none named cobweb; no "cobweb" in lang; no "Cobweb" byte in class tree | **docs only** |
| Overlay Mod **Hide Spawner Mobs** | 2.23.42 | same 64 options, none named spawner; no "spawner" in lang; no "Spawner Mobs" byte in class tree | **docs only** |
| Radio **skip button / Skip Song Keybind** | 2.23.41 | `skipTrackKeybind = "Skip Song Keybind"`, `RADIO` feature | present |
| SkyBlock **Temporary Chat Waypoints** | 2.23.41 (fix) | `SKYBLOCK_CHAT_WAYPOINTS = "Temporary Chat Waypoints"`; `waypoints` option `add-waypoints-from-chat` | present |
| SkyBlock **Diana Mob HUD** | 2.23.41 (fix) | `SKYBLOCK_DIANA_MOB_HUD` feature plus `highlightRareDianaMobs`, `dianaMobHighlightColor`, `rareDianaMobs` options | present |
| SkyBlock **Profit Tracker** | 2.23.42 (fix) | `PROFIT_TRACKER` feature plus 31 profit settings; "Profit Tracker" string in one class | present |
| **Companions** (cosmetics) | 2.23.41 (fixes) | `companion`, `showCompanion`, `showCompanions` settings | present |
| **Hitbox** | 2.23.40 (fix) | 124 options - the largest module in the catalogue | present |
| **Waypoints** | 2.23.40/41/42 (fixes) | 18 options | present |
| **Rewind** | 2.23.40-42 (fixes) | `REWIND` feature, 3 rewind features, `rewind` module | present |

Option ids for the two new Overlay options are unknown; `cobweb-outline` and
`hide-spawner-mobs` would follow the catalogue's kebab-case convention
**[INFERRED]** and must not be shipped as fact without a 2.23.42 artifact.

## 6. Impact by parity target

- **HUD** - highest activity. Two new Overlay options [WEB], terminal HUD fixes
  (inventory icons, Diana Mob HUD, Profit Tracker) [WEB], and the 1.8.9 OptiFine
  Smart Animations fixes in 2.23.40 [WEB]. Hitbox was fixed only for 1.21.5-8.
- **Mod menu** - only the two Overlay options are new [WEB]. `overlay-mod` is
  already our #4 build order with 64 options **[LOCAL, research/81]**; the new
  options extend an existing option group rather than add a module.
- **Apollo** - no entries in 2.23.40-42 [WEB]. Bundled apollo-api is 1.3.0
  [LOCAL], newest public Apollo release is 1.3.0 (2026-10-14) [WEB]. No work
  indicated.
- **Cosmetics** - six companion pathing/collision fixes in 2.23.41 and three
  general cosmetic fixes in 2.23.42 [WEB]. Companion behaviour is a real parity
  surface, not just rendering.
- **Chat** - no chat-specific entries in this window. The waypoint-from-chat
  fixes belong to Waypoints [WEB]. Nick Hider's menu-text fix is display-side.
- **Waypoints** - three fixes across the window: Add Waypoint while loading
  (2.23.40), Temporary Chat Waypoints (2.23.41), server-chat ingest on 1.21.9+
  (2.23.42) [WEB]. The last is version-gated and does not describe 1.8.9.
- **Performance** - one FPS/menu improvement in each of 2.23.40, 2.23.41 and
  2.23.42 [WEB]; continuous work, no discrete feature to port.

## 7. Top 10 to match next

Ranked by (new in the window) x (parity target) x (current surface gap), using
the option counts in the 2.23.41 catalogue **[LOCAL]** and the build order in
`research/81`.

| # | item | why now | target | effort | first concrete step |
|---:|---|---|---|---|---|
| 1 | `overlay-mod`: Cobweb Outline + Hide Spawner Mobs | the only new options in 2.23.42; option group already exists | HUD, mod menu | S | add two boolean option specs and draw passes next to `ore-outlines` / `barrier-outlines` |
| 2 | `hitbox` option surface (124 options) | biggest gap; touched again in 2.23.40 | HUD | L | world-space F3+B pass, then colour options |
| 3 | `waypoints` manager + chat ingest (18 options) | three fixes in three releases | waypoints | M | waypoint manager screen; wire `add-waypoints-from-chat` |
| 4 | `chat` module (43 options) | listed parity target, still ROW-ONLY | chat | L | chat tab strip + filter screen in `OjbsScreen` |
| 5 | `radio` module + skip control (24 options) | skip button is the 2.23.41 feature | HUD | M | audio stream playback; then a skip action |
| 6 | SkyBlock surface (80 options): Temporary Chat Waypoints, Diana Mob HUD, Profit Tracker | three separate SkyBlock fixes in 2.23.41-42 | HUD, waypoints | L | scoreboard/API state feed, then the three HUD rows |
| 7 | Companion cosmetics behaviour | six pathing fixes in one release | cosmetics | M | follow/collide state machine matching the fixed behaviours |
| 8 | `sba` module row (90 options) | largest module with no registry row at all | mod menu | L | add the row first, then colour + keybind widgets |
| 9 | option-type bridge: number + colour | unblocks 266 numeric and 289 colour options across the catalogue | mod menu | M | `number` and `colour` types in `OjbsScreen` / helper spec |
| 10 | performance pass | one improvement per release for three releases | performance | M | profile the 1.8.9 hot path; OptiFine Smart Animations interop is named in 2.23.40 |

Honourable mention outside the seven targets: launcher **Profile Sharing**
(3.8.7) and the **Storage** dedupe setting (3.8.9) for `research/85`.

## 8. Negative findings

- No `cobweb` or `spawner` anywhere in `en_US.json`, in the 102-module
  catalogue, in the decompiled 2.23.41 Apollo module sources
  (`%TEMP%\swarm\modules\vf_all\*.java`), or in a byte scan of the class tree
  **[LOCAL]**. The 2.23.42 options are genuinely new.
- The LunarClient GitHub org publishes no game-client changelog or release
  notes - only Apollo, ServerMappings, ReplayMod, docs and tooling repos
  **[WEB]**. The official changelog page is the only release-note source.
- No 2.23.42 jar or class tree exists on this machine; every local claim is
  about 2.23.41 **[LOCAL]**.
- The helper `en_US.json` carries no version stamp; it is a lang dump, not a
  build artifact **[LOCAL]**. Its silence about cobweb/spawner is corroborating,
  not decisive.
- Launcher entries 3.8.2-3.8.6 were not renderable from the page and come from
  the embedded JSON **[INFERRED]**.

## 9. Claims ledger

| # | claim | tag | evidence | confidence |
|---:|---|---|---|---|
| 1 | Installed game is 2.23.41-2651 | [LOCAL] | `%TEMP%\lunar-re\lunarBuildData.txt` | high |
| 2 | Latest published game is 2.23.42-2651 (2026-12-18) | [WEB] | lunarclient.com/changelog | high |
| 3 | Installed launcher is 3.8.9.21618 | [LOCAL] | `logs\launcher\main.log`, `settings\launcher.json` | high |
| 4 | Latest published launcher is 3.8.9 (2026-12-17) | [WEB] | changelog?type=launcher | high |
| 5 | 2.23.42 adds exactly two new options | [WEB] | changelog entries Dec 17 | high |
| 6 | Neither new option exists in 2.23.41 | [LOCAL] | 64-option `overlay-mod` catalogue; lang; class scan | high |
| 7 | The 2.23.41 jar has 102 Apollo modules / 1553 options | [LOCAL] | `research/data/lunar-modules-options.json` | high |
| 8 | The lang file has 398 features / 4243 settings | [LOCAL] | parsed `en_US.json` | high |
| 9 | No Apollo changelog entries in 2.23.40-42 | [WEB] | changelog pages | high |
| 10 | Apollo latest release is v1.3.0 | [WEB] | GitHub releases API | high |
| 11 | No public client changelog on GitHub | [WEB] | GitHub org repo list | medium (public repos only) |
| 12 | 1.8.9 OptiFine Smart Animations fixes are in 2.23.40 | [WEB] | changelog entries Dec 14 | high |

## 10. Method

- Changelog pages fetched over HTTPS and stripped of `<img>`, `<svg>`,
  `<script>` and tags; the rendered text was read per version. The page embeds
  the full Storyblok entry archive as JSON, which supplied older launcher dates
  and text.
- Local: `lunarBuildData.txt` read directly; `en_US.json` parsed with Python
  (PowerShell `ConvertFrom-Json` rejects its case-differing duplicate keys);
  module catalogue queried with Python; class tree scanned byte-wise for the
  feature strings; launcher logs read for the installed version.
- No files outside this one were written. No 2.23.42 artifact was available,
  so no claim is made about its internal option ids or defaults.
