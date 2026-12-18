# 86 - Public-catalogue parity: Lunar Client's advertised surface vs Lunar One

Date: 2026-12-18. Read-only audit; this is the only file created.

Scope: check our parity against what Lunar **publicly advertises**, not only against what the
installed jar contains. The jar-derived matrices answer "what does the artifact have"; this one
answers "what does Lunar promise a player or developer, and do we have it".

Inputs read for this pass:

- Web: `lunarclient.com/features`, `lunarclient.com/faq`, `lunarclient.com/download`,
  `lunarclient.com/news/*` (getting started, what is Lunar Client, best PvP mods, best QoL mods,
  monthly recap August/October 2026, competitive mods), `store.lunarclient.com/collections`,
  `lunarclient.dev` (Apollo developer docs, mod options index, public module list, HTTP API,
  ServerMappings, Deep Links), `github.com/orgs/LunarClient/repositories`.
- Local: `crates/ojbs-core/src/modules.rs` (`REGISTRY`, 121 rows), `java/ojbs-helper/src/OjbsHelper.java`
  (`hudElementIds`, 23 entries), `crates/ojbs-launch/src/gui/*`, and research matrices
  `81-module-parity-matrix.md`, `84-superiority-register.md`, `85-launcher-parity-matrix.md`.
  `research/82-*.md` does not exist in this checkout; the requested 81/82/84/85 set is read as 81/84/85.

Tags: **[WEB]** read from a live Lunar page this session; **[LOCAL]** read from an artifact or repo
file in this checkout; **[INFERRED]** reasoned from the source material, not directly measured.

Status legend:

| status | meaning |
|---|---|
| FULL | Lunar advertises it, we have it, and the advertised behaviour works end to end. |
| PARTIAL | Lunar advertises it, we have a row or a fragment, but the advertised behaviour is not complete. |
| MISSING | Lunar advertises it and we have no row and no handler. |
| NOT-ADVERTISED-BY-LUNAR | We have it and Lunar does not publicly list it as such. |

---

## 0. Summary

- Lunar publicly advertises **99 mods** in its mod-options documentation **[WEB: lunarclient.dev
  mod options index]**, "65+ mods" on the features page and "75+ mods" in the FAQ/blog **[WEB]**, plus
  **35 public Apollo modules** and **2 private ones** (Cosmetic, Mod Status) **[WEB]**.
- Our registry declares **121 rows: 23 implemented HUD rows and 98 inert rows** **[LOCAL:
  `modules.rs`]**. All **99** publicly documented mods have a registry row; **16 of the 99** have a
  HUD draw path **[LOCAL: `OjbsHelper.hudElementIds`, 81 §2]**.
- **0 of 99** public mods are FULL. **99 are PARTIAL**: 16 draw with an incomplete option set, 83 are
  row-only. No publicly advertised mod is wholly absent from the registry, but 83 have no behaviour.
- Apollo is the other half of the public surface: of 35 public modules, **19 are PARTIAL** and **16 are
  MISSING** on our side **[LOCAL: 46/50/53/84; INFERRED from the codec-vs-render split]**.
- The cosmetic store advertises **10 categories** (Pets, Wings, Bodywear, Companions, Cloaks, Suits,
  Auras, Headwear, Emotes, Bundles) plus coins, Lunar FM, Jams and Lunar+ **[WEB]**. Our cosmetic work
  is catalogue/parser only: **PARTIAL** on every category, no preview, equip, outfit or playback
  **[LOCAL: 62, 84]**.
- Launcher: of 71 public launcher features tracked in 85, **24 parity, 9 better, 14 partial, 15
  missing, 9 dropped** **[LOCAL: 85]**. The biggest public-facing hole is adding a Microsoft account
  from our own launcher.
- **15 registry rows are not in Lunar's public mod-options docs** (Reversal/jar-derived), and **7 HUD
  ids we implement have no exact Lunar twin** - keep or rename them deliberately.
- Multi-OS support is advertised by Lunar (Windows, macOS, Linux) and our launcher is Windows-only
  **[WEB; LOCAL: `gui/win32.rs`]**.

---

## 1. What Lunar publicly advertises

### 1.1 Client-level claims **[WEB]**

