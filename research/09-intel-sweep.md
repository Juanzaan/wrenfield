# Intel Sweep 09 — Cosmetics/GeckoLib, HUD Parity, Apollo Deep-Dive, Latest Versions, Security & Detection

**Desk:** intel desk (read-only recon; no repo code touched)
**Date of sweep:** 2026-12-17 / 2026-12-18 UTC (local machine clock: 17 Dec 2026)
**Deliverable:** this file + `research/09/lunar-versions-live-2026-12-18.json` + `research/09/apollo-surface.md`
**Writes made:** only `research/09-intel-sweep.md` and `research/09/*`. No commits. No proprietary Lunar art or assets copied — paths, schemas and counts only.

**Evidence tags used throughout**

| Tag | Meaning |
|---|---|
| `[LOCAL]` | Read directly from the local read-only install on this machine (paths given). |
| `[LIVE]` | Fetched live over HTTP during this sweep; HTTP status and date given. |
| `[GH]` | Public GitHub / BSR / Maven / registry data. |
| `[DOC]` | Official Lunar docs, changelog, support site, Spigot/Modrinth listings. |
| `[REPORTED]` | Third-party article/wiki/community post; not independently reproduced. |
| `[UNVERIFIED]` | Inferred or single-sourced, needs a probe before it is banked. |

Companion prior desks: `research/08-ingame-ui-cosmetics-intel.md` (catalog stats, `.gek/.geo/.anim/.bobj` field dumps), `research/07-mod-spec.md` (99 mods, 1,312 config keys), `research/06-late-stage-intel.md` (WebP, `.kin`, detection, packaging), `research/03-apollo-protos.md` (proto vendoring), `research/04-launcher-ux.md`, `research/01-protocol-dossier.md`, `research/00-lead-synthesis.md`. This file extends them; it does not repeat the full field dumps.

---

## 0. TL;DR — highest-leverage findings

1. **Lunar's actual Molang engine is public and MIT-licensed.** `github.com/LunarClient/molangkit` is a fork of `fadookie/particleman` (`com.eliotlash.molang`, group `com.eliotlash.molang`, artifact `particleman` 1.0.16, Java 16, Gson + fastutil). It is a full little scripting language, not a toy evaluator: `this/return/loop/for_each/break/continue/if/else/elif`, structs, strings, `??`, `->`, assignment, plus Lunar-only variable flavors `lunar`/`l` and `option`/`o`. Cypress-built `lunar.*` functions can be registered through `ExecutionContext.registerFunctions`. `[GH]`
2. **Apollo's private Cosmetic module exists in the public BSR protos.** `lunarclient.apollo.cosmetic.v1` covers NPC cosmetics (`EquipNpcCosmeticsMessage` with hat/cloak/pet/body options incl. `height_offset`, `use_cloth_physics`, `flip_shoulder`), NPC emotes and world sprays. Access is gated by Lunar approval (`apollo@lunarclient.com`, `@RestrictedAccess`); NPC UUID LSB must be `0`. `[GH]`
3. **Apollo wire surface is fully pinned:** protobuf on `lunar:apollo`, JSON on `apollo:json`, detection via `PlayerRegisterChannelEvent` on `lunar:apollo`; handshake `PlayerHandshakeMessage` carries Minecraft version, Lunar version, checkout support, deprecated mods/mod_status; world sync via `UpdatePlayerWorldMessage`; module enabling/config via `OverrideConfigurableSettingsMessage(ConfigurableSettings{target oneof mod|module, enable, properties})`. Both channels plus `lunarclient:pm` are present in local `lunar.jar`. `[GH][LOCAL]`
4. **Latest versions (as of 2026-12-18 01:xx UTC):** Launcher `3.8.9-ow` (`3.8.9.21618`, asset released 2026-12-17T18:39:42Z, changelog entry *unpublished*), Game `2.23.41-2651` (published 2026-12-17T23:56Z), newest MC family `26` (default subversion `26.4.1`, RC `26.4.1-rc-2`), newest 1.21 line `1.21.11/1.21.10`. **1.8.9 is alive and default:** module `lunar` = "Lunar + OptiFine", loader `ichor`; 1.8.9 still receives fixes in 2.23.27/2.23.40 (OptiFine Smart Animations freezes) and recaps/Forge loading. `[LIVE][DOC][LOCAL]`
5. **Security history is now documented in the open.** May 2026: bikini's Lunar Client audit (1-click RCE via `lunarclient://set-setting`, `.lcpack`/mrpack path traversal to Startup, port 9222 Inspector on all interfaces, `nodeIntegration:true`, `contextIsolation:false` checkout, Ultralight WebKit frozen at Safari 16.4.1, CVE-2023-4863 in old `webp-imageio64.dll`, game IPC WS on 127.0.0.1:28190, access token on `javaw` cmdline). Vendor fixed most criticals within ~72h; several architectural items were listed as pending. November 2026: **Minecraft2Shell** (FreeType font RCE via server resource pack, public PoC Nov 22, no MC CVE, libbug ~CVE-2026-10701) fixed in Lunar **2.23.22** on Nov 24; **Java4Shell (CVE-2026-114938)** disclosed Nov 17 — Lunar 2.23.20 (published Nov 18) claims immediate fix, timing consistent but not officially paired. `[REPORTED][DOC]`
6. **Client brand + detection is officially documented:** `lunarclient.dev/client-brand`. Brand is a comma list whose first token is `lunarclient:<VERSION>`; as of 1 Dec 2025 it is sent as a single string `lunarclient:<VERSION>`. Version format e.g. `v2.12.0-2349` (build week encoded). Multiple off-the-shelf server plugins (AntiMode, Wraith, ClientSentinel) detect Lunar by `minecraft:brand` and `lunarclient:pm`. `[DOC][REPORTED]`
7. **Newest cosmetic/UI surface:** Locker tabs in the launcher UI bundle are `COSMETICS / EMOTES / OUTFITS / SPRAYS / NAMETAG / SKIN_CHANGER / JAMS` (Outfits = saved "Fits", Skin Changer with Nametag Editor, Jams = music library with lyrics in `jams.json`). Local catalog is fresh through 2026-12-17: 5,866 entries, newest cloaks "Viper Timberline" (id 10022, released 2026-12-17T05:01:50Z) and "Judelow Ears" (10021, 2026-12-16T22:08:50Z). `[LOCAL][DOC]`
8. **1.8.9-specific engineering facts:** local 1.8.9 runs bundled Zulu Java **17.0.21.1**, OptiFine `1.8.9_HD_U_M6_pre2`, LWJGL 2.9.4; launch loader `ichor`; `lunar-platform-mappings-v1_8.jar` is 17.7 MB; local `lunar.jar` is 70.8 MB / 20,892 extracted files (19,465 classes). Emote entity models `lunar:emotes/models/entity/{default,slim,default_simple,slim_simple}.bobj` and `props.bobj` are live resource paths inside `lunar.jar`. `[LOCAL]`
9. **Launcher internals refreshed:** API root `https://api.lunarclientprod.com/launcher` (dev switch `api.lunarclientdev.com`); metadata paths `/metadata/{versions/lunar,versions/vanilla,versions/badlion,misc,layout,radio,crash-classifications}`, `/launch`, `/launch/licenses`, `/launch/standalone-mods`, `/servers`, `/server/{n}`, `/moderation/nsfw`, `/log-upload`; auth WS `wss://authenticator.lunarclientprod.com/launcher-v3`; autoupdater `https://launcher-releases.lunarclientprod.com/master/<sha256>` (generic feed, `latest.yml` 404). `[LOCAL][LIVE]`
10. **Apollo 1.3.0 is live** (GitHub release 2026-10-14, Spigot listing updated 2026-11-17): adds Totem Counter module, BHop + Nametags Staff Mods, makes parts of Mod Status private, adds sync of Lunar mods & mod options. 35 public modules documented; 4 of our P0 build targets (`beam`, `border`, `cooldown`, `notification`, `title`, `team`, `staffmod`, `configurable`) have exact protos + option defaults captured below. `[GH][DOC]`

---

## 1. LATEST LUNAR CLIENT VERSION — dedicated section

### 1.1 Version matrix (verified 2026-12-18)

| Component | Latest | How determined | Date / source |
|---|---|---|---|
| Launcher (installed + update) | **3.8.9-ow** (`3.8.9.21618`) | Local `main.log` + pending update + `package.json` in app.asar; changelog listing shows an entry `Launcher Changelog 3.8.9 (12-17-2026)` with `"published":false` | Release date `2026-12-17T18:39:42.546Z`; asset `Lunar Client v3.8.9-ow.exe`; prior `3.8.8.20742` `[LOCAL][DOC]` |
| Game client (mappings/patch level) | **2.23.41-2651** (commit `76adddb84219b4173b378fe1fd1c8e15edda4ff0` short `76adddb`) | Local `offline/multiver/lunar.jar` manifest / launch journal; live changelog header `game - v2.23.41-2651` | Changelog published `2026-12-17T23:56:26.330Z` (entry dated 12-16) `[LOCAL][DOC]` |
| `lunar.jar` on disk | 70,770,282 B, refreshed 2026-12-17 00:25 local, version 2.23.41-2651 | File mtime + manifest | `[LOCAL]` |
| Latest MC family | **26** — subversions: `26.4.1` (default), `26.4`, `26.3`, `26.2`, `26.1.2`, `26.1.1`, `26.1` | Live `GET api.lunarclientprod.com/launcher/metadata/versions/lunar` + cached `vanilla-versions.json` | 200 OK 2026-12-18 `[LIVE]` |
| 26.x RC | `26.4.1-rc-2` supported since Game 2.23.39 (published `2026-12-14T23:27Z`) | Changelog + live versions `26` list includes `26.4.1-rc-2` | `[DOC][LIVE]` |
| 26.4 support | Game 2.23.36, published `2026-12-14T23:05Z` ("Added support for playing Minecraft 26.4") | Changelog | `[DOC]` |
| Latest 1.21 line | `1.21.11` (also 1.21.10, 1.21.8, 1.21.9, 1.21.6, 1.21.7, 1.21.4, 1.21.5, 1.21.3, 1.21, 1.21.1) | Live metadata versions `1.21` | `[LIVE]` |
| 1.8.9 | Present, default subversion; modules `lunar` (default, "Lunar + OptiFine", loader `ichor`, button "OptiFine") and `forge` (loader `ichor+forge`) | Live metadata `/versions/lunar` 1.8 entry + cached `lunar-versions.json` | `[LIVE][LOCAL]` |
| Full supported families | `26`, `1.21`, `1.8` (1.8.9), `1.20` (1.20.6/5/4/3/2/1/1.20), `1.19` (1.19.4/.3/.2/1.19), `1.7` (1.7.10), `1.18` (1.18.2/1.18.1), `1.16` (1.16.5), `1.17` (1.17.1), `1.12` (1.12.2) | Live metadata | `[LIVE]` |
| Recommended libraries | FABRIC_LOADER 0.20.1, ADVENTURE 4.13.1 | Live metadata `recommendedLibraries` | `[LIVE]` |

Saved raw live payload: `research/09/lunar-versions-live-2026-12-18.json` (53,560 B, HTTP 200, saved `%TEMP%\lc-live-lunar-versions.json`).

### 1.2 Latest changelog digest (what shipped most recently)

**Game 2.23.41-2651** (entry dated 12-16, published 2026-12-17T23:56Z) `[DOC]`
- Radio: skip button in main-menu music player.
- Inventory: fixed hotbar/item icons vanishing until F3+T.
- Rewind: error when export starts with no working video encoder; Create Project / Rename null-name error.
- SkyBlock: Temporary Chat Waypoints not appearing for all waypoint messages; Diana Mob HUD misses mobs hit by "Extremely Real Shuriken".
- Cosmetics/companions: appearing behind walls or under floor; not following after deep water rest; walking back to old spot after teleport; swinging on water when player underwater; stuck on slab/stair edges; pushing against trapdoors/doors/ladders.
- Main menu: Flashback button missing on 26.4. Rendering: chests disappearing with Iris Shaders + Turbo Block Entities on 26.3.

**Game 2.23.40-2651** (published 2026-12-16T08:49Z): FPS/menu perf; hitbox fix 1.21.5–1.21.8; Add Waypoint mid-load error; hosted-world stop fix; video render 0% freeze and 30 s Vulkan finish freeze; Luminance mods error; **1.8.9: fixed animated inventory slot textures, animated block/item fragments, and animated portal/inside-block overlays freezing with OptiFine Smart Animations**; bundled resource-pack crash when GPU usage tracked. `[DOC]`

**Launcher 3.8.8** (published 2026-12-15T00:38Z): favorite profiles pinned first on Versions page; Connect Four in chat; shared-profile keep-mods fix; expired MS sign-in message; account-switch capes bug; Mission Control window fixes; **Pin Version, update filters, reviewable Update All, Automatic Updates**; stable mod/version picker; breadcrumbs; stacked alerts; Latest News layout. `[DOC]`

