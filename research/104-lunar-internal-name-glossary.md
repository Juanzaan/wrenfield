# 104 - Lunar internal-name glossary (public feature -> internal id)

Date: 2026-12-18. Scope: research only; this file is the only artifact written.

The owner knows features by their public names (HCF, DTR, Bedwars, SBA, ...), while Lunar's
code and data use different internal names. This glossary maps both directions so a feature
can be located in the jar or in the readable Reversal tree without guessing.

Evidence tags:

- `[LOCAL]` - read from an artifact in this environment: the installed jar class tree
  (`%TEMP%\lunar-re`, Lunar 2.23.41), the readable Reversal tree
  (`%TEMP%\swarm\web\Lunar-Client-Reversal`, 2.22.35-2637), `en_US.json` (398 feature ids),
  `research/data/lunar-modules-options.json`, `research/data/lunar-reversal-modules.json`,
  the Lunar install data under `research/17/lunar-harvest/install/`, or the server-mappings
  `servers.json` snapshot.
- `[INFERRED]` - reasoned from the above, or a public display name reconstructed from an
  internal enum constant. Not directly stated by an artifact.

Versions disagree on exact names: the Reversal tree is 2.22.35-2637, the jar is 2.23.41,
and the extracted lang file is from the Reversal generation. Algorithms and slugs transfer;
where a name disagrees, the installed jar wins (research/60 section header).

---

## 1. The four naming layers

A public feature can appear under up to four different internal spellings. They are related
but not interchangeable:

| layer | shape | example | source |
|---|---|---|---|
| Lang feature id | `SCREAMING_SNAKE` | `HYPIXEL_BEDWARS` | `en_US.json` `features.<ID>.details` |
| Apollo module id | `lower-kebab-case` | `hypixel-bedwars` | `research/data/lunar-modules-options.json` |
| Class / package | PascalCase class, lowercase package | `com.lunarclient.apollo.mods.impl.ModHypixelBedwars` | jar class tree |
| Game-data key | Hypixel gametype, quickplay key, teamview key, tier slug, chat-pattern name | `BEDWARS`, `SKYWARS`, `BRIDGE`, `hcf` | Lunar install data |

Reversal (2.22.35) often uses a different class name than the jar (2.23.41). Both are given
where they differ. `Mod*` classes are the Apollo-facing module objects; the feature logic in
the Reversal tree sits under `com.moonsworth.lunar.client.framework.feature.*` or
`com.moonsworth.lunar.client.mod.*`.

---

## 2. Gamemode and server families

Column meanings: **Internal id(s)** are lang ids, module ids, gametype keys and data keys.
**Class/package prefix** is the jar class first, then the Reversal path. **Lang key** is the
`features.<ID>.details.name` entry that owns the public display string; `-` means no feature
entry exists.