| Claim | Source | Ours |
|---|---|---|
| Single install, all mods auto-updated | features page | Launcher installs and updates versions; mod set is embedded per version **[LOCAL: 85]** - PARTIAL |
| 65+/75+ mods, hundreds of settings | features, FAQ, blog | 121 rows, 23 implemented **[LOCAL]** - PARTIAL |
| Boosted frames, often 2x | features, FAQ | HUD FBO and render work; no chunk/entity/tile culling transformers **[LOCAL: 84]** - PARTIAL |
| Windows, macOS, Linux | features, download, FAQ | Windows only **[LOCAL]** - MISSING (macOS/Linux) |
| Free, cosmetics optional | FAQ | Free local client - FULL |
| Supports 1.7 through 1.21 | features, FAQ | Version target is 1.8.9-oriented in this checkout **[INFERRED]** - PARTIAL |
| OptiFine, Sodium, Forge modules; Fabric addon on 1.16+ | "What is Lunar Client" | No module/addon system of that shape **[LOCAL]** - MISSING |
| Hosted Worlds | getting started | None - MISSING |
| Rewind (capture/edit) | getting started | Registry row `rewind` only, no recorder **[LOCAL: 81]** - PARTIAL |
| Profile Sharing by code | getting started | HUD profiles are local; no share code **[LOCAL: 84]** - PARTIAL |
| In-game skin changer | getting started | None in helper; launcher shows skins **[LOCAL]** - PARTIAL |
| Theme selector, movable quick nav | getting started | Fixed palette; no theme selector **[LOCAL: 85]** - PARTIAL |
| Lunar Coins balance | getting started | Store/coins absent - MISSING (deliberately dropped in 85) |
| Friends menu | getting started, Controls | None - dropped in 85 |
| Realms button | getting started | None - MISSING |

### 1.2 HUD editor and general settings **[WEB]**

Advertised: drag HUD mods anywhere, per-mod size/colour/background, **Rounded Corners** for HUD
backgrounds, **Apply To All** in General settings, **Square Connected HUD Corners** which joins
adjacent rounded HUDs into one panel, plus a HUD editor screen.

Ours **[LOCAL: 84 §1, 56]**: in-game editor with 50-step undo, multi-select (cap 64), 5 px centre /
2 px edge snapping, right-click reset, per-element hide, 8 profiles, 4 presets, and a second external
`ojbs-hud` editor. Rounded backgrounds exist in the HUD look layer (radius 4.0). **Apply To All** and
**Square Connected HUD Corners** are not implemented - PARTIAL on those two.

Apollo developer utilities advertised **[WEB: lunarclient.dev docs]**: Buttons, Colors, Cuboids,
Icons, Locations, Adventure, Platform Utilities, plus Minestom support. Our Apollo codecs cover the
38 schema packages **[LOCAL: 53, 84]**; the server-side Java utility surface is not something our
Rust client re-implements, so these are NOT-APPLICABLE rather than gaps - except where a module
behaviour below depends on them.

---

## 2. Mod parity against Lunar's public mod-options docs (99 mods)

Method: the 99 mods in Lunar's public docs index **[WEB]** are matched to `REGISTRY` by
`lunar_id` **[LOCAL]**. "Draw" means a path in `hudElementIds` / `hudDrawElementBody` **[LOCAL:
`OjbsHelper.java`]**. Option completeness follows 81 §2: no module carries its whole Lunar option set.

### 2.1 The 16 advertised mods that draw (all PARTIAL)

| Public mod | Registry row | Draw | Options | Status | Evidence |
|---|---|---|---|---|---|
| Armor Status | `armorstatus` | yes | incomplete | PARTIAL | 81 §2; `OjbsHelper` |
| Clock | `clock` | yes | incomplete | PARTIAL | same |
| Coordinates | `coordinates` | yes | incomplete | PARTIAL | same |
| CPS | `cps` | yes | incomplete | PARTIAL | same |
| Day Counter | `daycounter` | yes | incomplete | PARTIAL | same |
| FPS | `fps` | yes | incomplete | PARTIAL | same |
| Item Counter | `itemcounter` | yes | incomplete | PARTIAL | same |
| Keystrokes | `keystrokes` | yes | incomplete | PARTIAL | same |
| Memory | `memory` | yes | incomplete | PARTIAL | same |
| Ping | `ping` | yes | incomplete | PARTIAL | same |
| Playtime | `playtime` | yes | incomplete | PARTIAL | same |
| Potion Counter | `potioncounter` | yes | incomplete | PARTIAL | same |
| Potion Effects | `potioneffects` | yes | incomplete | PARTIAL | same |
| Saturation | `saturation` | yes | incomplete | PARTIAL | same |
| Scoreboard | `scoreboard` | yes | incomplete | PARTIAL | same |
| Server Address | `serveraddress` | yes | incomplete | PARTIAL | same |