**Older December 2026 lines relevant to our build** (all from `lunarclient.com/changelog`): 2.23.39 (26.4.1-rc-2, Advent Calendar button next to coins, emote/spray wheel hover-release fix); 2.23.38 (Vulkan stutter, replay save, ender chest previews); 2.23.36 (26.4, Sodium 26.3 water-outline crash); Launcher 3.8.7 (Profile Sharing with invite links/roles/history; play time sorting; Graphics Card and Process Priority settings; unsupported-version error; "None" Lunar+ Color); 2.23.34-35 (Tooltip Previews, server custom durability, Quick View recordings, **Apollo server performance**, Analytics toggle, `--world`); 2.23.33 (Profit Tracker, Lunar+ Color "None", mod compat); 2.23.30-31 (**Locker hat settings: Scale With Helmet / Scale Over Skin Layer per hat and all hats**, necklace elytra, bandanna/hat clipping, Invincibility HUD, Spirit Leap Overlay); Launcher 3.8.6 (server page Video tab, sensitive-mode console, Hypixel Wiki); Launcher 3.8.5 (Speedrunning/Draftout, Launch Options, Join on Launch); 2.23.29 (armor-break warning, fly-boost keybind); Launcher 3.8.4 (profile Files/Options tabs, MultiMC/Prism import, chat Tic Tac Toe); 2.23.28 (**fixed other players' sprays showing missing texture when you don't own that spray**); 2.23.27 (companions Forge 1.8.9/1.12.2 fixes, hats over helmets, 3D hats/bodywear lighting 1.20.5+); 2.23.26 (Turbo Boost merge, Render Regions 1.8.9); 2.23.25 (Square Connected HUD Corners, Borderless); 2.23.24 (**1.8.9 startup crash reading microphone device names**); Launcher 3.8.2 (Locker drag-reorder saved looks; `--dir`); 2.23.23 (Unlimited Chat ~8,000 msgs, Gift Gauntlet); 2.23.22 (**Minecraft resource-pack vuln fix**, **Locker Nametag tab** logo color/Lunar+ color/badge/preview, adaptive notifications); Launcher 3.8.0 (Hide IP Addresses, Sensitive Mode console, time-of-day holiday greetings); 2.23.21 (Sticky Notes, emoji picker with favorites/most-used, Send as Shortcodes); Launcher 3.7.40/39/38 (Store inside launcher); 2.23.20 (Java vuln fix, custom health/hunger color, Water/Lava Source Outline); 2.23.19 (Mouse Tracker); Launcher 3.7.37 (nametag editor in launcher, Content tab merge). `[DOC]`

**Launcher 3.8.9:** changelog content not yet public; only metadata exists (`id 253374995662434`, name `Launcher Changelog 3.8.9 (12-17-2026)`, slug `launcher-changelog-3-8-9-12-17-2026-`, `published:false`). Prior unpublished-body attempts and slug `curl`s returned 404 (2026-12-17). `[DOC]`

### 1.3 What the newest release ships — asset/file layout, catalog counts, cosmetic slots, Apollo additions