| Public name | Internal id(s) | Class / package prefix | Lang key | Where in jar/repo | Notes |
|---|---|---|---|---|---|
| HCF (Hardcore Factions), faction DTR | `hcf` (waypoint chat pattern); `HCF` (server-mappings gameType, 55 servers); `TEAM_VIEW`, `MARKERS`, `NAMETAG`, `TAB`, `SCOREBOARD` as the actual surfaces | No HCF class. Nearest: `com.moonsworth.lunar.client.mod.player.teamview.TeamView`, `...framework.feature.teamview.Teamview`, `...mod.render.markers.*`, `...mod.render.waypoints.*` | `features.TEAM_VIEW.details.name`, `features.MARKERS.details.name`, `features.WAYPOINTS.details.name` | Reversal `mod/player/teamview/`, `framework/feature/teamview/`, `mod/render/markers/`, `mod/render/waypoints/`; `research/17/.../multiver/waypoint-patterns.json` key `hcf`; `research/data/.../servers.json` | `[LOCAL]` No HCF-named module or class exists in the jar or Reversal tree; a full class-name and constant-pool scan found only an icon-name substring. `[LOCAL]` The only HCF-specific data key is the `hcf` bracket-coordinate chat pattern. `[INFERRED]` Faction name and DTR are rendered through nametag/tab/scoreboard strings, not a dedicated DTR class. DTR parsing in this repo lives in `crates/ojbs-core/src/hcf.rs`, which is our code, not Lunar's. |
| Factions | `Factions` (server-mappings gameType, 109 servers); `TEAM_VIEW`, `MARKERS` | Same as HCF | Same as HCF | `servers.json`; Reversal teamview/markers | `[LOCAL]` Mapping category only. `[INFERRED]` Reuses the HCF-style tab/sidebar parser in our repo; Lunar has no separate Factions module. HCF and Factions are distinct mapping categories but share code surfaces. |
| UHC | `UHC_OVERLAY`; `uhc-overlay`; `ModUhcOverlay`; `UHC` (Hypixel gametype, quickplay key, teamview blacklist, tier-tagger mode); `UHCChampions` (stats field) | `com.lunarclient.apollo.mods.impl.ModUhcOverlay`; Reversal `config/migration/UhcOverlayMigration.java` (the only UHC-named Reversal file) | `features.UHC_OVERLAY.details.name` | Jar `mods/impl/ModUhcOverlay.class`; `research/17/.../hypixel/quickplay.json`, `teamview.json`, `tier-tagger.json`; `research/17/.../profiles/uhc/mods.json` | `[LOCAL]` Public "UHC" is three things: the Hypixel game, the overlay module, and a tier mode. The overlay only rescales gold ore/ingot/nugget, golden apple and skull. |
| Skyblock (Hypixel), Skyblock Addons (SBA), NotEnoughUpdates (NEU) | `SKYBLOCK`; `skyblock`; `ModSkyblock`; `SBA`; `sba`; `ModSba`; `NEU`; `neu`; `ModNeu`; `SKYBLOCK` (Hypixel gametype and teamview party-support); `SkyBlock` (stats serialized name); `skyblock.v1` (Apollo websocket) | `com.lunarclient.apollo.mods.impl.ModSkyblock`, `ModSba`, `ModNeu`; Reversal `com.moonsworth.lunar.client.mod.skyblock.*` (242 files, entry `core/Skyblock.java`) | `features.SKYBLOCK.details.name` plus the `SKYBLOCK_*` child set; SBA and NEU have **no** lang entry | Jar `mods/impl/ModSkyblock.class`, `ModSba.class`, `ModNeu.class`; `com/lunarclient/websocket/skyblock/v1/`; `com/lunarclient/generated/SkyblockProfileResponse.class`; Reversal `mod/skyblock/`; `research/17/.../hypixel/skyblock/` (37 data files) | `[LOCAL]` SBA = SkyblockAddons and NEU = NotEnoughUpdates are third-party mod names Lunar ships as its own modules. The jar titles them "Sba"/"Neu" because no lang name exists (research/57). `skyblock` is both the Lunar mod and the Apollo websocket service name. |
| Bedwars | `HYPIXEL_BEDWARS`; `hypixel-bedwars`; `ModHypixelBedwars`; children `HYPIXEL_BEDWARS_RESOURCE_COUNTER_CHILD`, `_UPGRADE_DISPLAY_CHILD`, `_TEAM_DISPLAY_CHILD`, `_TIMERS_CHILD_HUD`; `HYPIXEL_STATS_BEDWARS`; `HEIGHT_LIMIT_BEDWARS`; `BEDWARS` (gametype/quickplay); `bedWars` -> `Bedwars` (stats) | `com.lunarclient.apollo.mods.impl.ModHypixelBedwars`; Reversal `framework/feature/hypixelbedwars/bedwars/Bedwars.java`, `mod/misc/hypixelbedwars/HypixelBedwars.java` | `features.HYPIXEL_BEDWARS.details.name` | Jar `mods/impl/ModHypixelBedwars.class`; `research/17/.../hypixel/quickplay.json`, `bedwars.json` (18 maps, bed locations, build heights); Reversal `framework/feature/hypixelbedwars/` | `[LOCAL]` The stats serialized name is `Bedwars` (lowercase w), not `BedWars`; quickplay uses `BEDWARS`. The package is one word: `hypixelbedwars`. |
| Skywars | `HYPIXEL_STATS_SKYWARS`; `SKYWARS` (gametype, quickplay, kill-sound gameType); `skyWars` -> `SkyWars` (stats) | `com.lunarclient.apollo.mods.impl.ModHypixelStats` (no dedicated Skywars module) | `features.HYPIXEL_STATS_SKYWARS.details.name` | Jar `mods/impl/ModHypixelStats.class`; `com/lunarclient/player/stats/Stats.class`; `research/17/.../kill-sound-chat-patterns.json` | `[LOCAL]` SkyWars support is a stats child HUD plus generic kill sounds/quickplay; there is no `ModSkywars`. |
| Duels | `HYPIXEL_STATS_DUELS`; `DUELS` (gametype, quickplay, kill-sound gameType); `duels` -> `Duels` (stats); `HEIGHT_LIMIT_BRIDGE` | `ModHypixelStats`, `ModHeightLimit`; Reversal `framework/feature/heightlimit/` | `features.HYPIXEL_STATS_DUELS.details.name` | Jar `ModHypixelStats.class`; quickplay 28 modes; `tier-tagger.json` | `[LOCAL]` Bridge Duels also gets a height-limit mode (`HEIGHT_LIMIT_BRIDGE`). Tier Tagger covers duel/practice ladders. |
| Practice | `Practice` (server-mappings gameType, 112 servers); tier slugs `BRIDGE`, `SUMO`, `BOXING`, `NODEBUFF`, `BUILDUHC`, `EMERALDRUSH`, `BEDFIGHT`, `FIREBALLFIGHT`; Bedwars practice `BEDWARS_PRACTICE` and option `enable-practice-color` | No module. `com.lunarclient.apollo.mods.impl.ModTierTagger` and `ModHypixelBedwars` provide the visible pieces | - | `servers.json`; `tier-tagger.json` `tiertests.fallbackGameModes`; `quickplay.json`; `ModHypixelBedwars` option `enable-practice-color` | `[LOCAL]` "Practice" means two things: practice/training servers (mapping category) and Bedwars practice mode. There is no Practice module. |
| Prison | `Prison` (server-mappings gameType, 130 servers) | No module; generic `ModScoreboard`, `ModTab`, `ModBossbar`, `ModCooldowns`, `ModTitles` | - | `servers.json`; jar generic mod classes | `[LOCAL]` Mapping category only. `[INFERRED]` Lunar's visible support is the generic HUD family (rank, mine timers, kit cooldowns) rather than a Prison-specific class. |
| KitPvP | `KitPvP` (server-mappings gameType, 66 servers) | No module; `ModPvpInfo`, `ModTierTagger`, `ModScoreboard`, `ModTab` | - | `servers.json` | `[LOCAL]` Mapping category only. `[INFERRED]` PvP Info + Tier Tagger are the only PvP-specific surfaces. |
| Anarchy | `Anarchy` (server-mappings gameType, 24 servers) | No module; `ModCoordinates`, `ModWaypoints`, `ModScoreboard` | - | `servers.json` | `[LOCAL]` Mapping category only. `[INFERRED]` No team features by design; coordinates/waypoints are the useful surface. |
| SMP | `SMP` (Hypixel gametype, quickplay key, teamview party-support, tier-tagger mode) | `ModTeamView`; no SMP-named module | - | `quickplay.json`; `teamview.json`; `tier-tagger.json` | `[LOCAL]` `teamview.json` party-support list is exactly `SKYBLOCK` and `SMP`. `[LOCAL]` Server-mappings has **no** SMP category; generic Survival covers those servers. |
| Pit (The Pit) | `PIT` (quickplay key, teamview blacklist); `hypixelPit` (chat pattern name); `pit` -> `Pit` (stats) | `ModChat` pattern consumer; `ModScoreboard`, `ModTab` | - | `quickplay.json`; `teamview.json`; `user-message-patterns.json`; `Stats.class` | `[LOCAL]` Pit is identified by data keys only; no Pit module. |
| Murder Mystery | `HYPIXEL_STATS_MURDER_MYSTERY`; `MURDER_MYSTERY` (gametype, quickplay, teamview blacklist); `murderMystery` -> `MurderMystery` (stats) | `ModHypixelStats` | `features.HYPIXEL_STATS_MURDER_MYSTERY.details.name` | Jar `ModHypixelStats.class`; `Stats.class`; `quickplay.json` | `[LOCAL]` Stats child HUD only; team view is blacklisted in this game. |
| Housing | `HOUSING` (gametype, quickplay, teamview blacklist); `housing` -> `Housing` (stats) | None; generic `ModTab`, `ModScoreboard`, `ModChat` | - | `quickplay.json`; `teamview.json`; `Stats.class` | `[LOCAL]` No Housing module. |
| Arcade | `ARCADE` (gametype, quickplay, teamview blacklist); `arcade` -> `Arcade` (stats) | None; generic HUD mods | - | `quickplay.json` (23 modes); `teamview.json`; `Stats.class` | `[LOCAL]` No Arcade module. |