### 2.2 The 83 advertised mods with a row and no behaviour (all PARTIAL, row-only)

These are declared in `REGISTRY` as inert `lunar_mod(...)` rows: no draw path, no handler, no options
**[LOCAL: `modules.rs` 491-588; 81 §2]**. Lunar advertises each one **[WEB]**; we advertise the row
and nothing behind it.

`2ditems`, `3dskins`, `actionbar`, `attackindicator`, `audiosubtitles`, `autotextactions`,
`autotexthotkey`, `blockoutline`, `bossbar`, `chat`, `chunkborders`, `colorsaturation`, `combo`,
`cooldowns`, `crosshair`, `damagetint`, `directionhud`, `f3display`, `fog`, `fov`, `freelook`,
`glintcolorizer`, `guiscale`, `heightlimit`, `hitbox`, `hitcolor`, `horsestats`, `hurtcam`,
`hypixelbedwars`, `hypixelmod`, `hypixelstats`, `inventorymod`, `itemcustomizer`, `itemphysics`,
`itemtracker`, `killsounds`, `knockbacktrainer`, `lighting`, `lightoverlay`, `locatorbar`, `markers`,
`menublur`, `minimap`, `mobsize`, `momentum`, `motionblur`, `mumblelink`, `nametag`, `nickhider`,
`onesevenvisuals`, `overlaymod`, `packdisplay`, `packorganizer`, `particlechanger`, `pvpinfo`,
`quickplay`, `radio`, `reachdisplay`, `replaymod`, `rewind`, `screenshot`, `scrollabletooltips`,
`serveraddress` is drawn (above), `shields`, `shinypots`, `shulkerpreview`, `skyblock`, `snaplook`,
`soundchanger`, `stopwatch`, `tab`, `teamview`, `tiertagger`, `timechanger`, `titles`, `tntcountdown`,
`togglesneak`, `totemcounter`, `viewangles`, `waila`, `waypoints`, `weatherchanger`, `worldeditcui`,
`zoom`.

Count check: 16 drawn + 83 row-only = 99 **[LOCAL]**.

### 2.3 Publicly advertised mods with no registry row

None among the 99 docs mods **[LOCAL: 81 §0]**. Against the *installed jar* (102) the three without a
row are `sba`, `uhc-overlay`, `neu`; of those, UHC Overlay is publicly discussed in Lunar's blog
**[WEB]**, so only `sba` and `neu` are public-doc-silent. See §7.

---

## 3. Apollo public module parity (35 public + 2 private)

Lunar documents 35 public modules **[WEB: lunarclient.dev/apollo/developers/modules]** and two
private ones, Cosmetic and Mod Status **[WEB]**. On our side, Apollo codecs are broad (38 schema
packages, 167 message constants, 27 fixture tests) but applied behaviour is narrow: beam, border,
cooldown, notification, title, team, staff, cosmetic and player state are decoded and partially
applied; there is **no per-entity 3D hook** **[LOCAL: 46, 50, 53, 84]**.