**Launcher install (local, read-only)** `[LOCAL]`
- `%LOCALAPPDATA%\Programs\Lunar Client\Lunar Client.exe` (~248 MB Electron bundle), `resources\app.asar` + `app.asar.unpacked`, `resources\app-update.yml` (`provider: generic`, url `https://launcher-releases.lunarclientprod.com/master/6e18b5a4f4ebbd4c7ecff572f1700cedce1f248bcb157adce5ec49be9e081a23`, publisher `Moonsworth LLC`), Electron `44.10.1` (Chromium `152.0.7977.169`, Node `24.22.1`).
- Update staging: `%LOCALAPPDATA%\lunarclient-updater\pending\` — `package.7z` 132,144,530 B, `Lunar Client v3.8.9-ow.exe` 1,005,456 B, `update-info.json` (`sha512`, downloaded 17/12/2026 17:35; SHA512 `EqVhx8z621Jubic2swkJRiA8rIR+yxt/KcQL9ZJVvX0xW+sgwMe758uh7aLGu3BjDUx0OGnrEK0oquh9UoDEJA==`).
- Live update probes 2026-12-18: `launcher-releases.lunarclientprod.com/master/latest.yml` → **404** (also latest-linux/latest-mac/beta/master 404 on 12-17); feed is a generic per-hash path, not a yml, so electron-updater reads static feed metadata.

**Launcher data dir `%USERPROFILE%\.lunarclient\`** (observed structure) `[LOCAL]`

| Path | Contents / notes |
|---|---|
| `settings\launcher.json` | `allocatedMemory:3072`, `language:"en_US"`, `afterLaunchAction:"HIDE"`, `advancedMode:false`, `gameDirectory` pointing at `.minecraft`, `gameBranch:"master"`, `gameProfile` UUID, `discordRichPresence{enabled,hideWhenIdle}`, `computerStartup:"DOCKED"`, visibility/privacy ints (`cosmeticOwnershipVisibility:1`, `lastSeenVisibility:1`, `radio.playingVisibility:1`, `socialsVisibility:1`, `defaultScreenshotUploadPrivacy:2`, `incomingGiftPrivacy:1`, `wrappedLeaderboardVisibility:1`), `trackingIds.ga4:""`, `__internal__.migrations.version:"3.8.9-ow"`. |
| `settings\cache.json` | `profileSelectHistory.lunar` (recent 1.8.9 lunar profile + one 26.3 fabric profile), accepted terms/privacy hashes + `acceptedAt 2026-12-11`, `owaeh` file hashes, `guestViewed`, `posts`. |
| `settings\game\` | Active game settings (version 44, coreVersion 4): `accounts.json` (local Microsoft tokens — **not copied**), `profile_manager.json` (4 profiles: Default*, Arena PvP, Hypixel Skyblock, UHC with icons `crossed-swords`/`hypixel`/`apple`), `features.json`, `rewind.json`, `internal.json` (`lunarPlusColor` map), `global_options.json` (`allowAnalyticsCollection:false`), `main_menu_theme_manager.json` (`selected:"", automatic:"christmas"`), `saved_skins.json` (texture-hash → `{type: slim/classic, name}`), `statistics.json` (daily combat counters + date), `waypoints.json` (`totalDeaths:7`, layered server/world/dimension waypoints w/ UUIDs, renderConfig beam/text/distance/highlight/icon/color, `mp:astralmc.cc` server key), `jams.json` (36,940 B, `jams[]` objects: `id, name, image, song, artist, album, lyrics, durationMillis, genres`; image URLs at `musicassets.lunarclientprod.com/files/<sha>.png` and `/covers/<sha>.jpeg`), `metadata_fallback.json` (12,601 B: Sentry exception filter regex table incl. `lcqt`, `solartweaks`, `luciad imageio webp` `getInfo` UnsatisfiedLinkError, disk-full, `Found attached agents`, `rpc-timeout`), `migrator-hash`, `version`. |
| `settings\game-backup\`, `game-backups\0-1\` | Rolling backups of `accounts.json`; legacy adoption marker `.legacy-adopted`. |
| `settings\game\<Profile>\` | `controls.json` (sparse; `addWaypoint`, `waypointsKeybind`, `emoteWheelKeybind:KEY_G`, `toggleChat:KEY_H` in some profiles), `mods.json` (8,730 B Default; 3.8–3.9 KB Arena/UHC; 18,703 B Skyblock), `mods\<MOD_ID>.json` (110 files under Default). |
| `textures\assets\lunar\` | `cosmetics.json` (5,866 entries), `compat.json`, `constants.molang`, `functions.molang`, `index` (624,931 B CSV-like legacy index), `indexes\{bodywear,cosmetic_morphs,hats,shader_textures}.json`, `jit_index` (**path is `textures\assets\lunar\jit_index`**, 1,695,880 B hash+size+mtime manifest of `assets/lunar/cosmetics/...`; prior guess under `jit/assets/lunar-jit/` was wrong), `emotes\emotes.json` + `icons` 172 webp + `models` 276 (271 `.bobj`, 5 `.json`) + `textures` 43 webp+1 mcmeta, `badges.json` (latest id 357 "Translator", 2026-11-25), `sprays.json` (7 entries). |
| `jit\assets\lunar-jit\cosmetics\` | 668 files, 31.0 MB: 266 `.webp`, 117 `.mcmeta`, 83 `.gek.json`, 83 `.geo.json`, 82 `.anim.json`, 34 `.obj`, 2 `.display.json`, 1 `.fsh`; `models/{bodywear,gek/*,hats/*}` (counts in research/08). |
| `ui\<sha1>\` (3 builds; newest 2026-12-17 03:12 `871bdc42...`; older `8cce7bc4...` 12-15, `e305378c...` 12-11) | `index.html`, `assets/index.css`, `static/index.js` 4.53 MB + 75 chunks + `static/data.js` 775,586 B, feature chunks (`emote-wheel-component.js`, `spray-wheel-component.js`, `locker-settings.js`, `cosmetic-preview-modal.js`, `profile-share-view.js`, `profile-import-view.js`, `account-switcher-overlay.js`, `configure-waypoint-modal.js`, `color-picker-option.js`, `emoji-picker-overlay.js`, …). |
| `launcher-cache\metadata\` | Cached metadata fetched 2026-12-17 17:35 at launcherVersion `3.8.9-ow`: `misc.json` (refresh intervals metadata/updates 21,600,000 ms, heartbeat 60,000, servers 30,000; modpack projectIds 7; featureFlags enabled `ServersCTA, LoaderVersionSetting, SocialMessaging, LunarOAuthApp, SelectModpack, SatelliteAdOverwolf, EmbeddedBrowserOpens, ExternalLinkSSO, HomeAdOverwolf, MissionControlAdOverwolf, AMDDriverFix, ExploreModsAdOverwolf, MissionControlTopAdOverwolf, OverwolfCRN, HomeTopAdOverwolf, VersionsCreateProfile, ProfileSharing, EmbeddedStore, OverwolfOverlay, Speedrunning`; disabled `ProfileModsExploreCTA, InstallVCRedistributable, TopbarOutplayedPromotion`; `onlinePlayers: {game: 56700, launcher: 300000}` **reported by launcher UI cache, not a live count**; languages list), `layout.json` (21,815 B: 12 blogPosts incl. "Advent Calendar 2026", "26.4 Release" x.com link, "Apex Hosting x Lunar"; 18 servers; `serversCta`; 7 ads; theme default; carousel 1), `lunar-versions.json` (59,950 B incl `subversionAssets` keyed e.g. `26.1.1, 26.1.2, 26.4.1-rc-2, 26.3, 26.4`), `vanilla-versions.json` (157,992 B, 23 entries under `data.vanillaVersions`, `26` = "The 2026 Game Drops" with carousel Tiny Takeover / Chaos Cubed / Wilderness Bound and images under `launcherimages.lunarclientcdn.com`), `badlion-versions.json`. |
| `offline\multiver\` | jars mtime 2026-12-17 00:25: `lunar.jar` 70,770,282 B; `legacy-0.1.0-SNAPSHOT-all-nomappings.jar` 33,414,196; `lunar-platform-mappings-v1_8.jar` 17,748,244; `genesis-0.1.0-SNAPSHOT-all.jar` 12,032,548; `lunar-lang.jar` 3,732,399 (35 locale files `lang/lunar/*.json`); `common-...` 80,289; `optifine-0.1.0-SNAPSHOT-all.jar` 93,438; `OptiFine_v1_8.jar` 2,584,186. Plus natives zips, `ul-resources.zip`, ~100 Hypixel JSON data files. |
| `launch-verify\journal.json` | `{"version":1,"launchCount":11,"pendingLaunches":[]}`. |
| `logs\launcher\main.log` | 923,553 B; updater `New Version: 3.8.9-ow (vs current: 3.8.8.20742)`, `Release Date: 2026-12-17T18:39:42.546Z`, `Asset: Lunar Client v3.8.9-ow.exe`; AssetServer WS push handlers (44 registered), `No reconnect JWT available, going to Authenticator`. |

**Game runtime stack (1.8.9)** `[LOCAL]`: bundled Azul Zulu Java `17.0.21.1`; OptiFine `1.8.9_HD_U_M6_pre2`; LWJGL `2.9.4`; Mixin `0.8.7`; mapping set `ichor` (4091 ms in session log); `LUNARCLIENT_STATUS_INIT`; `ichor-boot.log` classpath = lunar.jar et al. Versions metadata for 1.8.9 references Mojang assets `1.8` (`https://launchermeta.mojang.com/v1/packages/f6ad102bcaa53b1a58358f16e376d548d44933ec/1.8.json`). `[LIVE][LOCAL]`

**Newest catalog / cosmetic categories / slots (local snapshot refreshed 2026-12-17)** `[LOCAL]`
- `cosmetics.json`: 5,866 entries; fields `id, name, resource, category, indexType, morph, morphDuration, geckolibCosmetic, special, animated, hideOnProfileExternal, colors, tags, releasedAt, compatibilityPreset, scalable, slots`.
- Categories: cloak 2760, hat 523, pet 486, bandanna 456, dragon_wings 430, mask 255, suits 191, backpack 170, shoes 105, bodywear 95, auras 78, neckwear 72, companion 70, belts 54, shields 44, glasses 39, wristwear 32, shovel 3, sword 2, gadget 1.
- Slots: cloak 2760, head 1047, pet 486, face 476, wings 430, feet 206, chest 194, body_upper 183, back 170, body_lower 154, eyes 120, aura 78, neck 72, companion 70, waist 54, shield 44, wrist 32, halo 19, `held_shovel_{netherite,diamond,stone}` 1 each, gadget 1, `held_sword_{gold,wood}` 1 each.
- `indexType`: NONE 4429, bandanna 413, mask 224, blank 55, bowtie 49, tie 46, facebandanna 43, halloween_mask 31, others below 30. Flags: geckolibCosmetic 1518, special 304, animated 3712, scalable 43, hideOnProfileExternal 20, morph non-empty 10, compatibilityPreset non-empty 198 (suits_full_coverage 99, suits_top 38, headwear_full 27, suits_bottom 9, headwear_head_face 7, headwear_head_eyes 6, headwear_eyes 5, headwear_halo 5, suits_boots 2).
- Resource kinds: `.webp` 4348, `.json` 1518 (`lunar:cosmetics/models/gek/...` 1518 gecko; `.../models/hats` 1089; `.../models/bodywear` 290). Newest: "Viper Timberline" cloak id 10022 released `2026-12-17T05:01:50.026Z`; "Judelow Ears" id 10021 `2026-12-16T22:08:50Z`.
- `compat.json`: 24 slots with descriptions (pet limit 2, gadget limit 2), `default_slots` category→slot mapping, 10 compatibility presets (suits_full_coverage/boots/top/bottom, headwear_halo/eyes/face/head_eyes/head_face/full) — verbatim copy already captured in research/08; re-read 2026-12-17 and unchanged in shape.
- Locker tabs in newest launcher UI chunk `index5.js`: enum `COSMETICS, EMOTES, OUTFITS, SPRAYS, NAMETAG, SKIN_CHANGER, JAMS`. Readable labels include "All Cosmetics", "All Emotes", "All Jams", "All Sprays", "Browse Cosmetics", "Create new Fit", "Create new outfit", "Delete Outfit", "Equip the Cosmetic", "Equipped first", "New first", "Favorite", "Mark all Cosmetics as seen", "Hide Cosmetic Highlights", "Hide Equipped Cosmetics", "Highlight Cosmetics", "Nether" (spray variant?), "Offhand", "How to create an outfit", "Drag the Emote", "Drag the Spray". `[LOCAL]`

**Apollo additions in the newest line** `[GH][DOC]`
- Apollo 1.3.0 (GitHub release published 2026-10-14T20:20Z; Spigot update posted 2026-11-17): Totem Counter module; BHop & Nametags added to Staff Mods; parts of Mod Status API made private; "Sync Lunar Client Mods & Mod Options".
- Private Cosmetic module present in public proto archive (`cosmetic/v1/schema.proto`) with docs under `docs/developers/private-modules/cosmetic.mdx` (see §4.5). Private feature Mod Status (Mod Setting module).
- API/Maven 1.3.0 artifacts: `com.lunarclient:apollo-api:1.3.0`, `apollo-extra-adventure4:1.3.0`, `apollo-protos:0.2.10` (per `repo.lunarclient.dev` metadata; live 200 on 2026-12-18), legacy `com.lunarclient:BukkitImpl` (repo `github.com/LunarClient/BukkitImpl`).
- Platform jars published per release: `apollo-bukkit-1.3.0.jar`, `apollo-bungee-1.3.0.jar`, `apollo-folia-1.3.0.jar`, `apollo-minestom-1.3.0.jar`, `apollo-velocity-1.3.0.jar`.

### 1.4 Supported versions / legacy 1.8.9 status

- **Official FAQ page** (`lunarclient.com/faq`, fetched via search cache 2026-12-17) still lists 1.7, 1.8, 1.12, 1.16–1.21 and says "You cannot add mods to versions 1.7, 1.8, or 1.12" — **out of date** vs September 2026 recap (Forge mod loading on 1.8.9 & 1.12.2) and vs 26.x support. Treat FAQ as stale. `[DOC][REPORTED]`
- **Live metadata** (authoritative) lists 1.8.9 as default in family `1.8`; 1.7.10, 1.12.2 present. `[LIVE]`
- **September 2026 recap** (`lunarclient.com/news/lunar-client-monthly-recap-september-2026`): custom Forge mods on **1.8.9 and 1.12.2** can now be dropped into the gear menu next to the launch button and run alongside Lunar features (previously Forge excluded Lunar features). Also day-one 26.3 support. `[DOC]`
- **Changelog evidence of active 1.8.9 maintenance**: 2.23.40 (12-15) fixed three OptiFine Smart Animations freezes on 1.8.9; 2.23.27 fixed Companions Forge 1.8.9/1.12.2 log/disk; 2.23.26 fixed 1.8.9/1.12.2 beams FPS and added Render Regions 1.8.9; 2.23.24 fixed 1.8.9 startup crash reading microphone device names; 2.23.20/19 fixed 1.8/1.12 menu/editor issues; 2.22.35 ReplayMod 2.6.24 on 1.8.9/1.12.2. `[DOC]`
- **Support site** (`support.lunarclient.com/sitemap.xml`, 40 URLs) has no "end of life" page; FPS article groups "OptiFine (mostly 1.8.9)" and "Legacy versions (1.7–1.12 / OptiFine)" as supported. `[DOC]`
- **Third-party**: minecraft.pl (2026-10-20) says 1.8.9/1.12.2 are "classic PvP" and Forge mods accepted since Sept 2026; Discord support summary: "Lunar Client only provides dedicated Forge support for versions 1.8.9 and 1.12.2". `[REPORTED]`
- **Conclusion:** 1.8.9 is not legacy/deprecated in any official sense; it is the recommended Hypixel version (`layout.json` server list: Hypixel supported up to 26.3, recommended 1.8.9) and the default subversion in family `1.8`. The `forge` module (Lunar + Forge, OptiFine + ReplayMod) exists in metadata. Caveat: `lunar-lang.jar` and jars use the generic `legacy-...nomappings.jar` name for the 1.8 stack — "legacy" there is an internal artifact name, not a support statement. `[LOCAL][LIVE]`

### 1.5 Local-vs-latest comparison

| Item | Local | Latest / remote | Delta |
|---|---|---|---|
| Launcher binary | Updated 2026-12-17 17:35 to 3.8.9-ow (`3.8.9.21618`) | 3.8.9-ow released 18:39Z same day; `latest.yml` 404 | **Current** (update staged in `pending/`, `main.log` says "Opening the launcher after a background update") |
| Launcher metadata cache | Fetched 17:35, `launcherVersion 3.8.9-ow` | Live `/versions/lunar` 200 at 2026-12-18 01:xx UTC, 53,560 B | Cache file has extra `subversionAssets`; live body `{launchResolution, branchReset, versions, recommendedLibraries}` — live lacks wrapper field; **refresh may trim/normalize; don't rely on wrapper** |
| Game jar | `lunar.jar` 2.23.41-2651, built/refreshed 2026-12-17 00:25 | Changelog 2.23.41-2651 published 23:56Z | Same version string; local jar predates publication timestamp (expected — publish lag) |
| Catalog | `cosmetics.json` newest item 2026-12-17T05:01:50Z; `jit_index` manifest mtime 2026-12-11 14:18 (files hashed) | Locker UI build 2026-12-17 03:12 | **Current** |
| Game changelog | — | 2.23.41 published; 3.8.9 entry unpublished | No public notes for launcher 3.8.9 yet |
| 1.8.9 module metadata | cached 1.8.9: lunar (OptiFine, ichor) + forge (ichor, forge); standaloneLoaders [] | live: identical | None |

---

## 2. In-world 3D cosmetics rendering

### 2.1 GeckoLib `.gek.json / .geo.json / .anim.json / Molang` semantics (local verified)

Everything below re-checked 2026-12-17 against `%USERPROFILE%\.lunarclient\jit\assets\lunar-jit\cosmetics` and `%USERPROFILE%\.lunarclient\textures\assets\lunar\` (prior detailed stats live in research/08). `[LOCAL]`

**`.gek.json` (83 cached)**
- Keys: `type, attached_bone, model, texture, animation, state_machine, transformations, states, default_anim, animated_texture, attributes, compat, cosmetic_options, hide_left_leg, hide_right_leg, item_render_type, item_transformation, render_first_person, show_during_emote, special_cosmetic_type`.
- `type`: pet 56, backpack 9, suits 8, companion 5, hat 3, wristwear 1, shields 1. `attached_bone`: `SHOULDER` 57, `NONE` 18, `HEAD` 3.
- `state_machine`: `{name:"molang", controllers:[{name, default_transition_ticks:"8", states:[{anim, plays_when, transition_easing}]}]}` (50) or `{name:"single", transition_tick_length:8, anim:"main"}` (28). `plays_when` holds Molang predicates.
- `transformations`: `[{transformType:"translate", values:{gui:{x,y,z}}}]` (found on e.g. `auras/batcloud_aura`, x -0.275, y -0.1, z 0). `model`/`texture`/`animation` are namespaced resource strings like `lunar:cosmetics/models/gek/auras/batcloud_aura/batcloud_aura.geo.json` / `.webp` / `.anim.json`.
- Interpretation for our own system: treat `.gek.json` as the **cosmetic descriptor** (type, attachment point, model/texture/animation resource ids, state machine, GUI transform, attributes/options). It maps cleanly onto our own JSON schema.

**`.geo.json` (83, all `format_version 1.12.0`)**
- Structure `{format_version, "minecraft:geometry":[{description:{identifier, texture_width, texture_height, visible_bounds_width, visible_bounds_height, visible_bounds_offset}, bones:[{name,parent,pivot,rotation,cubes:[...]}]}]}` (sample `batcloud_aura.geo.json`: texture 6×15, identifier `geometry.aura`).
- Aggregate: 3,271 bones, 4,364 cubes, max 323 bones; UV object form 4000 vs array 364; `mirror` 122; `inflate` 426; cube pivot/rotation present on 2617; identifiers mostly `geometry.unknown` (33) / `geometry.aura` (16) / `geometry.dragon` (5). Bedrock 1.12 schema (Microsoft Learn `minecraftschema_geometry_1.12.0`, bedrock.dev schemas) matches the observed keys. `[LOCAL][REPORTED]`

**`.anim.json` (82, all `format_version 1.8.0`)**
- 260 animations; keys `animation_length, bones, loop`; bone channels `position, rotation, scale`; channel form only `.vector` in cached subset (no keyframes/timeline/particle/sound keys).
- Heavily Molang-driven: `math.cos` 18,626, `math.clamp` 2,832, `math.sin` 588, `math.mod` 388, `lunar.sigmoid` 46, `math.lerp` 12, `math.random` 11, `math.abs` 10, `lunar.movewave_sin` 9, `lunar.movewave_cos` 8, `math.min/max/pow/round`. Variables: `q.life_time`, `query.anim_time`, `c.local_*_velocity_smoothed`, `q.is_crouching/swimming/sprinting/flying/in_water`, `q.head_*_rotation`, `q.distance_from_surface`, `q.body_slot_equipped`, `v.wing_y_jerk`, `t.*`, `v.*`.
- Bedrock 1.8.0 animation schema (`bedrock.dev/docs/stable/Schemas`: `persona_actor_animation:1.8.0`) supports `loop: true|false|hold_on_last_frame`, `animation_length`, per-bone Molang vectors; our cached subset uses only the vector form — a **new renderer should implement the 1.8 vector form first** (keyframed form is optional).

**Molang environment + helpers (Lunar-shipped, full files captured)**
- `textures/assets/lunar/constants.molang` (6,835 B): `c.pi`, `c.in_special_env`, `c.delta/last_frame`, `c.current_tick/tick_random`, `c.abs_groundspeed`, `c.leg_ampl`, `c.afk_timer`, smoothed ground speed, `c.is_crouching/moving/walking/swimming/running/flying`, velocity smoothing, `c.distance_moved`, `c.toggle1..4`, `c.timer1/2`, `c.tick_step0..10`, `c.second_delta/tick_delta`, `c.actual_velocity`.
- `functions.molang` (7,569 B): `lunar.cos/sin/swim_x_stabilize/is_jumping/check_for_groundspeed/adapt_freq/adapt_ampl/speed_adapt_sin/sinw/cosw/movewave_sin/movewave_cos/movewave/speed_vibration/sigmoid/highfalloff/smoothmin/smoothclamp/random_integer/interval/lopsided_wave/set_tick_step_value` + easing suite (`easeinsine` … `easeinoutbounce`) + `linear_wave`. Syntax includes `??`, ternary, block `?: { }`, multi-line function bodies with `| -`, prefixes `t./v./c./a./q/query.`. `[LOCAL]`
- These two files are effectively the **spec for the `c.*`/`lunar.*` surface our evaluator must provide** if we want to evaluate real Lunar animation assets during compatibility tests. Do not ship them as our own data — they are Lunar's, but the function names and env var list are facts.

**`.display.json` (2 files, lava_shield block + held)**: `{texture_size:[64,64], textures:{particle:".lunarclient:item/lava_shield"}, display:{firstperson_righthand/lefthand:{rotation,translation,scale}, ...}}`. Pattern mirrors vanilla item-model display transforms. `[LOCAL]`

**`.obj` (34 files, bodywear/hats)**: Blender 2.93 exports; sample `models/hats/facebandanna/facebandanna.obj` (16,059 B) header `# Blender v2.93.0 OBJ File: 'Lunar_BandanaMask.blend'`, `mtllib Lunar_BandanaMask.mtl`, `o BandanaMask_Cube.001`, `usemtl Mask`, `s 1`. Plain OBJ geometry + MTL-less material name refs (Lunar renders these with its own pipeline; `.mtl` not cached). `[LOCAL]`

**Shader cosmetics (verified live locally)**: `textures/assets/lunar/indexes/shader_textures.json` (6,257 B) maps cosmetic `.webp` → `{fragment:{type:"custom", value:"shaders/cloaks/*.fsh" | "lunar-jit:..."}, vertex:{type:"static", value:"simple"|"positioned"|"positioned_proj"}, uniforms:[TimeSeconds, OutSize, VelocitySmooth, LunarPlusColor, BiomeColor], samplers:{LunarLogo/EndPortal/Eye/Main/Leaves/...: webp}, renderOnTick, renderWidth, renderHeight}`; 15 entries (`testerplus_shader_rainbow`, `lunarplus_glow`, `staff_dev`, `staff_holographic`, `ingame_debug` normal/position/screen, `dev_end_portal`, `staff_infinity`, `leaves`, `endportal_bw`, `halloween_eye`, `holo_bunny`, `dev_creepy_smile`, `snow_drive`). `shaders/` dir has 2 files. `[LOCAL]`
- Note for original design: copy the **uniform contract idea** (time, output size, smoothed velocity, plus color, biome tint) with our own shader source; do not copy `.fsh` content.

**Indexes under `textures/assets/lunar/indexes/`**: `bodywear.json` (2,964 B), `cosmetic_morphs.json` (867 B), `hats.json` (5,511 B), `shader_textures.json` (6,257 B). Legacy `cosmetics/index` line format: `id,,,name,,animatedBool?,category,indexType,resource,isGecko?,TAGS,COLORS` (e.g. `9003,,,BSOD Shades,,true,glasses,NONE,cosmetics/models/gek/hats/bsod_shades/bsod_shades.gek.json,true,8_BIT,BLUE|BLACK`); tail has cloaks ids 4..1 (Twitch Purple, YouTube Red, Moonsworth Navy Blue, Lunar Client Classic). `textures/assets/lunar/jit_index` is `asset path  sha1  size  unix_mtime` per line, entries like `assets/lunar/cosmetics/index`, wings webps with mtime `1793744898`. `[LOCAL]`

### 2.2 Emotes, props, sprays, badges (local verified)

- `emotes/emotes.json` (44,375 B): top keys `props` (54 resource paths), `actions` (188 paths, e.g. `lunar:emotes/models/actions/base.bobj`), `meshes` (object name → `{visible, normals, texture}`: `bubble_bottle`, `rocket`, `coffin`, `cauldron`, `broom`, `christmas_bell`, …), `emotes` (184 objects `{id, name, duration, looping, author}`; e.g. `{id:7, name:"fresh", duration:101, looping:true, author:"McHorse"}`). `[LOCAL]`
- Dirs: `icons/` 172 `.webp` (623,786 B total), `models/` 276 files = 271 `.bobj` + 5 `.json` (57.3 MB), `textures/` 43 `.webp` + 1 `.mcmeta` (52,612 B).
- `.bobj` sample `models/actions-1.bobj` (226,464 B): `# Blender v2.79 (sub 0) BOBJ keyframes: 'emotes_march_23_no_ik.blend'`, `# Animation data`, `an emote_cobra_kick`, `ao right_leg`, `ag location 0`, `kf 0.000000 0.000000 BEZIER -3.253429 0.000000 3.253429 0.000000`. Format = mchorse `io_export_bobj` (Blender 2.7 add-on extending OBJ with vertex weights, armature, bone keyframes; GPL add-on, format itself is a text file spec; repo `github.com/mchorse/io_export_bobj`, used by S&B/Blockbuster). `[LOCAL][REPORTED]`
- Entity animations: jar resources show `lunar:emotes/models/entity/{default.bobj, slim.bobj, default_simple.bobj, slim_simple.bobj}` and `props.bobj` — i.e. the player emote body/armature models live in the client jar (`lunar:emotes/models/entity/`), while action files stream from assets. `[LOCAL]`
- `badges.json` (9,965 B): array `{id, name, description, resource:"lunar:badges/*.webp", releasedAt, animated}` — latest id 357 "Translator" (2026-11-25), 356 "Black Friday 2026", 355 "Dragon Head", 322 "Twitchcon", 289 "Medal", 256 "PvPHQ"; `badges/` dir 48 files. `[LOCAL]`
- `sprays.json` (2,689 B): 7 entries `{id, name, resource:"lunar:sprays/*.webp", canCover, animated, glowing, particleColor, width, height, offsetX, offsetY, durationTicks, durationMilliseconds}` — ids 103 "Happy Holidays!", 102 "Lunar Client", 69 "Lunar (Gold)", 68 "Lunar+", 67 "Astro", 34 "Rocket", 1 "FX's Logo". Note Lunar 2.23.28 fixed remote players' sprays showing missing-texture when the viewer doesn't own the spray → the spray asset must be addressable by id even when unowned. `[LOCAL][DOC]`
- Texture sizes from prior research (unchanged): cloak atlas base 704×544 / vertical strips (×12/×15), wings 752×512; 117 `.mcmeta` simple vertical strips with `frametime/width/height`.

### 2.3 Open-source references (licenses verified)

| Project | Language | License | What to reuse | Source |
|---|---|---|---|---|
| **LunarClient/molangkit** | Java 16, Gradle | MIT (`LICENSE.txt`, "Copyright 2020 Eliot Lash") + bundled Forge MDK license + blockbuster/mclib/Paulscode licenses | Lunar's actual Molang engine: lexer/parser/AST/evaluator, `CompileConstants` (`math.pi`), `ConstantFunctions` (constant folding registration), `ExecutionContext` builtin function table (`functions/classic|limit|rounding|strings|utility`), `VariableFlavor` (`context c`, `query q`, `temp t`, `variable v`, `readout r`, **`lunar l`**, **`option o`**), `Interpolations` (easing), `FunctionDefinition` registration | `github.com/LunarClient/molangkit` (tree sha `26acb3d2…`, 117 files; fork of `fadookie/particleman`; last push 2026-12-03) `[GH]` |
| JannisX11/MolangJS | JS | MIT | parser reference, browser/Node | 28★, pushed 2026-09-17 `[GH]` |
| bridge-core/molang | TS | MIT | fast TS parser | 28★, pushed 2025-10-11 `[GH]` |
| unnamed/mocha | Java 8+ | MIT | alt lexer/parser/interpreter/compiler | 39★, pushed 2026-12-10 `[GH]` |
| Ocelot5836/molang-compiler | ? | MIT | compiler/executor | 25★, pushed 2025-04-21 `[GH]` |
| ConcreteMC/Alex | C# | MPL-2.0 | C# Molang + Bedrock client | 604★ `[GH]` |
| mchorse/io_export_bobj | Python (Blender) | GPL (add-on) | BOBJ **format documentation by example** (an/ao/ag/kf grammar, `an` animation, `ao` actor/bone, `ag` group, `kf` keyframe BEZIER) — read to write our own parser, do not copy add-on code into MIT/Apache code | `github.com/mchorse/io_export_bobj` `[GH]` |

**What Lunar's Molang variant adds beyond Bedrock** (from molangkit source): the full scripting language supported by particleman (`Keyword`: THIS, RETURN, LOOP, FOR_EACH, BREAK, CONTINUE, IF, ELSE, ELIF; tokens incl `->`, `??`, `;`, `{}` blocks, `[]`), plus `LUNAR("lunar","l")` and `OPTION("option","o")` variable flavors. `CompileConstants` registers `math.pi`; builtin function classes are grouped exactly like Bedrock (`math.abs/acos/asin/atan/atan2/cos/cos_deg/exp/ln/mod/pow/sign/sin/sin_deg/sqrt`, `math.clamp/max/min`, `math.ceil/floor/round/trunc`, `math.length/print/str_equals/str_equals_ignore_case`, `math.die_roll/die_roll_integer/lerp/lerp_rotate/min_angle/random/random_integer`). Lunar's asset-side extras (`lunar.*`, `c.*` env) are defined in the two `.molang` files, not baked into molangkit. Design implication: implement Bedrock math builtins + `q./query.` + `v./t.` + `c.*` env + a `lunar.*` function table loaded from our own function definitions; don't hardcode.

---

## 3. HUD / mod-menu parity intel

Prior desk `research/07-mod-spec.md` already holds 99 mods / 1,312 config keys with defaults; `research/08` holds cosmetics UI. New facts from this sweep:

### 3.1 Language / labels (`lunar-lang.jar`, 35 locale files, `en_US.json` 436,305 B) `[LOCAL]`
- Top-level sections: `features, shared_info, main_menu, time, settings, gui, polling_rate, live_experience, rewind, messages, popups, safety, user, date, lunar`. `features.<FEATURE_ID>.details.{name,description}` + per-feature option strings.
- Staff feature text: `STAFF_XRAY` "Lets you see through blocks.", `STAFF_BHOP` "Jumps for you while you move and keeps your speed up in the air.", `STAFF_NAMETAGS` "Shows every player's nametag through walls and from far away."
- Mod menu sorting (exact string): `"sortingOptions": "Sorting Options"` desc: `"CUSTOM: Your Custom Sorting | LAST MODIFIED: Sort Mods by Last Modified | ALPHABETICAL: Sort Mods Alphabetically"` → **three sort modes**; default ordering in profiles is explicit `panelIndex` per mod (observed `panelIndex` values up to 89+ in Default, e.g. FPS 1, CPS 2, ZOOM 5, ARMORSTATUS 10, KEYSTROKES 11, CROSSHAIR 14, POTION_EFFECTS 15, DIRECTION_HUD 16, WAYPOINTS 17, CHAT 26, COOLDOWNS 33, TOGGLE_SNEAK 3, HYPIXEL_BEDWARS 7, HEIGHT_LIMIT 8, QUICKPLAY 9, AUTO_TEXT_HOTKEY 57, AUTO_TEXT_ACTIONS 58, BOSSBAR 61, FREELOOK 62, REWIND 84, LIGHT_OVERLAY 86, INVENTORY_MOD 88, F3_DISPLAY 89, ITEM_CUSTOMIZER 81). `panelIndex` is the persisted **custom sort order**. `[LOCAL]`
- Strings relevant to HUD editor/parity: `"hudDisplayOptions": "HUD Display Options"`, `"hudOptions": "HUD Options"`, `"hudStyle": "HUD Style"`, `"hudMods": "HUD Mods"`, `"hudLayoutColor": "Branding Color"` ("change the hud layout color"), `"hudCaching": "HUD Caching"`, `"position": "Position"`, `"profileOptions": "Profile Options"`, `"profileName": "Profile Name"`, `"modMenu": "Mod Menu"`, `"modMenuDescription": "Shows this menu"`, `"search": "Search..."`, `"searchPlaceholder": "Type to search..."`, `"searchPlaceholderCaseSensitive": "Type to search... (case sensitive)"`, `"menuBlur": "Show Menu Blur"`.
- Apollo surfaced in vanilla-Lunar settings: marker/team feature options `teamMembers` ("Try to detect your current team, and see and broadcast markers from and to members of your team"), `apolloTeams` "Apollo Teams" — "On supported servers, use our Apollo plugin for team detection", `scoreboardTeams`, plus `chatNotify`/`lunarNotify`. Confirms the **Markers/Team View mod consumes Apollo team data** client-side and our own Apollo team module should feed the same "team" concept. `[LOCAL]`
- Another Apollo-aware option: `general.json` per-profile has `apolloButtonCommandWhitelist: ["astralmc.cc /fc","astralmc.cc *"]` — the server-list "Apollo button" can be restricted to commands on whitelisted servers. `[LOCAL]`

### 3.2 Mod config persistence shape (local) `[LOCAL]`
- Per-profile `mods.json`: map `MOD_ID → {options:{...}, panelIndex, position?, x?, y?, enabled?, ...}`; `version:44`, `coreVersion:4`.
- Per-mod override files `Default\mods\<MOD_ID>.json`: `{version, coreVersion, enabled?, options:{...}, seen?, lastModified (ms epoch), panelIndex}`. Examples:
  - `WAYPOINTS.json`: `options:{waypointsKeybind:"KEY_NONE", toggleWaypoints:"KEY_RBRACKET", addWaypoint:"KEY_NONE"}`.
  - `FREELOOK.json`: `options:{freelook:"KEY_V"}`; `ZOOM.json`: `options:{zoomKeybind:"KEY_LMENU"}`.
  - `AUTO_TEXT_HOTKEY.json`: nested `{ "1hotkey": {value:"/f rally", "1hotkey":{value:"KEY_MOUSE5"}}, "2hotkey": {value:"/spawn", "2hotkey":{value:"KEY_MOUSE4"}} }`.
- **Correction to prior note:** earlier summary claimed no `KEY_*` values in `Default\mods\*.json`; re-check shows 4 files carry `KEY_*` (`AUTO_TEXT_HOTKEY` 2, `FREELOOK` 1, `WAYPOINTS` 3, `ZOOM` 1). Controls are split: global `controls.json` for emote wheel/chat/waypoints, per-mod `options` for mod keybinds. Our config layer must support both.
- Default profile HUD coordinates (samples): `FPS position=topLeft x=-0.1 y=27.9 scale=1.05 textShadow=false background=false`; `CPS topLeft x=51.68 y=27.82 scale=1.09`; `ARMORSTATUS bottomRight x=0.5`; `COOLDOWNS bottomRight x=0.5 y=-96 enabled=false`; Arena PvP uses **absolute pixel coordinates** (`FPS x=94 y=19`; `CPS x=-1 y=56`; `KEYSTROKES x=-1 y=-1`; `COORDINATES x=37 y=95 mode=vertical showAxisLabels showDirection`) while Default uses a **named anchor + offset** model (`position: topLeft/bottomRight` + x/y). Two coordinate models coexist — profiles created pre/post editor migration. Colors serialize as ARGB ints plus `chroma` flag (e.g. `backgroundColor:{value:1543767044,chroma:true}`). `[LOCAL]`
- `panelIndex` is dense 1..N in profile `mods.json` (Default observed 1,2,3,4,5,7,8,9,10,11,14,15,16,17,26,33,57,58,61,62,81,84,86,88,89 — gaps where disabled mods were removed).

### 3.3 Launcher-side UX patterns observed (informational for parity, don't clone pixel-for-pixel) `[LOCAL][DOC]`
- Account switcher: sort "Recently used", "Alphabetical (A-Z)", "Alphabetical (Z-A)"; drag reorder accounts; "sign in needed" marker; remove every account supported (3.8.2).
- Friend list sort "newest"; friend requests/gift requests; gift inbox; profile sharing invite links with owner/collaborator roles (3.8.7); "Pin Version" / "Update All" for mods (3.8.8); color picker "Favorites" + eyedropper; waypoint modal sort alpha + export/import JSON (2.22.39 rewrite).
- Profile tabs in launcher (3.8.4+): overview + **Files** (view/edit configs, logs, crash reports) + **Options** (edit game settings/keybinds without launching); profile server list pings online counts.
- Newest UI bundles use chunked esbuild JS with i18n keys; strings can be scraped read-only from `%USERPROFILE%\.lunarclient\ui\<sha1>\static\*.js` — useful for matching labels, not for copying code.

### 3.4 Concrete gaps for parity
No public source documents Lunar's **HUD Editor** interactions (snap grid, numeric entry, multi-select, undo) in text; only option labels/coordinates. We must design our own editor UX; use observed data model (anchor+offset vs absolute, scale, per-element options) as the compatibility target. See §11.

---

## 4. Apollo — server integration modules, wire contract, options

### 4.1 Wire contract (verified `[GH]` protos + docs)

| Layer | Value |
|---|---|
| Protobuf plugin channel | `lunar:apollo` (serverbound + clientbound). Packets wrapped with protobuf `Any.pack(msg).toByteArray()`. |
| JSON plugin channel | `apollo:json` (UTF-8 JSON object, `@type`: `type.googleapis.com/lunarclient.apollo.<module>.v1.<Message>`, `request_id` UUID with `-` replaced or `+` accepted). Detection still uses `lunar:apollo` register. |
| Detection | Server `PlayerRegisterChannelEvent` for channel `lunar:apollo` (client registers channel on join when Apollo enabled/available). Client also registers `lunarclient:pm` + `lunar:apollo` + `apollo:json` present in local jar. |
| Handshake (client→server) | `lunarclient.apollo.player.v1.PlayerHandshakeMessage`: `minecraft_version` (`common.MinecraftVersion`), `lunar_client_version` (`common.LunarClientVersion`), `installed_mods` (deprecated `ModMessage{id,name,version,type: FABRIC_INTERNAL/FABRIC_EXTERNAL/FORGE_INTERNAL/FORGE_EXTERNAL}`), `embedded_checkout_support` (`OVERLAY`/`WINDOW`), `mod_status` map (deprecated). |
| World sync (server→client) | `lunarclient.apollo.player.v1.UpdatePlayerWorldMessage{world}` — send on register **and** `PlayerChangedWorldEvent`; "required for some modules". |
| Enabling/configuring modules | `OverrideConfigurableSettingsMessage{configurable_settings:[ConfigurableSettings{target oneof(b lunar_client_mod | b apollo_module), enable bool, properties map<string, google.protobuf.Value>}]}`. Used both to enable modules (with initial properties = Apollo `config.yml`) and to dynamically update mod settings/server rules. |
| Event timing rule | Do **not** send module packets on `PlayerJoinEvent`; wait for `ApolloRegisterPlayerEvent` (Apollo API) or channel registration (lightweight). |
| Java API lookup | `Apollo.getPlayerManager().hasSupport(uuid)`, `.getPlayer(uuid)` → `Optional<ApolloPlayer>`, `.getPlayers()`; `Apollo.getModuleManager().getModule(XModule.class)`; `Recipients.ofEveryone()`, `Recipients.of(collection)`. |
| Options API | `.get(option)`, `.get(apolloPlayer, option)`, `.getDirect(...)` → Optional, `.set(option, value)`, `.set(apolloPlayer, option, value)`; `null` removes override. Per-player option override shadows global until cleared. |
| Mod Status (private feature of `mod_setting`) | `modSettingModule.requestModStatus(apolloPlayer)` → paginated `ModStatusResponse{request_id, page, total_pages, mod_options:[ModOptionStatus{key, value}]}` listing options changed from default; `getStatus(apolloPlayer, option)` + live `ApolloUpdateModOptionEvent`; examples keys `waypoints.enabled`, `minimap.scale`, `fov.default_fov`. Requires approval. |
| Mods list (private-adjacent) | `InstalledModsRequest/Response` → `ModGroup{type, mods:[Mod{id,version}]}`; gated with the same Mod Status access. |
| Roundtrip request/reply | transfer `PingRequest/PingResponse` (`request_id`, `server_ips` → `PingData{server_ip,status:SUCCESS|TIMED_OUT,ping}`), `TransferRequest/PingResponse`/`TransferResponse{request_id, status:ACCEPTED|REJECTED}`; modsetting `InstalledModsResponse`, `ModStatusResponse`. JSON examples parse `@type` + `request_id`. |

### 4.2 Public modules (35 documented) and IDs

Docs list: Auto Text Hotkey, Beam, Border, Chat, Colored Fire, Combat, Cooldown, Entity, Glint, Glow, Height Limit, Hologram, Inventory, Limb, Marker, Mod Setting, Nametag, Nick Hider, Notification, PayNow, Packet Enrichment, Presence (Rich Presence), Saturation, Server Link, Server Rule, Staff Mod, Stopwatch, Team, Tebex, Title, TNT Countdown, Totem Counter, Transfer, Vignette, Waypoint. `[DOC]` Generated table with all option keys/defaults and per-namespace proto messages: `research/09/apollo-surface.md` (from `research/apollo/module-options.json` — **36 entries**, including private `cosmetic`, with ids `height_limit`, `marker`, `cosmetic`).

Module IDs used in `OverrideConfigurableSettingsMessage`/docs `APOLLO_MODULES` (33 listed in packet-util doc): `auto_text_hotkey, beam, border, chat, colored_fire, combat, cooldown, entity, glint, glow, hologram, inventory, limb, mod_setting, nametag, nick_hider, notification, pay_now, packet_enrichment, rich_presence, saturation, server_link, server_rule, staff_mod, stopwatch, team, tebex, title, tnt_countdown, totem_counter, transfer, vignette, waypoint`. **`heightlimit` and `marker` are documented modules but absent from the packet-util enable list** (likely always-on/derived modules or doc lag; `module-options.json` gives the id string as **`height_limit`**). The private `cosmetic` module also appears in `module-options.json` with id `cosmetic`. `[DOC][GH]`

Private: **`cosmetic`** module (`@RestrictedAccess`), **Mod Status** feature of `mod_setting`. Full per-module one-liner matrix saved to `research/09/apollo-surface.md`.

### 4.3 Exact proto shapes for our P0/P1 modules (`research/apollo/protos/lunarclient/apollo/...`) `[GH]`

- **beam** (`beam/v1/schema.proto`): `DisplayBeaconBeamMessage{id, color: Color{int32 color}, location: BlockLocation{world, sint32 x,y,z}}`; `RemoveBeaconBeamMessage{id}`; `ResetBeaconBeamsMessage{}`. Doc options: `.id`, `.color(java.awt.Color / ApolloColors / int RGB / hex decode)`, `.location(ApolloBlockLocation)`. Overlay: backports beacon beams to 1.7, renders through blocks. `[GH][DOC]`
- **border** (`border/v1/schema.proto`): `DisplayBorderMessage{id, world, cancel_entry, cancel_exit, can_shrink_or_expand, color, bounds: Cuboid2D{minX,minZ,maxX,maxZ}, int32 duration_ticks}`; `RemoveBorderMessage{id}`; `ResetBordersMessage{}`. **Only supported on 1.7–1.12** per doc. `duration_ticks` = expansion/shrink speed; `durationTicks(0)` default. `[GH][DOC]`
- **cooldown** (`cooldown/v1/schema.proto`): `DisplayCooldownMessage{name, duration: google.protobuf.Duration, icon: Icon, style: CooldownStyle{circle_start_color, circle_end_color, circle_edge_color, text_color}}`; `RemoveCooldownMessage{name}`; `ResetCooldownsMessage{}`. `Icon` oneof (`common/v1/icon.proto`): `ItemStackIcon{item_id | item_name, custom_model_data deprecated, Profile, CustomModelData, potion}` | `SimpleResourceLocationIcon{resource_location,size}` | `AdvancedResourceLocationIcon{resource_location,width,height,min_u,max_u,min_v,max_v}` | `ResourceLocationIcon{resource_location}`. Integrates with the client Cooldown mod. `[GH][DOC]`
- **notification** (`notification/v1/schema.proto`): `DisplayNotificationMessage{title (deprecated), description (deprecated), resource_location (deprecated), display_time: Duration, title_adventure_json_lines, description_adventure_json_lines, icon: Icon}`; `ResetNotificationsMessage{}`. Docs: notifications appear **upper right**; `titleComponent` char limit 15; missing icon → generic info icon; `title`/`description` deprecated since API 1.0.6 in favor of adventure components. `[GH][DOC]`
- **title** (`title/v1/schema.proto`): `DisplayTitleMessage{title_type: TITLE_TYPE_TITLE|TITLE_TYPE_SUBTITLE, message: Component (deprecated), scale, fade_in_time, display_time, fade_out_time, adventure_json_message, interpolation_scale, interpolation_rate}`; `ResetTitlesMessage{}`. Module option `title.clear-title-on-server-switch` bool default false. Backports 1.8 titles to 1.7. `[GH][DOC]`
- **team** (`team/v1/schema.proto`): `TeamMember{player_uuid: Uuid, player_display_name deprecated, location: Location{world,double x,y,z}, marker_color: Color, adventure_json_player_name}`; `UpdateTeamMembersMessage{members:[TeamMember]}`; `ResetTeamMembersMessage{}`. Drives Team View markers above teammates + Minimap + Direction HUD (per Spigot description). `[GH][DOC]`
- **staffmod** (`staffmod/v1/schema.proto`): enum `StaffMod{UNSPECIFIED, XRAY=1, BHOP=2, NAMETAGS=3}`; `EnableStaffModsMessage{staff_mods:[], enabled_by_default bool}`; `DisableStaffModsMessage{staff_mods:[]}`. `enabled_by_default: true` auto-enables, `false` unlocks and leaves toggle to player. BHop (`Jumps for you while you move and keeps your speed up in the air`), Nametags shows through walls + far + sneaking/invisible/team-hidden. `[GH][DOC]`
- **configurable** (`configurable/v1/schema.proto`): `ConfigurableSettings{oneof target: lunar_client_mod | apollo_module; bool enable; map<string, Value> properties}` + `OverrideConfigurableSettingsMessage{repeated ConfigurableSettings}`. This is the **"configurable" wire message** our earlier brief named; there is no module literally called "configurable" — it is the envelope for module enabling and per-server mod-setting overrides. `[GH]`
- **modsetting** (`modsetting/v1/schema.proto`): `InstalledModsRequest/Response`, `ModStatusRequest/Response`, `ModOptionStatus{key, value}`, `ModGroup{type, mods}`, `Mod{id, version}`. Requires private access for Mod Status; the module itself is public for applying option overrides. `[GH]`
- **stopwatch** (`stopwatch/v1/schema.proto`): `AddStopwatchMessage{id, name, reset_on_start, prevent_modification, hide_when_stopped, display_format, text_color, hud_position: HudPosition}`, `Remove/Start/Stop/ResetStopwatchMessage`, `ResetStopwatchesMessage`; timers: `AddTimerMessage{id, name, duration, loop, prevent_modification, in_game_notification, hide_when_stopped, display_format, title_text_adventure_json_lines, text_color, hud_position}`, `Remove/Start/Stop/ResetTimerMessage`, `ResetTimersMessage`. `[GH]`
- **serverrule** (no local proto file under `serverrule/`; options applied through `configurable` module properties — `[GH]` docs + packet-util): options with defaults: `competitive-game` false (popup prior to disconnecting), `competitive-commands` list default `["/server","/servers","/hub"]`, `disable-shaders` false, `disable-chunk-reloading` false (disables F3+A and Iris reload R), `disable-broadcasting` false (F6 twitch menu), `anti-portal-traps` true (open chat in nether portal), `override-brightness` false / `brightness` 50, `override-nametag-render-distance` false / `nametag-render-distance` 64, `override-max-chat-length` false / `max-chat-length` 256, `crystal-optimizer` false. Other module-level defaults from packet-util: `tnt_countdown.tnt-ticks` 80, `title.clear-title-on-server-switch` false, `totem_counter.disable-local-tracking` false, `waypoint.server-handles-waypoints` false, `combat.{disable-miss-penalty,disable-block-miss-penalty,allow-dig-and-use}` false, `colored_fire.persist-colors-on-unload` false, `packet_enrichment.player-{attack,chat-open,chat-close,use-item,use-item-bucket}.send-packet` false, `server_link.legacy-button-placement` `"NEW_ROW"`, `server_link.modern-button-placement` `"REPLACE_REPORT_BUGS"`.
- **transfer** (`transfer/v1/schema.proto`): `PingData{server_ip, status: UNSPECIFIED|SUCCESS|TIMED_OUT, ping int32}`, `PingRequest{request_id bytes, server_ips[]}`, `PingResponse{request_id, ping_data[]}`, `TransferRequest{request_id, server_ip}`, `TransferResponse{request_id, status: UNSPECIFIED|ACCEPTED|REJECTED}`.
- **cosmetic (PRIVATE)** (`cosmetic/v1/schema.proto`): `EquipNpcCosmeticsMessage{npc_uuid: Uuid, cosmetics:[Cosmetic], copy_local_cosmetics bool}`, `UnequipNpcCosmeticsMessage{npc_uuid, cosmetic_ids:[int32]}`, `ResetNpcCosmeticsMessage{npc_uuid}`; `Cosmetic{int32 id, oneof options: HatOptions{show_over_helmet, show_over_skin_layer, float height_offset} | CloakOptions{use_cloth_physics} | PetOptions{flip_shoulder} | BodyOptions{show_over_chestplate, show_over_leggings, show_over_boots}}`; `StartNpcEmoteMessage{npc_uuid, Emote{int32 id, int32 metadata}}`, `StopNpcEmoteMessage{npc_uuid}`, `ResetNpcEmotesMessage{}`; `DisplaySprayMessage{int32 spray_id, BlockLocation location, Direction facing, float rotation, Duration duration}`, `RemoveSprayMessage{spray_id, location}`, `ResetSpraysMessage{}`. **Rule: NPC UUIDs must have least-significant bits = 0 (`new UUID(msb, 0L)`); client rejects otherwise.** Doc examples use real cosmetic ids 434, 3654, 5095 (PetOptions flipShoulder), 3 (CloakOptions cloth physics), 3977. Access: contact `apollo@lunarclient.com` with server name/domain, modules needed, use-case; "not currently granting broad access". `[GH]`
- **events** (`docs/developers/events.mdx`): Bukkit-style listener; available events: `ApolloRegisterPlayerEvent`, `ApolloUnregisterPlayerEvent`, `ApolloPlayerHandshakeEvent` (carries Minecraft version, Lunar Client version, installed mods, embedded checkout support), `ApolloReceivePacketEvent`, `ApolloSendPacketEvent`, `ApolloUpdateOptionEvent`, `ApolloUpdateModOptionEvent`, `ApolloPlayerChatCloseEvent`, `ApolloPlayerChatOpenEvent`, `ApolloPlayerInventoryCloseEvent`, `ApolloPlayerInventoryOpenEvent`, `ApolloPlayerAttackEvent`, `ApolloPlayerUseItemEvent`, `ApolloPlayerUseItemBucketEvent`. `[DOC]`

### 4.4 Option / mod-setting datasets already vendored
`research/apollo/mod-options.json` (262,013 B), `mod-options-full.json` (378,296 B), `mod-options.docs.json` (128,340 B), `module-options.json` (13,547 B), `catalog.json` (196,983 B), `fixtures.json` (11,599 B) — cover the mod-setting keys available for server override (`mods.yml`), generated from docs. `server-owners/config.mdx` says `config.yml` is generated with examples/comments; `mods.yml` has no generated comments and requires per-mod docs; settings in mods.yml override mod options for players while on the server and revert on leave. `[GH][DOC]`

### 4.5 Server-owner module restrictions
- `border`, `title`, `beam`, `hologram`, `stopwatch`, `colored_fire` etc. backport newer features to 1.7 / older versions — all documented modules exist across supported MC versions; `border` doc explicitly says **only supported for 1.7–1.12**. `[DOC]`
- `server_link` placement options for legacy (1.8) vs modern button rows; `packet_enrichment` improves serverbound info (attack/chat open-close/use item/inventory).
- Private modules/features restricted by Lunar approval; mod status API moves in 1.3.0 partly to private.

### 4.6 Community ecosystem
- **LunarSkript** (`github.com/al3xwarrior/LunarSkript`, Skript 2.9.2 add-on: beams, staff mods, notifications, nametags; Spigot resource 119449). `[REPORTED]`
- Apollo plugin listings: Spigot resource `[API] Apollo` id 116331 (1.3.0, tested 1.7–26.3), Modrinth `lunar-client-apollo` (1.19–26.3, Bukkit/Bungee/Folia/Paper/Spigot/Velocity). `[DOC]`
- No other actively maintained OSS Apollo plugins found via GitHub repo search (queries for "Apollo Lunar Client plugin" return 0; GitHub code search requires auth and was not used). `[GH][UNVERIFIED]`

---

## 5. Endpoints, CDNs, GitHub orgs, launcher internals

### 5.1 Live endpoint probe ledger (2026-12-18 UTC) `[LIVE]`

| URL | Status | Notes |
|---|---|---|
| `https://api.lunarclientprod.com/launcher/metadata/versions/lunar` | 200 | 53,560 B; saved to `research/09/lunar-versions-live-2026-12-18.json` |
| `https://servermappings.lunarclientcdn.com/servers.json` | 200 | 5,136,924 B (~5.1 MB) |
| `https://status-api.lunarclient.com/services` | 200 | 372 B, `lastUpdated` 2026-12-18T01:28:35Z (earlier fetch) |
| `https://repo.lunarclient.dev/com/lunarclient/apollo-protos/maven-metadata.xml` | 200 | 1,140 B; latest 0.2.10 |
| `https://www.lunarclient.com/changelog` (+ `lunarclient.com/changelog`) | 200 | 1,447,945 B Webflow page; full entries embedded in listing JSON; per-slug URLs 404 |
| `https://lunarclient.dev/apollo/downloads` | 200 | 378,551 B |
| `https://lunarclient.dev/changelog` | connection closed | Not a live page |
| `https://launcher-releases.lunarclientprod.com/master/latest.yml` | 404 | Generic feed path is `<hash>`, not yml |
| `https://api.lunarclient.com/` | DNS dead | No Wayback snapshot returned |
| Wayback: `www.lunarclient.com/changelog` | snapshot `20261207213139` | For history |
| Wayback: `api.ashcon.app/mojang/v2/user/Notch` | snapshot `20260913162314` | Prior desk noted API dead 2025-06-23; snapshot exists but check payload before using |

### 5.2 Endpoint catalogue (consolidated from local app.asar + jar + live docs)

**Launcher API root** `https://api.lunarclient${dev?dev:prod}.com` (`LAUNCHER_API_ROOT` env override; dev host `api.lunarclientdev.com` reachable via `lunarclient://set-setting?id=dev-services&value=true` per bikini). Base `${root}/launcher`:
`/launch` (POST `{version, releaseId, branch, args, module, canary_preference, profile:{id,name,modrinth?}}`), `/launch/licenses`, `/launch/standalone-mods`, `/launch/vanilla`, `/log-upload`, `/metadata/crash-classifications`, `/metadata/layout`, `/metadata/misc`, `/metadata/radio`, `/metadata/versions/{lunar,vanilla,badlion}`, `/moderation/nsfw`, `/server/{n}`, `/servers`. `GET /metadata/{misc,layout}` without body returned 400 in our probes. `[LOCAL][LIVE]`

**Other hosts seen in app.asar** `[LOCAL]`: `thirdpartycache.lunarclientprod.com` (Hypixel cache paths, see jar), `launcher-releases.lunarclientprod.com`, `launcherimages.lunarclientcdn.com` (cdns-images for version art), `musicassets.lunarclientprod.com` (jams covers/files), `img-proxy.lunarclient.com`, `servermappings.lunarclientcdn.com/{logos,backgrounds}/`, `skins.mcstats.com/{badge,body/front,bust,face,face/steve}`, `skycrypt-embed.lunarclient.com/stats/`, `store.lunarclient.com`, `support.lunarclient.com`, `analytics.lunarclientprod.com`, `api.klipy.com` (GIF search), `api.mcsrranked.co`, `lunarclient.dev/apollo/...`, `advent.lunarclient.com/calendar`, `medal.tv/lunar`, Sentry DSN `o923049.ingest.sentry.io/4506297740296192`, auth WS `wss://authenticator.lunarclientprod.com/launcher-v3` (and `lunarclientdev.com`).

**In `lunar.jar`** `[LOCAL]`: `api.lunarclientprod.com/game/skyblock/lowest-bins`; `thirdpartycache.lunarclientprod.com/hypixel/{skyblock/profile, ursa-minor/player, ursa-minor/v2/{items,bazaar,garden,election,profiles}}`; `ffmpeg-releases.lunarclientprod.com/%s/ffmpeg-%s-%s.zip`; `rewind.lunarclientcdn.com/music/`; `textures.lunarclientcdn.com/file/`; `api.styngr.com/api` + `stg.api.styngr.com` (Styngr radio); `analytics.lunarclient{dev,prod}.com`; `lunarclient.dev/apollo/downloads`; `lunarclient.dev/apollo/server-owners/config`; `store.lunarclient.com/{category/coins,checkout/instant,gift-gauntlet,request/}`. `com.lunarclient.Constants`: `HYPIXEL_PROFILES_URL`, `_GARDEN_URL`, `_MAYOR_URL` (`.../ursa-minor/v2/election`), `_PLAYER_URL`, `_ITEMS_URL`, `_PROFILE_URL`. `com.lunarclient.apollo.api.ApiServiceType` enum: `API("api.lunarclientprod.com/apollo/")`, `ANALYTICS("analytics.lunarclientprod.com/apollo/")` (javap -c verified). `[LOCAL]`

**Jar channel strings observed** (extracted via rg on extracted classes): `lunar:apollo`, `apollo:json`, `lunarclient:pm`, `lunar:empty`, `lunar:feature-apollo`, `lunar:dev_cosmetics`, plus resource refs `lunar:emotes/models/entity/...`, `lunar:font/emoji_0..7.png`, `lunar:profanity/profanity_filter.json`, `lunar:hypixel/bedwars_levels_format.json`, `lunar:data/hypixel/autocomplete.json`, `lunar:sound/{heartbeat,voice_up}.ogg`, `lunar:dynamic/alpha_glint_texture`, `lunar:bedwars_coloured_beds/`. `[LOCAL]`

**Launcher log asset server**: WebSocket push service with 44 registered handlers (`push/consts.ts`, `push/conversation/types.ts`, etc.) used for live conversations/friends/notifications; `No reconnect JWT available, going to Authenticator` shows JWT-gated reconnect. `[LOCAL]`

### 5.3 GitHub org `LunarClient` (live 2026-12-17/18) `[GH]`
- `ServerMappings` — pushed 2026-12-17T22:56Z, 219★, MIT; data JSON at `https://servermappings.lunarclientcdn.com/servers.json` (1,499 entries, 5.1 MB per prior desk; HTTP 200 re-verified).
- `Apollo` — pushed 2026-12-16, 146★, MIT; latest tag `v1.3.0` (2026-10-14); release assets bukkit/bungee/folia/minestom/velocity jars.
- `ReplayModMixins` — MIT; `WebCore` (LGPL-2.1, WebKit fork), `WebCore-deps`, `lunarclient.dev` (markdown source of dev site), `Lorenz` (MIT JVM deobfuscation mappings), `Mercury` (EPL-2.0 remapping framework), `Configurate` fork, `molangkit` (MIT), `BukkitImpl` (legacy API).
- Community mapping projects: `uranometrical/solstice` (CC0-1.0, Lunar Client mappings, 2022), `SleepyFish-YT/SimpleInjectionClientBase` (14★, injectable base using lunar mappings, pushed 2026-07-03), `DumbDev69420/LunarExpansion` (2024), `Tuchan/ServerMappingsRaycast`, `tjorgef/JustServerMappings`.
- `mx1thew/OpenLunar` (created/pushed 2026-12-16, 0 KB, empty) — **not** evidence of an OpenLunar client; `Binhpham151412/openlunar` is an unrelated Vietnamese lunar-calendar web app. Treat "OpenLunar keeps 1.8.9 vanilla brand" from prior desk as **unsupported** until a real source is found.

---

## 6. Server-side / community detection intel & data APIs

### 6.1 Official client-brand spec (`lunarclient.dev/client-brand`, live docs) `[DOC]`
- Brand is **comma-delimited list** of identifiers; first is always `lunarclient:<VERSION>`, others may follow for other mod loaders/context (example `lunarclient:<VERSION>,fabric`).
- **Format change on 1 Dec 2025**: sent as a single string `lunarclient:<VERSION>` to align with Fabric/Forge.
- Version format not guaranteed; usually `v<MAJOR>.<MINOR>.<PATCH>-<RELEASE YEAR><RELEASE WEEK>` (e.g. `v2.12.0-2349` = build week 49 of 2023). Visible on F3 and window title and brand.
- Official warning: "not a cryptographically secure detection method" — spoofable. Apollo player detection (`lunar:apollo` registration / handshake) is the stronger channel.

### 6.2 Third-party detection plugins `[REPORTED]`
- **AntiMode** (Pixel Masters / `docs.nexguard.cloud`): Paper/Folia 1.21.4+, Java 21; 13+ vectors: brand (`minecraft:brand`, default safe-brands include `lunarclient`), registered plugin channels (`suspicious-prefixes`: fml:, forge:, fabric:, optifine:, iris:, xaero:, journeymap:, worlddownloader:, litematica:, liquidbounce:, meteor:, wurst:, etc.), active payload probes, translation probes, VPN reputation APIs, TCP fingerprint, **"Client API" passive reads of LabyMod/Lunar/Badlion/Feather handshakes**, anti-spoof scoring. Its client-api.lunar description says "Active modules from brand string format" — **inaccurate post-Dec 2025** (brand no longer lists mods), likely stale doc. `[REPORTED]`
- **Wraith** (lonedev.gitbook.io/wraith): `clients-config.yml` → `LunarClient` block: brands list `lunarclient^`, `LunarClient`, `Lunar-Client`; channels list `lunarclient:pm`; per-mod flags (`replaymod`, `one_seven_visuals`, `fps`, `cps`, `skyblockAddons`, `toggleSneak`, `zoom`, `hypixel_mod`, ...) block only selected Lunar mods (v1.8 era mod list; note `cps:false` means off). `[REPORTED]`
- **ClientSentinel** (BuiltByBit id 132539): configurable brand/channel rules across Bukkit/Paper/Bungee/Velocity.
- Practical model for our own Apollo implementation: exposing `lunar:apollo` + replying to `lunar:apollo` with Apollo packets makes us eligible for Apollo plugin/server detection; exposing brand `lunarclient:<ourVersion>` is spoofable and only useful for servers that whitelist/block brands. Prior decision to probe register payload `lunar:apollo\0apollo:json\0lunarclient:pm` remains P0.

### 6.3 Data APIs (consolidated)
- `servermappings.lunarclientcdn.com/servers.json` (200, 5.1 MB) — server logos/backgrounds under same CDN; ServerMappings repo MIT.
- `status-api.lunarclient.com/services` (200, 372 B) — status banner feed.
- Hypixel cache: `thirdpartycache.lunarclientprod.com/hypixel/ursa-minor/v2/{profiles,garden,election,items,bazaar}` + `/ursa-minor/player`, `/skyblock/profile`; live in jar constants; no auth visible in URL (server-side cache). `[LOCAL]`
- `api.lunarclientprod.com/game/skyblock/lowest-bins`.
- `advent.lunarclient.com/calendar` (Advent Calendar runtime endpoint), `store.lunarclient.com`, `skycrypt-embed.lunarclient.com/stats/`, `skins.mcstats.com`.
- Third-party APIs embedded: `api.mcsrranked.co` (MCSR ranked), `api.klipy.com` (GIF search), `api.styngr.com` (radio).
- Hypixel official v2 requires `API-Key` and policy forbids bundling keys in public mods (prior desk).

---

## 7. Public security / RE research on Lunar

### 7.1 May 2026 audit — "lunar client — 1-click RCE from any website (and 30 other things, plus the infrastructure)" (bikini, 2026-05-02) `[REPORTED]`
Tested build: Lunar Client `v3.6.7-ow` (build 10034), Electron 37.7.0 (Chromium 138, 17 known CVEs), Overwolf channel, game = `javaw.exe` + Ultralight SDK 1.4.0 (WebKit frozen Safari 16.4.1 / AppleWebKit 615.1.18.100.1, April 2023).

Headline findings (all publicly documented by the author):
1. **Deeplink RCE**: `lunarclient://set-setting?id=pre-launch-command&value=PAYLOAD` set any of ~80 settings, incl. `pre-launch-command`, `post-exit-command`, `wrapper-command` (run through `cmd.exe /c` / `/bin/sh -c`); persisted, fires on next launch. `jvm-args`, `environment-variables` gave DLL injection/env shenanigans. No origin check/rate limit.
2. **`.lcpack` profile import path traversal** (`path.join(modsDir, entry.replace("overrides/mods/",""))`) → arbitrary write incl. Startup folder and launcher preload `dist-electron/preload/launcher/index.js` → persistent RCE.
3. **`game-directory` UNC injection**: `lunarclient://set-setting?id=game-directory&value=\\attacker\share` triggered NTLMv2 hash leak on the `writeFileSync` validation and (if write succeeds) loaded game data/mods over SMB.
4. **Unauthenticated Ultralight Remote Inspector on 0.0.0.0:9222** (`ulStartRemoteInspectorServer()`), exported `ulViewEvaluateScript/LoadURL/LoadHTML`; DevToolsActivePort in `%APPDATA%/lunarclient/`. Same-WiFi JS execution inside game process.
5. **9+ unpatched WebKit CVEs** in Ultralight 1.4.0 (CVE-2023-32373, -32409, -32439, -37450, -41993, -42917, -23222, -28204, -42916; etc.).
6. **CVE-2023-4863 (libwebp) in `webp-imageio64.dll`** (PE timestamp 2020-04-22), used for 2,500+ cosmetic webps, emote textures, launcher UI assets, GeckoLib textures loaded via JNI.
7. **Electron window config**: every BrowserWindow `sandbox:false, nodeIntegration:true`; Overwolf checkout additionally `contextIsolation:false`, postMessage `domain:"*"`, loads PayNow/Tebex iframes → any origin postMessage → Node → RCE.
8. **Embedded-browser deeplink forwarding bypass** (`openExternalLink` forwards `lunarclient://` before initiator check; whitelisted `minecraftbestservers.com` / `crafty.gg` XSS could open deeplinks without protocol prompt).
9. **Game IPC WebSocket on 127.0.0.1:28190**: `verifyClient: cb(true)`, "handshake" = base64 protobuf of `launchId, processId, installationId` (installation-id plaintext in `~/.lunarclient/launcher-cache/installation-id`, other two on javaw command line). RPC services listed: BrowserService (`OpenUrl` FORCE_EMBEDDED, `javascript:`, `file://`, `data:`), ChatService (`ReceiveMessage` spoof), LaunchService (`LaunchGame` with attacker server IP), AuthService, PayNowService/TebexService (`Open*JsCheckout`), LocationService, PromotionService, StyngrRadioService; pushes `PlayServerPush`, `ExitGamePush`, `SendChatPush`, `FocusGamePush`. PoC `gameipc_full_exploit.py`.
10. **`settings:set` IPC bypassed deeplink whitelist**; `window.lunar` preload exposed `setPreLaunchCommand/setWrapperCommand/setPostExitCommand/setEnvironmentVariables/setJvmArguments`, `executeDeeplink`, `openExternalLink`, `openDevTools`, `launchGame`, `auth.*`, raw IPC to 236 channels; `window.electron.redux.getStoreState()`, clipboard read.
11. **SSO token theft via `wrapped` route** (`forceTokenAppend:true`; trusted SSO list incl. `moonsworthllc.workers.dev` claimable) and `overrideUrl` leaking UUID/username/auth context.
12. **Access token on javaw command line** (`--accessToken`, `--uuid`, `--username`, `--xuid`, `--installationId`, `--launchId`, `--canaryToken`); 24 h lifetime; also `.lunarclient/settings/game/accounts.json` plaintext JWTs (same file we observed locally).
13. **Modpack path traversal** via Modrinth `.mrpack` / CurseForge (`path.replace(/^mods\//,"")` then `path.join` resolves `../`), triggerable via `lunarclient://modpack?modrinthProjectId=...`.
14. **Stored XSS in alert banner** (`layout` metadata `transformAlert` + `dangerouslySetInnerHTML`), no sanitization.
15. Smaller: 86+ remotely modifiable settings; 35 DLL hijack paths (`%TEMP%\jna-*`, `~/.lunarclient/offline/multiver/natives/`); `dump-redux`, `upload-logs`, `close-game` deeplinks; `dev-services` toggle to dev API; outdated socket.io-client 2.5.0; CSP bypass via `sentry-ipc`; `webSecurity` conditional on `isPackaged`; leaked CI creds in `@lunarclient/bsdiff-node` (`gha-creds-...json`, GCP Workload Identity pool); `-XX:+DisableAttachMechanism` bypassable via Frida.
16. **Infrastructure**: dangling `dtapp.lunarclient.com` (Cloudflare CNAME) referenced in launcher metadata video player; unauthenticated `POST api.lunarclientprod.com/store/basket/create` with `X-Basket-Ident` as only auth (basket create/IDOR/user enumeration/IP spoof in payload); verbose Next.js Server Action errors on `store.lunarclient.com`.
17. Ruled out by author: chat XSS→RCE, `autoJoinServerIp` command injection, certificate bypass.
18. **Vendor response**: "Most of the criticals were patched within ~72 hours of disclosure"; as of writing, deeplink RCE, SSO theft, `.lcpack` traversal, most obvious dangling subdomain fixed; port 9222, IPC handshake, WebKit version, basket API auth, command-line token model listed as **still open at publication time**. `[REPORTED]` (Not re-tested by this desk — do not probe third-party infra; local launcher is far newer 3.8.9 vs tested 3.6.7.)

### 7.2 November 2026 ecosystem-wide issues affecting Lunar users `[REPORTED][DOC]`
- **Minecraft2Shell** (public PoC `github.com/bikini/minecraft2shell`, 2026-11-22): resource-pack TrueType font hinting → FreeType OOB write → RCE. Root bug FreeType #1419, fixed in FreeType 2.15.0 (2026-10-12), no Minecraft-specific CVE, underlying bug same as Firefox CVE-2026-10701. Affects MC ≥ 1.20.5 (FreeType); 1.20.4 and older unaffected (stb_truetype). Mojang patched 26.1–26.4 via metadata override `lwjgl-freetype 3.4.3-mojang-2.15.0` / `3.4.1-mojang-2.15.0.3` on 2026-11-24; 1.20.5–1.21.11 remained on FreeType 2.13.2 with exploit not demonstrated (secondary bug #1403). **Lunar fixed in Game 2.23.22, published 2026-11-24** (changelog: "Fixed the recently disclosed Minecraft Resource Pack vulnerability"). `[DOC][REPORTED]`
- **Java4Shell (CVE-2026-114938)**, disclosed 2026-11-17: OpenJDK AVX-512 Base64 decoder heap out-of-bounds write on specific x86-64 CPUs. **Lunar 2.23.20 (changelog line dated ~11-18, "Fixed the recently disclosed Java vulnerability immediately after it was made public")** — timing matches; Lunar does not name the CVE in the changelog. Mark linkage `[UNVERIFIED]` (high confidence by date). Corroborated by Loginsoft advisory listing Java4Shell date/description. `[REPORTED]`
- Earlier Lunar security-relevant changelog lines: 2.22.27 (server links opening unsafe file paths/system shortcuts?), 2.22.20 (Rewind clickable chat events not executed in recordings), Launcher 3.7.13 (warn on suspicious third-party content), Launcher 3.8.6 (Sensitive Mode console hiding tokens/usernames — verify exact line in changelog before quoting), 3.8.0 Hide IP Addresses option, Launcher 3.6.x era. `[DOC][UNVERIFIED for 3.7.13/3.8.6 exact wording]`

### 7.3 RE tooling / mappings in the open
- `LunarClient/Lorenz` (MIT JVM deobf mappings) + `Mercury` (EPL-2.0 remapping).
- Community: `uranometrical/solstice` (CC0, Lunar mappings 2022), `SimpleInjectionClientBase` (2026-07, uses Lunar mappings), `DumbDev69420/LunarExpansion` (2024, Ghost client injection into Lunar 1.21), `lcqt` (Nilsen84 — referenced in local `metadata_fallback.json` Sentry filters as `io.github.nilsen84.lcqt.cosmetics.Proxy`, `lcqt_getMethod`, `lcqt-*`; a known Lunar Qt/UI library/mod — not a Lunar repo). `[GH][LOCAL]`

---

## 8. Contradictions and corrections vs earlier research

1. **`jit_index` path**: earlier guess `jit/assets/lunar-jit/...` (or under `cosmetics/`) was wrong. Actual file: `%USERPROFILE%\.lunarclient\textures\assets\lunar\jit_index` (1,695,880 B, text manifest `path sha1 size mtime`). `[LOCAL]`
2. **Keybinds in `Default\mods\*.json`**: earlier note said no `KEY_*` values there; four files (`AUTO_TEXT_HOTKEY`, `FREELOOK`, `WAYPOINTS`, `ZOOM`) do contain `KEY_*` options. Keybinds live in **both** per-profile `controls.json` (emote wheel/chat/waypoints toggles) and per-mod option files. `[LOCAL]`
3. **Launcher metadata shape drift**: local cached `lunar-versions.json` (written 17:35) has wrapper `{format, launcherVersion, apiBase, scope, data}` and `data.subversionAssets`; live `GET /launcher/metadata/versions/lunar` (200, 53,560 B) returns `{launchResolution, branchReset, versions, recommendedLibraries}` directly with no wrapper/`subversionAssets`. Any parser must accept both shapes (or read `data ?? root`). `[LIVE][LOCAL]`
4. **`latest.yml` updater**: electron-updater feed is generic with a SHA256 path (`.../master/6e18b5a4...`); `latest.yml` 404 is expected, not an outage. `[LOCAL][LIVE]`
5. **OpenLunar/brand claim**: "OpenLunar keeps vanilla brand on 1.8.9" has no supporting public source; searches for OpenLunar resolve to an unrelated calendar app or empty repos. Official doc says brand is `lunarclient:<VERSION>` since 2025-12-01. Status: `[UNVERIFIED]`, do not bank.
6. **Apollo 1.3.0 dates**: GitHub release `v1.3.0` published 2026-10-14T20:20Z; Spigot update post dated 2026-11-17; Modrinth "updated 27 days ago" (~mid-Nov). Code commit "Version 1.3.0" dated 2026-10-16. Treat 1.3.0 as **October code, mid-November listings**; no API break implied. `[GH][DOC]`
7. **Apollo docs version drift**: Maven setup page shows `apollo-protos 0.2.7` while Maven metadata live shows `0.2.10`; triggers `apollo-extra-adventure4` (Adventure 4; older docs named `apollo-extra-adventure`). `[DOC][LIVE]`
8. **Apollo module counts**: docs public list = 35 names; packet-util `APOLLO_MODULES` = 33 (missing `heightlimit`, `marker`); proto archive additionally has private `cosmetic`. None of this contradicts our build target list but our README shouldn't say "33 public modules" without noting the 35-name doc list. `[GH][DOC]`
9. **"configurable" module**: no standalone `configurable` module in docs; `ConfigurableSettings`/`OverrideConfigurableSettingsMessage` is the shared envelope used for enabling modules and applying `mod_setting`/`server_rule`-style properties. Build the envelope, not a tenth module. `[GH]`
10. **Lunar FAQ is stale** (claims no mods on 1.8/1.12, versions only up to 1.21) vs live metadata/recaps (Forge mods on 1.8.9/1.12.2 since Sept 2026; MC 26.x supported). Prefer live metadata + changelog. `[DOC]`
11. **`lunarclient.dev/changelog` is dead** (connection closed); public changelog is `lunarclient.com/changelog` (Webflow). `[LIVE]`
12. **Update `lunarclient.dev/apollo/downloads` 200 OK** but not parsed for direct jar hrefs this sweep (page 378 KB). Minor gap.

---

## 9. Decisions impact (what this changes for `ojbs`)

- **Own cosmetics renderer:** adopt Bedrock-1.12-geometry + 1.8-animation shape natively; add `gek` descriptor (type/attached_bone/state machine/transformations) — our own art/config can mirror the *schema* with fresh assets. Implement the Molang subset observed in real assets: math functions + `q.` + `v./t.` + `c.*` env + `lunar.*` user functions, using molangkit (MIT) as the semantic reference or a clean Rust/Java port. Support `state_machine.molang` (`plays_when`, transitions) and `single`. `attached_bone: SHOULDER|NECK?|HEAD|NONE` mapping matters (57/83 cached use SHOULDER, 18 NONE, 3 HEAD).
- **Emotes:** `.bobj` (Blender 2.79 BOBJ: geometry + `an/ao/ag/kf` BEZIER tracks) is the emote format and `emotes.json` is its index; our own emote system can use skeletal keyframe clips in JSON/glTF-equivalent, with `lunar:emotes/models/entity/*.bobj` showing player armatures are client-side. If we want to parse real `.bobj` for compatibility tests, write a small parser from the exporter README (don't copy GPL add-on code).
- **Cosmetic slots & rules:** use `compat.json`'s 24-slot table, limits (pet 2, gadget 2, held items per material) and 10 category presets as our own config's vocabulary. Locker UI needs tabs Cosmetics / Emotes / Outfits (Fits) / Sprays / Nametag / Skin Changer / Jams; sort "Equipped first / New first / favorite"; search; filters; "Create new outfit".
- **Apollo build order:** envelope first (`ConfigurableSettings` on `lunar:apollo`), then modules by cheap value: `beam` (trivial), `border` (1.7–1.12 only, straight cuboid2D), `notification` (Icon oneof + Adventure JSON lines), `cooldown` (Duration + Icon + style colors), `title` (backport), `team` (TeamMember + marker_color), `staffmod` (enum), then `modsetting` overrides and the private-shaped **cosmetic** module (NPC cosmetics/emotes/sprays) as our differentiator — our own server can implement the exact wire shape even without Lunar's approval; Lunar clients will only honor it if our server is approved, so treat it as our **own client's** feature and optionally attempt approval via `apollo@lunarclient.com`.
- **World sync:** always send `UpdatePlayerWorldMessage` on register and world change; wait for channel registration before module packets; send enable-blob with properties in one `OverrideConfigurableSettingsMessage`.
- **Detection honesty:** our client can register `lunar:apollo`/`apollo:json` + brand `lunarclient:<version>`; it will look like Lunar to plugins. Keep branded as our own project in user-facing docs (no misrepresentation), but protocol-level compatibility is the goal.

---

## 10. Sources (with dates / status)

**Lunar official docs & web** `[DOC]`
- `https://www.lunarclient.com/changelog` (200, 2026-12-18; 100 entries; latest 2.23.41, launcher 3.8.8; unpublished 3.8.9 metadata)
- `https://www.lunarclient.com/news/lunar-client-monthly-recap-november-2026` (200, 2026-12-18; multi-instancing, Mission Control Content tab, server statistics tab, Nametag Editor in Skin Changer, Store in launcher, Gift Gauntlet)
- `https://www.lunarclient.com/news/lunar-client-monthly-recap-september-2026` (Forge mod loading 1.8.9/1.12.2; 26.3 day-one)
- `https://lunarclient.dev/client-brand` (brand format; 2025-12-01 change)
- `https://lunarclient.dev/apollo/developers/*` and `.../modules/*`, `.../private-modules/*`, `.../lightweight/{json,protobuf}/*` (fetched to `%TEMP%\apollo-docs`, 28+ files; raw `docs/developers/private-modules/cosmetic.mdx`)
- `https://lunarclient.dev/apollo/downloads` (200, 378,551 B), `https://lunarclient.dev/maven-repository`
- `https://support.lunarclient.com/sitemap.xml` (40 URLs), `.../solutions/how-to-fix-fps-issues-in-lunar-client` (OptiFine/1.8.9 grouping)
- `https://www.lunarclient.com/faq`, `.../features` (via search cache; flagged stale)
- `https://www.spigotmc.org/resources/api-apollo.116331/` (1.3.0, 2026-11-17 update notes) and Modrinth `lunar-client-apollo`
- `https://status-api.lunarclient.com/services` (200, lastUpdated 2026-12-18T01:28:35Z)

**GitHub / registries** `[GH]`
- `LunarClient/Apollo` tree sha `6aea5f9a21c7406deb33631304c33dc1e126a5b3` (1,328 paths, `%TEMP%\apollo-tree.json`), releases API (`v1.3.0` 2026-10-14T20:20:13Z), docs `private-modules.mdx` + `cosmetic.mdx`
- `LunarClient/molangkit` tree sha `26acb3d2d90fdbe93d9ea2a22c9584c22dfeace1` (117 paths); raw files `build.gradle`, `gradle.properties`, `CompileConstants.java`, `ConstantFunctions.java`, `Keyword.java`, `TokenType.java`, `VariableFlavor.java`, `Molang.java`, `ExecutionContext.java`, `changelog.txt` (note: changelog.txt is the Forge MDK changelog, not molangkit's own)
- `LunarClient/ServerMappings`, `LunarClient/Lorenz`, `LunarClient/Mercury`, `LunarClient/WebCore`, `LunarClient/lunarclient.dev`, `LunarClient/BukkitImpl`
- `mchorse/io_export_bobj` README
- Repo search: `JannisX11/MolangJS` (MIT), `bridge-core/molang` (MIT), `unnamed/mocha` (MIT), `Ocelot5836/molang-compiler` (MIT), `ConcreteMC/Alex` (MPL-2.0), `uranometrical/solstice` (CC0), `SleepyFish-YT/SimpleInjectionClientBase`, `al3xwarrior/LunarSkript`
- `https://buf.build/lunarclient/apollo/archive/main.zip` (prior desk), `https://repo.lunarclient.dev/com/lunarclient/apollo-protos/maven-metadata.xml` (200, 0.2.10)

**Security / community** `[REPORTED]`
- `https://bikini.github.io/blog/2026-05-02-lunar-client/` (fetched full 2026-12-18)
- `https://wurst.wiki/minecraft2shell` (updated 2026-11-26); NewsMinecraft, Cyber Kendra, CraftControl, Loginsoft, minecraft.pl articles (Nov 24–Dec 10, 2026); `github.com/bikini/minecraft2shell` (referenced)
- `docs.nexguard.cloud` AntiMode docs; `pixelmasters.eu/docs/antimode`; `lonedev.gitbook.io/wraith/.../block-lunarclient-mods`; BuiltByBit ClientSentinel 132539
- `https://minecraft.pl/en/wiki/launchery/lunar-client` (2026-10-20)

**Local read-only artifacts** `[LOCAL]` — `%LOCALAPPDATA%\Programs\Lunar Client\resources\app.asar`, `app-update.yml`; `%LOCALAPPDATA%\lunarclient-updater\pending\*`; `%USERPROFILE%\.lunarclient\settings\{launcher.json,cache.json,game\*}`; `textures\assets\lunar\*`; `jit\assets\lunar-jit\cosmetics\*`; `ui\871bdc42...\static\*`; `launcher-cache\metadata\*`; `offline\multiver\*`; `logs\launcher\main.log`; extracted `lunar.jar` (20,892 files) in temp (`%TEMP%\lc-jar-x`); `lunar-lang.jar` en_US in `%TEMP%\lc-lang-en`; `%TEMP%\lc-changelog-text.txt`.

---

## 11. Gaps still not found

- **Launcher 3.8.9 changelog body** — entry exists but `published:false`; per-slug page 404; no mirror found. Only version/date/asset facts known.
- **Official 1.8.9-specific brand string verification** for current builds — doc gives format generically; we did not run the game under a packet capture this sweep. Probe: join local test server, dump `minecraft:brand` + registered channels in 1.8.9 (`lunarclient:pm`? `lunar:apollo`? `apollo:json`? `lunarclient:<version>`?).
- **Apollo module-id registry** — docs list 35 public names, packet-util `APOLLO_MODULES` lists 33, and `research/apollo/module-options.json` has 36 entries including the private `cosmetic` module and id `height_limit` (docs name "Height Limit") alongside `marker`. Exact enable strings for every version of the module registry should be re-checked against the live docs list at build time (see `research/09/apollo-surface.md` for the generated table + proto message inventory per namespace).
- **HUD Editor interaction mechanics** (grid snapping, numeric editing, multi-select, keyboard shortcuts, anchor/absolute migration rules) — no public docs; only labels and persisted coordinates/`panelIndex`.
- **Mod-menu visual spec** (layout, search behavior, category tabs, favorites, tooltips, "Custom / Last Modified / Alphabetical" ordering UI) — only strings and option names; no screenshots extracted or design spec public.
- **Fabric/Forge mod-list handshake in modern Apollo** — `PlayerHandshakeMessage.installed_mods` is marked deprecated; where mods are reported now (Mod Status private API / separate messages) not documented publicly.
- **Apollo protobuf field for server→client module option updates outside `OverrideConfigurableSettingsMessage`** (e.g. incremental mod-setting updates, ApolloUpdateModOptionEvent origin) — only docs-level description.
- **Private Cosmetic module approval criteria/business terms** — only `apollo@lunarclient.com` request template; no SLA or list of granted servers.
- **Apollo 1.3.0 GitHub commit (`63fda2a`) full diff vs 1.2.9** — not diffed this sweep; release notes summary only.
- **`lunarclient.dev/apollo/downloads` direct jar URLs** — page fetched but hrefs not extracted; GitHub release assets cover same jars.
- **Official Lunar "legacy/EOL" statement for 1.7/1.12/1.8** — none exists in sitemap/docs; FAQ stale. 1.8.9 maintenance evidenced only via changelog/metadata.
- **1.8.9 module `forge` behavior** (whether Forge module loads user mods from `.minecraft/mods` or profile folder; drag-drop gear menu path) — docs recap only; no metadata field beyond loaders `["ichor","forge"]`.
- **CVE mapping for Java4Shell → Lunar 2.23.20** — date-consistent, not officially named by Lunar.
- **Post-May-2026 status of bikini's unfixed items** (port 9222, IPC handshake, Ultralight WebKit version, command-line token) in 3.8.9 — not tested (cannot run invasive probes; would need a controlled lab run of the game process). Local 3.8.9.21618 bundles Electron 44.10.1 (much newer than audited 37.7.0), but game-process Ultralight version was not checked this sweep.
- **Wayback snapshots for `api.lunarclient.com`, `docs.lunarclient.com`, `lunarclient.dev/changelog`, updater `latest.yml`** — availability API returned no snapshots.
- **`%TEMP%\lc-changelog-text.txt` extraction omitted the unpublished 3.8.9 body** (metadata only) — same as first gap.
- **WebP decoding / `.kin` internals** — not re-examined; research/06 covers them.
- **`lunar.jar` brand-string grep**: extracted channel strings (`lunar:apollo`, `apollo:json`, `lunarclient:pm`); exact brand payload construction not located in this sweep's budget (`lunarclient:` prefix not in extracted class text patterns we ran; might be built dynamically or in a resource).