### 2.1 Hypixel gametype map (public game -> internal field -> serialized key)

From the `com.lunarclient.player.stats.Stats` record `[LOCAL]`. Java field names and
`@SerializedName` values are exact; the public names in the first column are `[INFERRED]`
display names.

| Public game | Java field | Serialized key |
|---|---|---|
| Bed Wars | `bedWars` | `Bedwars` |
| SkyWars | `skyWars` | `SkyWars` |
| Duels | `duels` | `Duels` |
| Murder Mystery | `murderMystery` | `MurderMystery` |
| Housing | `housing` | `Housing` |
| Arcade | `arcade` | `Arcade` |
| The Pit | `pit` | `Pit` |
| SkyBlock | `skyBlock` | `SkyBlock` |
| UHC Champions | `UHCChampions` | `UHC` |
| Warlords | `warlords` | `Battleground` |
| Cops and Crims | `copsAndCrims` | `MCGO` |
| Blitz SG | `blitzSurvivalGames` | `HungerGames` |
| Turbo Kart Racers | `turboKartRacers` | `GingerBread` |
| Smash Heroes | `smashHeroes` | `SuperSmash` |
| Mega Walls | `megaWalls` | `Walls3` |
| Crazy Walls | `crazyWalls` | `TrueCombat` |
| Classic Games | `classicGames` | `Legacy` |
| Wool Wars / Wool Games | `woolWars` | `WoolGames` |
| Main Lobby | `mainLobby` | `MainLobby` |
| TNT Games | `TNTGames` | `TNTGames` |
| Speed UHC | `speedUHC` | `SpeedUHC` |
| SkyClash | `skyClash` | `SkyClash` |
| Arena | `arena` | `Arena` |
| Quakecraft | `quake` | `Quake` |
| Paintball | `paintball` | `Paintball` |
| VampireZ | `vampireZ` | `VampireZ` |
| The Walls | `walls` | `Walls` |
| Build Battle | `buildBattle` | `BuildBattle` |