| Apollo module | Our evidence | Status |
|---|---|---|
| Auto Text Hotkey | mod row only, no handler | PARTIAL |
| Beam | beam render applied | PARTIAL |
| Border | border render applied | PARTIAL |
| Chat | plain chat, no Apollo chat surface | PARTIAL |
| Colored Fire | codec only, no fire colour hook | MISSING |
| Combat | codec only | MISSING |
| Cooldown | cooldown display applied | PARTIAL |
| Entity | no per-entity hook | MISSING |
| Glint | codec only | MISSING |
| Glow | codec only, no glow pass | MISSING |
| Height Limit | mod row only | PARTIAL |
| Hologram | no hologram rows | MISSING |
| Inventory | inventory-mod row only | PARTIAL |
| Limb | no limb hook | MISSING |
| Marker | no marker billboards | MISSING |
| Mod Setting | generic option UI, no server override | PARTIAL |
| Nametag | nametag row only, team names decoded | PARTIAL |
| Nick Hider | mod row only | PARTIAL |
| Notification | notification display applied | PARTIAL |
| PayNow | codec only | MISSING |
| Packet Enrichment | codec only | MISSING |
| Rich Presence | none | MISSING |
| Saturation | HUD draws from game state; Apollo push not wired | PARTIAL |
| Server Link | none | MISSING |
| Server Rule | none | MISSING |
| Staff Mod | staff state decoded, no rows/markers | PARTIAL |
| Stopwatch | mod row only | PARTIAL |
| Team | team names applied, no HUD rows/markers | PARTIAL |
| Tebex | codec only | MISSING |
| Title | title display applied | PARTIAL |
| TNT Countdown | mod row only | PARTIAL |
| Totem Counter | mod row only | PARTIAL |
| Transfer | codec only | MISSING |
| Vignette | codec only | MISSING |
| Waypoint | chat add + world render, no manager | PARTIAL |
| *Cosmetic (private)* | cosmetic renderer partial | PARTIAL |
| *Mod Status (private)* | generic mod settings only | PARTIAL |

Totals: **19 PARTIAL, 16 MISSING** **[INFERRED from the local evidence above]**.

---

## 4. Cosmetic categories

Lunar's store publicly lists **10 cosmetic categories** **[WEB: store.lunarclient.com/collections]**,
plus Coins, Lunar FM, Jams and Lunar+. The FAQ and blog also name hats, bandannas, masks and backpacks
inside those categories **[WEB]**.

| Public category | Ours | Status | Evidence |
|---|---|---|---|
| Pets | catalogue parsed, no equip/render | PARTIAL | 62, 84 |
| Wings | catalogue parsed, no equip/render | PARTIAL | 62, 84 |
| Bodywear (backpacks, jackets, necklaces) | catalogue parsed, no equip/render | PARTIAL | 62, 84 |
| Companions | catalogue parsed, no equip/render | PARTIAL | 62, 84 |
| Cloaks | catalogue parsed, rigid quads only | PARTIAL | 62, 84 |
| Suits | catalogue parsed, no outfit system | PARTIAL | 62, 84 |
| Auras | catalogue parsed, no aura pass | PARTIAL | 62, 84 |
| Headwear (hats, bandannas, masks) | catalogue parsed, no equip/render | PARTIAL | 62, 84 |
| Emotes | BOBJ parser, catalogue, clip index, wheel draw; no playback | PARTIAL | 54, 62, 84 |
| Bundles | no bundle model | MISSING | - |
| Lunar+ / coins | none | MISSING | store nav [WEB] |

Supporting advertised capabilities: cosmetic locker/wardrobe, outfits, preview, ownership sync,
emote wheel and playback, prop attachment. Our matrix in 84 marks every one of these as behind.

---

## 5. Launcher, accounts and site services

85 tracks **71 launcher features**: 24 parity, 9 better, 14 partial, 15 missing, 9 dropped **[LOCAL:
85 §0]**. Public Lunar launcher capabilities and their status here:

| Public capability | Status | Evidence |
|---|---|---|
| Install/manage versions, launch, progress, logs | parity | 85 §1.2, §1.7, §1.8 |
| Account drawer, list/switch, refresh, offline mode | parity/better | 85 §1.3 |
| Add a Microsoft account from our launcher | **MISSING** | 85 §4 #1 |
| Profiles list/select | parity; management (create/duplicate/rename/delete/import) **MISSING** | 85 §1.4 |
| Server list/edit/quickplay/deeplink | parity; server status/ping/MOTD **MISSING** | 85 §1.5 |
| Settings: memory, resolution, game dir, version, profile, JVM args, update | parity/partial | 85 §1.6 |
| Settings search, language, hardware acceleration | **MISSING/dropped** | 85 §1.6 |
| Mission Control window, log search, relaunch | partial/missing | 85 §1.7 |
| Pre/post launch commands, env vars, wrapper, process priority, GPU preference | **MISSING** | 85 §1.8 |
| Updates: check/apply, channel, installer lifecycle, signing | partial/missing | 85 §1.9 |
| Store, cosmetics visibility, Badlion, Modrinth/CurseForge | dropped | 85 §1.10 |
| Radio (Lunar FM), screenshots manager | **MISSING** | 85 §1.10 |
| Friends/social, notifications, i18n, Discord RPC | dropped/missing | 85 §1.1 |
| Theme selector, global search palette (CTRL+K) | **MISSING** | getting-started [WEB]; 85 |
| Tray, single instance, deeplinks, protocol registration, window persistence | parity/better | 85 §1.1 |