The historical renames are the useful part: `Warlords` is internally `warlords` but serializes
as `Battleground`; `Cops and Crims` as `MCGO`; `Blitz SG` as `HungerGames`; `Mega Walls` as
`Walls3`; `Crazy Walls` as `TrueCombat`; `Turbo Kart Racers` as `GingerBread`;
`Smash Heroes` as `SuperSmash`; `Classic Games` as `Legacy`.

### 2.2 Quickplay keys (`hypixel/quickplay.json`) `[LOCAL]`

`LOBBY`, `BEDWARS`, `SKYWARS`, `DUELS`, `SKYBLOCK`, `ARCADE`, `WARLORDS`, `MEGAWALLS`, `SG`,
`TNT_GAMES`, `PIT`, `CLASSIC`, `CVC`, `BUILD_BATTLE`, `UHC`, `SPEED_UHC`, `SMASH`,
`MURDER_MYSTERY`, `SMP`, `HOUSING`, `WOOLWARS`, `PROTOTYPE`.

Note the mismatch between this list and the stats fields: quickplay says `SG`, `CVC`,
`SMASH`, `WOOLWARS`, while stats says `blitzSurvivalGames`/`copsAndCrims`/`smashHeroes`/
`woolWars`. Different subsystems, different vocabularies.

### 2.3 Team View game rules (`hypixel/teamview.json`) `[LOCAL]`

- Party support always: `SKYBLOCK`, `SMP`.
- Blacklisted (Team View disabled): `TNTGAMES`, `MURDER_MYSTERY`, `HOUSING`, `VAMPIREZ`,
  `WALLS3`, `PROTOTYPE`, `QUAKECRAFT`, `ARCADE`, `UHC`, `LEGACY`, `MCGO`, `WOOL_GAMES`,
  `SURVIVAL_GAMES`, `BATTLEGROUND`, `ARENA`, `WALLS`, `SKYWARS`, `BEDWARS`, `PAINTBALL`,
  `SUPER_SMASH`, `TRUE_COMBAT`, `PIT`, `SPEED_UHC`, `DUELS`, `GINGERBREAD`, `BUILD_BATTLE`.

### 2.4 Tier Tagger gamemode slugs (`tier-tagger.json`) `[LOCAL]`

Providers at the top level: `tiertests`, `mctiers`, `subtiers`, `pvphq`.
Tiertests fallback modes: `FIREBALLFIGHT`, `BRIDGE`, `BEDWARS`, `BEDFIGHT`, `SUMO`,
`NODEBUFF`, `BUILDUHC`, `EMERALDRUSH`, `BOXING`; modern set: `UHC`, `CRYSTAL`, `SMP`,
`SWORD`, `MACE`, `NETH`. These are the internal names behind the practice/duel ladders the
owner sees as "Bridge", "Sumo", "Boxing", "NoDebuff", "Build UHC", "Emerald Rush",
"Bedfight", "Fireball Fight", "Crystal", "Sword", "Mace", "Nether".

---

## 3. Cross-mode features

| Public name | Internal id(s) | Class / package prefix | Lang key | Where in jar/repo | Notes |
|---|---|---|---|---|---|
| Team View | `TEAM_VIEW`; `team-view`; `ModTeamView`; Apollo module `team` (`team.v1`, `TeamModule`, `TeamMember`, `UpdateTeamMembersMessage`) | Jar `com.lunarclient.apollo.mods.impl.ModTeamView`, `com.lunarclient.apollo.module.team.TeamModule`; Reversal `mod/player/teamview/TeamView.java`, `framework/feature/teamview/Teamview.java`, `network/apollo/TeamApolloHandler.java` | `features.TEAM_VIEW.details.name` | Jar `mods/impl/ModTeamView.class`, `apollo/module/team/`; Reversal teamview paths; `teamview.json` | `[LOCAL]` Public Team View = internal `team-view`; the wire module is just `team`. TeamView shows teammate positions; Apollo team carries uuid, location, marker colour and adventure JSON name. |
| Tier Tagger | `TIER_TAGGER`; `tier-tagger`; `ModTierTagger`; `TIER_TAGGER_PRIMARY`; `TIER_TAGGER_SECONDARY` | Jar `com.lunarclient.apollo.mods.impl.ModTierTagger`; Reversal `mod/render/tiertagger/TierTagger.java`, `framework/feature/tiertagger/*` (`TierGameMode`, `TierLookupHandler`, `TierApiProvider`, `MctiersMetadata`, `PvphqMetadata`, `TiertaggerSource`) | `features.TIER_TAGGER.details.name`, `features.TIER_TAGGER_PRIMARY.details.name`, `features.TIER_TAGGER_SECONDARY.details.name` | Jar; Reversal; `tier-tagger.json`; research/57 (24 options) | `[LOCAL]` The display name is "Tier Tagger" everywhere; the class family is `Tiertagger*` (capital T, lower t). Sources are MCTiers, PvPHQ, Tiertests and Subtiers. |
| Stat trackers (Hypixel Stats and stat HUDs) | `HYPIXEL_STATS`; `hypixel-stats`; `ModHypixelStats`; children `HYPIXEL_STATS_BEDWARS`, `_SKYWARS`, `_DUELS`, `_MURDER_MYSTERY`; related `HYPIXEL_TPS`, `PVP_INFO`, `KILL_SOUNDS`, `COMBO`, `REACH_DISPLAY`, `ITEM_TRACKER` | Jar `ModHypixelStats`, `ModHypixelTps` (feature `HYPIXEL_TPS`), `ModPvpInfo`, `ModKillSounds`, `ModCombo`, `ModReachDisplay`, `ModItemTracker`; data record `com.lunarclient.player.stats.Stats` | `features.HYPIXEL_STATS.details.name` plus the four child keys; `features.PVP_INFO`, `features.KILL_SOUNDS`, `features.COMBO`, `features.REACH_DISPLAY`, `features.ITEM_TRACKER` | Jar `mods/impl/`; `com/lunarclient/player/stats/Stats.class` | `[LOCAL]` "Stat tracker" is not one module. `hypixel-stats` is the per-game stats HUD; `pit`, `bedWars`, etc. are fields on the Stats record. `[INFERRED]` The owner's phrase most likely means this family. |
| Waypoints | `WAYPOINTS`; `waypoints`; `ModWaypoints`; Apollo `waypoint.v1` (`WaypointModule`, `DisplayWaypointMessage`, `HideWaypointMessage`, `RemoveWaypointMessage`, `ResetWaypointsMessage`, `ShowWaypointMessage`, `WaypointTextStyle`); pattern names `coordinates`, `hcf` | Jar `ModWaypoints`, `com.lunarclient.apollo.module.waypoint.WaypointModule`; Reversal `mod/render/waypoints/Waypoints.java`, `framework/feature/waypoints/Waypoints.java`, `network/apollo/WaypointApolloHandler.java`, `driver/waypoint/*` | `features.WAYPOINTS.details.name` | Jar `mods/impl/ModWaypoints.class`, `apollo/module/waypoint/`, `apollo/waypoint/v1/`; Reversal waypoints paths; `waypoint-patterns.json` | `[LOCAL]` Waypoints are both a client module and an Apollo server-push module. The `hcf` key is a chat-coordinate regex, not an HCF module. |
| Staff mods | `STAFF_XRAY`; `STAFF_BHOP`; `STAFF_NAMETAGS`; Apollo `staffmod.v1` enum `STAFF_MOD_XRAY`, `STAFF_MOD_BHOP`, `STAFF_MOD_NAMETAGS`; config file `staff_mods.json` | Jar `com.lunarclient.apollo.module.staffmod.StaffModModule`; Reversal `mod/render/staffxray/StaffXray.java`, `framework/feature/Staffxray.java`, `framework/feature/StaffXrayState.java`, `mod/misc/StaffModsSettings.java`, `network/apollo/StaffModApolloHandler.java` | `features.STAFF_XRAY.details.name`, `features.STAFF_BHOP.details.name`, `features.STAFF_NAMETAGS.details.name` | Jar `apollo/module/staffmod/`, `apollo/staffmod/v1/`; Reversal paths; `research/data/lunar-protocol-protos/.../lunarclient_apollo_staffmod_v1_schema.proto` | `[LOCAL]` Three staff mods only. They are Apollo-gated (Enable/DisableStaffModsMessage) and persisted in `staff_mods.json`. |
| Ping (latency) | `PING`; `ping`; `ModPing`; `PING_HUD`; `PING_NAMETAG`; separate Apollo `pingmarker.v1` (`DisplayPlayerPingMessage`, `SetPingMarkerTypeMessage`, ...) | Jar `com.lunarclient.apollo.mods.impl.ModPing`; Reversal `mod/hud/ping/Ping.java`, `PingHud.java`, `PingNametag.java`, `framework/feature/f3display/chart/PingChart.java` | `features.PING.details.name`, `features.PING_HUD.details.name`, `features.PING_NAMETAG.details.name` | Jar; Reversal; `network/server/PingEntry*`, `PingHistory`, `PingStatistics` | `[LOCAL]` Two different "ping" features: latency HUD/nametag (`PING*`) and the player ping marker wheel (`pingmarker`). They do not share classes. |
| Cosmetics categories | `CosmeticCategoryType` constants: `CLOAK`, `HEADWEAR`, `HAT`, `BANDANNA`, `GLASSES`, `MASK`, `PET`, `COMPANION`, `BODYWEAR_UI`, `BACKPACK`, `BODYWEAR`, `NECKWEAR`, `WINGS`, `BELTS`, `SHOES`, `WRISTWEAR`, `SHIELDS`, `AURAS`, `SUITS`, `ITEM`, `SWORD`, `PICKAXE`, `AXE`, `SHOVEL`, `HOE`, `HAND`, `DEV_COSMETICS`; render types `HAT`, `CLOAK`, `BODYWEAR`, `WINGS`, `GECKOLIB`; index `HATS`, `BODYWEAR`; Apollo `cosmetic.v1` options `BodyOptions`, `CloakOptions`, `HatOptions`, `PetOptions` | Jar `com.lunarclient.apollo.module.cosmetic.CosmeticModule`; Reversal `client/cosmetics/CosmeticCategoryType.java`, `CosmeticType.java`, `CosmeticCategory.java`, `CosmeticSlot.java` | No `features.*` entry. UI strings sit under `settings.labels.cosmetic*`, `settings.labels.emote*`, `settings.labels.spray*` | Jar `apollo/module/cosmetic/`, `apollo/cosmetic/v1/`, `websocket/cosmetic/v2/`; Reversal cosmetics package; `research/data/lunar-reversal-cosmetics-summary.json` | `[LOCAL]` Internal catalogue slugs (from cosmetics.json) are lowercase singular/plural: `auras`, `backpack`, `bandanna`, `belts`, `bodywear`, `cloak`, `companion`, `dragon_wings`, `glasses`, `hand`, `hat`, `mask`, `neckwear`, `pet`, `shields`, `shoes`, `shovel`, `suits`, `sword`, `wristwear`. `[INFERRED]` Public menu labels are the capitalised enum names ("Hats", "Cloaks", "Bandannas", ...); no lang keys were found. |