Public developer-facing surfaces **[WEB: lunarclient.dev]**: HTTP API (partner cosmetic grant/revoke,
user appearance), ServerMappings, Deep Links (`lunarclient://play`), Client Brand, partner purchase
webhooks. Ours: `ojbs://play` / `ojbs://launch` deeplinks and HKCU protocol registration **[LOCAL:
85]**; no cosmetic HTTP API (cosmetics are not a service yet), and ServerMappings is consumed only as
default saved entries **[LOCAL: 85]**.

GitHub org: 20 public repos **[WEB]**, including Apollo, ServerMappings, lunarclient.dev, Lorenz,
Mercury, Atlas, Bombe, Configurate, molangkit, LegacyLauncher, ReplayMod/ReplayModMixins, jGui,
WebCore, wintersky, pyretrace. Our repo consumes the ideas (Lorenz mappings, Apollo schemas) without
vendoring the repos **[LOCAL]**.

---

## 6. Ranked missing public features

Ranked by player visibility, then how much of the advertised surface it unlocks. Effort: **S** <= 2
days, **M** 3-5, **L** 1-2 weeks. Destination is the first place the work lands.

| # | Feature | Status | Effort | Where it goes |
|---:|---|---|---|---|
| 1 | Cosmetic equip/preview/wardrobe/outfits | PARTIAL | L | helper HUD/render + agent cosmetic state + UI |
| 2 | Emote playback, prop attachment, wheel activation | PARTIAL | L | agent animation hook + helper render |
| 3 | Chat surface: tabs, popup, emoji, filters, history, buttons | PARTIAL | L | UI (`OjbsScreen`) + chat hook |
| 4 | Mod menu: card grid, search, favourites, HSV picker, profile rail | PARTIAL | M | UI |
| 5 | Crosshair customizer (presets, editor, import, dynamic colour) | PARTIAL | S | helper HUD |
| 6 | Minimap | PARTIAL | L | agent render target + helper HUD |
| 7 | Waypoint manager, groups, importers, minimap dots | PARTIAL | M | UI + agent world render |
| 8 | Team View HUD rows and team markers | PARTIAL | M | agent Apollo hook + helper HUD |
| 9 | Attack Indicator | PARTIAL | S | helper HUD |
| 10 | Combo Counter | PARTIAL | S | helper HUD |
| 11 | View Angles | PARTIAL | S | helper HUD |
| 12 | Direction HUD (our `direction` is a separate id) | PARTIAL | S | helper HUD |
| 13 | Reach Display (our `reach` is an extra id) | PARTIAL | S | helper HUD |
| 14 | Stopwatch / timers | PARTIAL | S | helper HUD |
| 15 | Pack Display, Shader Pack Display | PARTIAL | S | helper HUD |
| 16 | Rounded corners Apply To All + Square Connected HUD Corners | PARTIAL | S | helper HUD/UI |
| 17 | Hit Boxes (124 options, entity pass) | PARTIAL | L | agent hook + option types |
| 18 | Block Outline | PARTIAL | S | agent render hook |
| 19 | FOV changer | PARTIAL | M | agent hook |
| 20 | Freelook / Snaplook camera | PARTIAL | M | agent camera hook |
| 21 | Zoom | PARTIAL | S | agent camera hook |
| 22 | Tab Editor | PARTIAL | M | UI |
| 23 | Chat / Nametags / Nick Hider / Overlay customization | PARTIAL | M | agent + helper |
| 24 | Hypixel mods (SkyBlock, Bedwars, Stats, TPS, Quickplay) | PARTIAL | L | agent server integration |
| 25 | ReplayMod / Rewind recording and playback | PARTIAL | L | agent recorder + UI |
| 26 | Apollo per-entity hook (Entity, Limb, Glow, Glint, Hologram, Marker) | MISSING | L | agent render hook |
| 27 | Apollo misc modules (Colored Fire, Combat, PayNow, Rich Presence, Server Link/Rule, Tebex, Transfer, Vignette) | MISSING | M-L | agent Apollo modules |
| 18 | Percent-numeric option bridge (266 options) | PARTIAL | S | option type / Java bridge |
| 29 | Launcher Microsoft sign-in | MISSING | L | launcher UI + `ojbs-accounts` |
| 30 | Launcher profile management | MISSING | M | launcher UI |
| 31 | Server status/ping/MOTD/player counts | MISSING | M | launcher UI + worker |
| 32 | Settings search + missing settings rows | MISSING | M | launcher UI |
| 33 | Log search, Mission Control window, relaunch | MISSING | S-M | launcher UI |
| 34 | Per-profile env/pre/post/wrapper/priority/GPU | MISSING | M | launcher + launch core |
| 35 | Differential updates, installer/uninstaller/signing, tray updater | PARTIAL | L | launcher updater/packaging |
| 36 | Crash handler/minidump, screenshot manager, Discord RPC | MISSING | M/S | launcher |
| 37 | Radio (Lunar FM) | MISSING | M | launcher + in-game audio |
| 38 | Friends/social, notifications inbox | MISSING | L/M | launcher + protocol |
| 39 | i18n, theme selector, global search | MISSING | L/M/S | launcher UI |
| 40 | macOS and Linux launcher support | MISSING | L | launcher platform layer |
| 41 | Performance transformers (chunk/entity/tile culling, font cache) | PARTIAL | L | agent/render |
| 42 | Hosted Worlds, skin changer, Realms, profile sharing code | MISSING | L/M/M/M | service + launcher/helper |