---

## 4. Other named families worth keeping

These are not in the required list but use the same recall trick and are cheap to add.

| Public name | Internal id(s) | Where |
|---|---|---|
| Hypixel Mods | `HYPIXEL_MOD`; `hypixel-mod`; `ModHypixelMod`; Reversal `mod/misc/hypixel/HypixelMods.java` | Jar `ModHypixelMod.class`; lang `features.HYPIXEL_MOD` |
| Hypixel Quickplay | `QUICKPLAY`; `quickplay`; `ModQuickplay`; data keys in §2.2 | Jar; `quickplay.json` |
| Markers | `MARKERS`; `markers`; `ModMarkers`; Reversal `mod/render/markers/` | Jar; lang `features.MARKERS` |
| Nametags | `NAMETAG`; `nametag`; `ModNametag`; Apollo `nametag.v1` | Jar; lang `features.NAMETAG` |
| Tab Editor | `TAB`; `tab`; `ModTab` | Jar; lang `features.TAB` |
| Scoreboard | `SCOREBOARD`; `scoreboard`; `ModScoreboard` | Jar; lang `features.SCOREBOARD` |
| Minimap | `MINIMAP`; `minimap`; `ModMinimap`; Reversal `framework/feature/minimap/` | Jar; lang `features.MINIMAP` |
| PvP Info | `PVP_INFO`; `pvp-info`; `ModPvpInfo`; children `PVP_INFO_HEALTH_CHILD`, `_MELEE_CHILD`, `_PROJECTILE_CHILD` | Jar; lang |
| Kill Sounds | `KILL_SOUNDS`; `kill-sounds`; `ModKillSounds`; chat gameTypes `BEDWARS`, `SKYWARS`, `DUELS` | Jar; `kill-sound-chat-patterns.json` |
| Item Tracker | `ITEM_TRACKER`; `item-tracker`; `ModItemTracker` | Jar; lang |
| Freelook | `FREELOOK`; `freelook`; `ModFreelook` | Jar; lang |
| Height Limit | `HEIGHT_LIMIT`; `height-limit`; `ModHeightLimit`; children `HEIGHT_LIMIT_BEDWARS`, `HEIGHT_LIMIT_BRIDGE`, `HEIGHT_LIMIT_VANILLA`, `HEIGHT_LIMIT_SERVER` | Jar; lang |
| TNT Countdown | `TNT_COUNTDOWN`; `tnt-countdown`; `ModTntCountdown` | Jar; lang |
| Totem Counter | `TOTEM_COUNTER`; `totem-counter`; `ModTotemCounter` | Jar; lang |
| Nick Hider | `NICK_HIDER`; `nick-hider`; `ModNickHider` | Jar; lang |
| Shulker Preview | `SHULKER_PREVIEW` (jar feature `SHULKER_PREVIEW` is Reversal-only; repo lang has `TOOLTIP_PREVIEW*`) | Jar `ModShulkerPreview`; see §5 |

---

## 5. Reverse map (internal -> public)

| Internal | Public |
|---|---|
| `TEAM_VIEW` / `team-view` / `TeamView` / `Teamview` / `team.v1` | Team View (teammate locator; also the HCF/faction team surface) |
| `TIER_TAGGER` / `tier-tagger` / `TierTagger` | Tier Tagger |
| `UHC_OVERLAY` / `uhc-overlay` / `ModUhcOverlay` | UHC Overlay |
| `SKYBLOCK` / `skyblock` / `ModSkyblock` | Hypixel SkyBlock |
| `SBA` / `sba` / `ModSba` | Skyblock Addons |
| `NEU` / `neu` / `ModNeu` | NotEnoughUpdates |
| `HYPIXEL_BEDWARS` / `hypixel-bedwars` / `ModHypixelBedwars` | Hypixel Bed Wars |
| `HYPIXEL_STATS` / `hypixel-stats` / `ModHypixelStats` | Hypixel Stats HUD |
| `HYPIXEL_STATS_BEDWARS` / `_SKYWARS` / `_DUELS` / `_MURDER_MYSTERY` | Per-game stats HUDs |
| `PING` / `ping` / `ModPing` | Ping (latency) |
| `PING_HUD` / `PING_NAMETAG` | Ping HUD / Ping Nametag |
| `pingmarker.v1` | Player ping markers (not the latency HUD) |
| `WAYPOINTS` / `waypoints` / `ModWaypoints` / `waypoint.v1` | Waypoints |
| `hcf` (waypoint pattern) | HCF/factions bracket coordinates |
| `STAFF_XRAY` / `STAFF_MOD_XRAY` | Staff XRAY |
| `STAFF_BHOP` / `STAFF_MOD_BHOP` | Staff BHop |
| `STAFF_NAMETAGS` / `STAFF_MOD_NAMETAGS` | Staff Nametags |
| `MARKERS` / `markers` | Markers |
| `NAMETAG` / `nametag` | Nametags |
| `TAB` / `tab` | Tab Editor |
| `SCOREBOARD` / `scoreboard` | Scoreboard |
| `HYPIXEL_MOD` / `hypixel-mod` | Hypixel Mods |
| `QUICKPLAY` / `quickplay` | Hypixel Quickplay |
| `PVP_INFO` / `pvp-info` | PvP Info |
| `KILL_SOUNDS` / `kill-sounds` | Kill Sounds |
| `ITEM_TRACKER` / `item-tracker` | Item Tracker |
| `HEIGHT_LIMIT_BRIDGE` | Bridge Duels height limit |
| `HEIGHT_LIMIT_BEDWARS` | Bedwars height limit |
| `hypixelPit` (chat pattern) | The Pit chat |
| `BEDWARS` / `bedWars` | Bed Wars |
| `SKYWARS` / `skyWars` | SkyWars |
| `DUELS` / `duels` | Duels |
| `MURDER_MYSTERY` / `murderMystery` | Murder Mystery |
| `HOUSING` / `housing` | Housing |
| `ARCADE` / `arcade` | Arcade |
| `PIT` / `pit` | The Pit |
| `UHC` / `UHCChampions` | UHC Champions |
| `SMP` | SMP |
| `Battleground` | Warlords |
| `MCGO` | Cops and Crims |
| `HungerGames` | Blitz SG |
| `GingerBread` | Turbo Kart Racers |
| `SuperSmash` | Smash Heroes |
| `Walls3` | Mega Walls |
| `TrueCombat` | Crazy Walls |
| `Legacy` | Classic Games |
| `WoolGames` | Wool Wars / Wool Games |
| `BRIDGE`, `SUMO`, `BOXING`, `NODEBUFF`, `BUILDUHC`, `EMERALDRUSH`, `BEDFIGHT`, `FIREBALLFIGHT` | Practice/duel ladders in Tier Tagger |
| `CRYSTAL` | Crystal PvP tier mode |
| `CosmeticCategoryType.CLOAK` | Cloaks |
| `HEADWEAR` -> `HAT`, `BANDANNA`, `GLASSES`, `MASK` | Headwear cosmetics |
| `BODYWEAR_UI` -> `BACKPACK`, `BODYWEAR`, `NECKWEAR`, `WINGS`, `BELTS`, `SHOES` | Bodywear cosmetics |
| `PET`, `COMPANION` | Pets / Companions |
| `AURAS`, `SUITS`, `SHIELDS`, `WRISTWEAR` | Auras, Suits, Shields, Wristwear |
| `ITEM` -> `SWORD`, `PICKAXE`, `AXE`, `SHOVEL`, `HOE`, `HAND` | Held-item cosmetics |
| `GECKOLIB` (render type) | Animated/3D cosmetic models |

---

## 6. Unknown or unclear

- **HCF / DTR.** No HCF- or DTR-named Lunar class, module or lang key was found `[LOCAL]`
  (class-name scan plus constant-pool scan of the installed jar; text search of the Reversal
  tree and all harvested install data). The `hcf` waypoint chat pattern is the only
  HCF-specific key `[LOCAL]`. `[INFERRED]` DTR display rides nametag/tab/scoreboard text.
  DTR parsing exists only in this repo: `crates/ojbs-core/src/hcf.rs`.