Rows 1-16 are the cheap visible wins; rows 17-27 need the per-entity hook or server integration; rows
28-42 split between the option bridge, the launcher and the render pipeline.

---

## 7. Extras: what we have that Lunar does not publicly advertise

### 7.1 HUD ids we implement without an exact Lunar twin

`watermark`, `direction`, `velocity`, `reach`, `staff_list`, `xp_bar`, `food_bar` **[LOCAL: 81 §2.1]**.
Keep or rename deliberately: `direction` and `reach` overlap Lunar's advertised Direction HUD and
Reach Display but are separate ids and separate implementations; `xp_bar`, `food_bar`, `velocity`,
`staff_list` and `watermark` are genuinely ours.

### 7.2 Registry rows absent from Lunar's public mod-options docs (15)

`customdroppeditems`, `customhelditems`, `helditemanimations`, `hotbarkeyoverlay`, `inventorysearch`,
`itemdropprotection`, `knockbackgroundgraph`, `knockbackjumptiming`, `knockbackstats`,
`servercommandconfig`, `shaderpackdisplay`, `slotbinding`, `slotlocking`, `staffxray`, `hypixeltps`
**[LOCAL: registry vs the docs index, WEB]**. They come from the Reversal harvest or the installed
jar. Some are mentioned in Lunar blog posts (Inventory Search operators, TNT/Height Limit, etc.)
**[WEB]**, so "not advertised" means "not in the public mod-options docs", not "secret". They are
legitimate catalogue rows; keep them, and do not let them inflate the public-parity score.

### 7.3 Other areas where we lead

Already documented in 84 §3: measured native-kernel headroom, test surface, Rust core scale,
account breadth plus Lunar `accounts.json` import, native Win32 launcher architecture, Apollo codec
breadth in pure Rust, HUD editor surface, low-latency JVM property contract, and 30 extra module
designs. In public-catalogue terms these are mostly NOT-ADVERTISED-BY-LUNAR capabilities.

---

## 8. Machine-readable summary