- **HCF vs Factions.** Server mappings lists them as separate gameTypes (55 vs 109 servers)
  `[LOCAL]`, but no code distinguishes them in the jar or Reversal tree `[LOCAL]`. Which one
  the owner means by "HCF" is not resolvable from the artifacts.
- **Skywars, Duels, Practice, Prison, KitPvP, Anarchy, SMP, Pit, Murder Mystery, Housing,
  Arcade.** None has a dedicated Lunar module beyond the stats child HUDs, team-view rules,
  quickplay keys or server-mapping category named above `[LOCAL]`. Whether Lunar shows a
  mode-specific overlay for any of them through generic scoreboard/tab parsing cannot be
  decided from class names alone `[INFERRED]`.
- **"Stat trackers".** Ambiguous: `hypixel-stats` (per-game stats HUD), `item-tracker`
  (pickup/drop log), `kill-sounds`, `combo`, `reach-display`, `pvp-info`, or the `Stats`
  player record all fit `[INFERRED]`. This glossary treats the Hypixel Stats family as the
  primary meaning and cross-references the rest.
- **SBA / NEU display names.** The jar has `ModSba` / `ModNeu`, but no `features.SBA` or
  `features.NEU` lang entry `[LOCAL]`. Their public names come from the third-party mods
  (Skyblock Addons, NotEnoughUpdates), not from Lunar copy.
- **Cosmetics public labels.** Internal enums and catalogue slugs are exact `[LOCAL]`;
  the menu labels ("Hats", "Cloaks", ...) are reconstructed `[INFERRED]` because no
  `features.*` or category lang keys were found.
- **Hypixel public names in §2.1.** The Java fields and serialized keys are exact `[LOCAL]`;
  the public display names in the first column are `[INFERRED]` from the known game names.
- **Reversal-only feature ids.** 35 lang ids exist only in the Reversal lang file (debug and
  dev ids such as `SKYBLOCK_DEBUG_MOD`, `PROFILER_DEBUG_MOD`, `SHULKER_PREVIEW`,
  `WATER_ROOM_SOLUTION_GENERATOR`), and 52 exist only in the repo's newer lang file
  (`TIER_TAGGER_PRIMARY`, `STAFF_BHOP`, `STAFF_NAMETAGS`, `HYPIXEL_STATS*`,
  `TOOLTIP_PREVIEW*`, ...) `[LOCAL]`. A name missing from one file may still exist in the
  other generation.
- **Obfuscated Reversal classes.** In the 2.22.35 tree many feature classes are renamed to
  `Tiertagger*`, `ThreadModuleDump*`, `LightingExtension*` or random package names. The
  readable reference tree is the reliable one; the main tree is the compiling one
  (research/60).

---

## 7. Source index

- `%TEMP%\lunar-re` - installed Lunar jar class tree, 2.23.41. Module classes at
  `com/lunarclient/apollo/mods/impl/Mod*.class`; Apollo modules at
  `com/lunarclient/apollo/module/`; player stats at `com/lunarclient/player/stats/Stats.class`.
- `%TEMP%\swarm\web\Lunar-Client-Reversal` - readable Reversal tree, 2.22.35-2637.
  Reference tree `src/reference/java/com/moonsworth/lunar/client/`; main tree
  `src/main/java/...`; lang at `src/main/resources/lang/lunar/en_US.json`.
- `java/ojbs-helper/assets/lunar-lang/lang/lunar/en_US.json` - newer lang harvest,
  398 `features.*` ids.
- `research/data/lunar-modules-options.json` - jar 2.23.41, 102 modules / 1,553 options.
- `research/data/lunar-reversal-modules.json` - Reversal 2.22.35, 176 modules / 1,484 options.
- `research/data/lunar-reversal-cosmetics-summary.json` - 5,582 catalogue entries and
  category counts.
- `research/17/lunar-harvest/install/offline/multiver/` - `waypoint-patterns.json`,
  `user-message-patterns.json`, `kill-sound-chat-patterns.json`, `tier-tagger.json`,
  `hypixel/quickplay.json`, `hypixel/teamview.json`, `hypixel/bedwars.json`,
  `hypixel/skyblock/`.
- `research/data/lunar-protocol-protos/proto/extracted/` - Apollo `team`, `staffmod`,
  `waypoint`, `cosmetic`, `pingmarker`, `nametag` schemas.
- `%TEMP%\swarm\gamemodes\servers.json` - Lunar server mappings snapshot (1,502 servers,
  32 gameTypes).
- Supporting dossiers: `research/46-lunar-gap-register.md`,
  `research/57-lunar-module-catalog-diff.md`, `research/60-lunar-reversal-code-map.md`,
  `research/61-lunar-reversal-data-harvest.md`, `research/81-module-parity-matrix.md`,
  `research/103-server-gamemodes-coverage.md`.