```json
{
  "doc": "86-lunar-public-feature-parity",
  "date": "2026-12-18",
  "tags": ["WEB", "LOCAL", "INFERRED"],
  "public_catalogue": {
    "mods_documented": 99,
    "features_page_mods_claim": "65+",
    "faq_blog_mods_claim": "75+",
    "apollo_public_modules": 35,
    "apollo_private_modules": 2,
    "cosmetic_store_categories": 10,
    "github_public_repos": 20
  },
  "ours": {
    "registry_rows": 121,
    "implemented_hud_rows": 23,
    "inert_rows": 98,
    "public_mods_with_row": 99,
    "public_mods_drawn": 16,
    "public_mods_row_only": 83,
    "public_mods_missing_row": 0,
    "fully_option_complete": 0,
    "registry_option_pairs": 25,
    "own_hud_without_exact_twin": 7
  },
  "status_counts": {
    "mods": {"FULL": 0, "PARTIAL": 99, "MISSING": 0},
    "apollo": {"FULL": 0, "PARTIAL": 19, "MISSING": 16},
    "cosmetics": {"FULL": 0, "PARTIAL": 10, "MISSING": 2},
    "launcher_71_tracked": {"parity": 24, "better": 9, "partial": 14, "missing": 15, "dropped": 9}
  },
  "missing_ranked": [
    {"rank": 1, "id": "cosmetics.equip_preview_wardrobe", "effort": "L", "where": ["helper HUD", "agent hook", "UI"]},
    {"rank": 2, "id": "emotes.playback", "effort": "L", "where": ["agent hook", "helper HUD"]},
    {"rank": 3, "id": "chat.surface", "effort": "L", "where": ["UI", "agent hook"]},
    {"rank": 4, "id": "modmenu.card_grid_search_favourites", "effort": "M", "where": ["UI"]},
    {"rank": 5, "id": "crosshair.customizer", "effort": "S", "where": ["helper HUD"]},
    {"rank": 6, "id": "minimap", "effort": "L", "where": ["agent hook", "helper HUD"]},
    {"rank": 7, "id": "waypoints.manager", "effort": "M", "where": ["UI", "agent hook"]},
    {"rank": 8, "id": "teamview.rows_markers", "effort": "M", "where": ["agent hook", "helper HUD"]},
    {"rank": 9, "id": "attack_indicator", "effort": "S", "where": ["helper HUD"]},
    {"rank": 10, "id": "combo_counter", "effort": "S", "where": ["helper HUD"]},
    {"rank": 11, "id": "view_angles", "effort": "S", "where": ["helper HUD"]},
    {"rank": 12, "id": "direction_hud", "effort": "S", "where": ["helper HUD"]},
    {"rank": 13, "id": "reach_display", "effort": "S", "where": ["helper HUD"]},
    {"rank": 14, "id": "stopwatch", "effort": "S", "where": ["helper HUD"]},
    {"rank": 15, "id": "pack_display", "effort": "S", "where": ["helper HUD"]},
    {"rank": 16, "id": "hud.rounded_apply_all_connected_corners", "effort": "S", "where": ["helper HUD", "UI"]},
    {"rank": 17, "id": "hitboxes", "effort": "L", "where": ["agent hook", "option type"]},
    {"rank": 18, "id": "block_outline", "effort": "S", "where": ["agent hook"]},
    {"rank": 19, "id": "fov_changer", "effort": "M", "where": ["agent hook"]},
    {"rank": 20, "id": "freelook_snaplook", "effort": "M", "where": ["agent hook"]},
    {"rank": 21, "id": "zoom", "effort": "S", "where": ["agent hook"]},
    {"rank": 22, "id": "tab_editor", "effort": "M", "where": ["UI"]},
    {"rank": 23, "id": "chat_nametags_nickhider_overlay", "effort": "M", "where": ["agent hook", "helper HUD"]},
    {"rank": 24, "id": "hypixel_mods", "effort": "L", "where": ["agent hook"]},
    {"rank": 25, "id": "replay_rewind_recording", "effort": "L", "where": ["agent hook", "UI"]},
    {"rank": 26, "id": "apollo_per_entity_hook", "effort": "L", "where": ["agent hook"]},
    {"rank": 27, "id": "apollo_misc_modules", "effort": "M", "where": ["agent hook"]},
    {"rank": 28, "id": "option_bridge_number", "effort": "S", "where": ["option type"]},
    {"rank": 29, "id": "launcher.ms_signin", "effort": "L", "where": ["launcher UI", "ojbs-accounts"]},
    {"rank": 30, "id": "launcher.profile_management", "effort": "M", "where": ["launcher UI"]},
    {"rank": 31, "id": "launcher.server_status", "effort": "M", "where": ["launcher UI", "worker"]},
    {"rank": 32, "id": "launcher.settings_search_missing_rows", "effort": "M", "where": ["launcher UI"]},
    {"rank": 33, "id": "launcher.logs_polish", "effort": "S", "where": ["launcher UI"]},
    {"rank": 34, "id": "launcher.advanced_launch", "effort": "M", "where": ["launcher", "launch core"]},
    {"rank": 35, "id": "launcher.update_install_lifecycle", "effort": "L", "where": ["launcher updater", "packaging"]},
    {"rank": 36, "id": "launcher.crash_screenshots_discord", "effort": "M", "where": ["launcher"]},
    {"rank": 37, "id": "launcher.radio", "effort": "M", "where": ["launcher", "audio"]},
    {"rank": 38, "id": "launcher.friends_notifications", "effort": "L", "where": ["launcher", "protocol"]},
    {"rank": 39, "id": "launcher.i18n_theme_search", "effort": "L", "where": ["launcher UI"]},
    {"rank": 40, "id": "launcher.macos_linux", "effort": "L", "where": ["launcher platform layer"]},
    {"rank": 41, "id": "performance.transformers", "effort": "L", "where": ["agent hook", "render"]},
    {"rank": 42, "id": "services.hosted_worlds_skin_realms_sharing", "effort": "L", "where": ["service", "launcher", "helper"]}
  ],
  "extras_not_in_public_mod_docs": [
    "customdroppeditems", "customhelditems", "helditemanimations", "hotbarkeyoverlay",
    "inventorysearch", "itemdropprotection", "knockbackgroundgraph", "knockbackjumptiming",
    "knockbackstats", "servercommandconfig", "shaderpackdisplay", "slotbinding", "slotlocking",
    "staffxray", "hypixeltps"
  ],
  "own_hud_without_exact_twin": [
    "watermark", "direction", "velocity", "reach", "staff_list", "xp_bar", "food_bar"
  ],
  "sources": {
    "web": [
      "https://www.lunarclient.com/features",
      "https://www.lunarclient.com/faq",
      "https://www.lunarclient.com/download",
      "https://www.lunarclient.com/news/getting-started-with-lunar-client",
      "https://www.lunarclient.com/news/what-is-lunar-client",
      "https://www.lunarclient.com/news/lunar-client-monthly-recap-august-2026",
      "https://www.lunarclient.com/news/lunar-client-monthly-recap-october-2026",
      "https://store.lunarclient.com/collections",
      "https://lunarclient.dev/",
      "https://lunarclient.dev/apollo/developers/modules",
      "https://lunarclient.dev/apollo/developers/general",
      "https://lunarclient.dev/apollo/server-owners/config",
      "https://github.com/orgs/LunarClient/repositories"
    ],
    "local": [
      "crates/ojbs-core/src/modules.rs",
      "java/ojbs-helper/src/OjbsHelper.java",
      "crates/ojbs-launch/src/gui",
      "research/81-module-parity-matrix.md",
      "research/84-superiority-register.md",
      "research/85-launcher-parity-matrix.md"
    ]
  }
}
```

---

## 9. Notes and limits

- Lunar does not publish a flat "all mods" page; the authoritative public mod list is the mod-options
  index on `lunarclient.dev` (99 entries) plus the in-game list, which the FAQ points to instead of a
  web page **[WEB]**. Counts on the marketing pages ("65+", "75+") are rounded claims, not inventory.
- "Advertised" here means publicly documented. Absence from the docs is not evidence the feature
  does not exist in Lunar - only that it is not publicly promised.
- Our status is source-based; the HUD and launcher were not run for this pass. Verdicts can move after
  a live visual pass.
- The 16 drawing mods are PARTIAL, not FULL, because 81 shows no module carries its whole Lunar option
  set. A feature can be visibly present and still not be parity.
- Research inputs 81/84/85 are dated the same day; the working tree may have moved since they were
  read. `research/82-*.md` is absent from this checkout.
