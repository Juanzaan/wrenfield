# 105 — Apollo server-plugin ecosystem harvest (intel4)

**Date:** 2026-12-18. **Scope:** public Apollo plugin/example ecosystem only: `LunarClient/Apollo`,
community server plugins, client-side Apollo implementers, Maven/Buf artifacts. **Reads first:**
`research/54`, `63`, `88`, `93`, `99`, `100`, `101`, plus `44` (Apollo plugin study) to avoid duplication.
**Method:** GitHub REST repository search + repo metadata + raw trees, shallow `git clone` of public
repos into `%TEMP%\swarm\intel4\`, local grep. No jars, game binaries, or account data were
downloaded into this repository, and nothing downloaded was executed.
**Tags:** `[WEB]` = fetched from a public URL in this sweep; `[INFERRED]` = my deduction;
`[LOCAL]` = our own tree; `no-data` = searched, nothing found.

Scratch root: `C:\Users\jpzan\AppData\Local\Temp\swarm\intel4\` (clones: `Apollo`, `Armstrong`,
`Artemis`, `Artemis-plugin`, `lunarstuff`, `ApolloPlayerTransfer`, `LunarSkript`,
`apollo-bucket-desync-fix`, `easy-apollo`, `LunarClientUtils`, `LunarUtility`, `LunarClientAPI`,
`ClientLink`, `LC-Apollo-JS`, `lunar-apollo-protobuf`, `ToolKit`, `LunarServerRedirect`, …).

---

## 0. Headline

1. **Official Apollo is the whole oracle** `[WEB]`: MIT, `master`, release **1.3.0** (2026-10-14),
   **1,328 tree entries**, 5 platform modules, 4 example trees under `example/bukkit` plus one
   Minestom example. Every public module has an API example, a JSON example, a raw-protobuf
   example and (for NPC work) an NMS example.
2. **Real servers concentrate on a small set** `[WEB]`: across 12 independent community plugins the
   used modules are dominated by **staffmod (5 plugins), nametag (3), notification (3), team (2),
   waypoint (2), transfer (2)**, then one-off border/chat/combat/cooldown/serverrule/title/limb/
   richpresence/packetenrichment.
3. **`Artemis` is the only public full client-side Apollo implementation for 1.8.9** `[WEB]`
   (`CrystallicDev/Artemis`, Forge + Ornithe) and it names the exact `type.googleapis.com/...`
   strings it handles for 19 modules. It is the best "what a client must render" checklist we have
   outside our own RE.
4. **Private modules are gated** `[WEB]`: cosmetic and modstatus have docs but require Lunar
   approval (`apollo@lunarclient.com`); only `apollo-api`, `apollo-common`, `apollo-protos`,
   `apollo-extra-adventure4` and `apollo-minestom` are on `repo.lunarclient.dev`.

---

## 1. Official `LunarClient/Apollo` facts

| Fact | Value | Source |
|---|---|---|
| URL / license | https://github.com/LunarClient/Apollo, **MIT** | `[WEB]` API metadata |
| Description / topics | "Next-generation Lunar Client server API", `lunar-client`, `server-api` | `[WEB]` |
| Stars / size | 146 stars, 38,276 KB (git), default branch `master` | `[WEB]` 2026-12-18 |
| Release audited | **v1.3.0**, published 2026-10-14 | `[WEB]` + `research/88` §3 |
| Tree size at v1.3.0 | **1,328 entries** (`git/trees/v1.3.0?recursive=1`, not truncated) | `[WEB]` |
| Platforms | `platform/{bukkit,bungee,folia,minestom,velocity}` | `[WEB]` tree |
| Download page | Bukkit, Folia, Bungee, Velocity, Minestom named; no Sponge entry | `[WEB]` `docs/downloads.mdx` |
| Examples | `example/bukkit/{api,common,json,nms,proto}`, `example/minestom/api` | `[WEB]` tree |
| Public module docs | **35** `docs/developers/modules/*.mdx` | `[WEB]` |
| Mod docs | **99** `docs/developers/mods/*.mdx` | `[WEB]` |
| Private module docs | **2**: `cosmetic.mdx`, `modstatus.mdx` | `[WEB]` |
| API mod classes | **102** `api/src/main/java/com/lunarclient/apollo/mods/impl/Mod*.java` | `[WEB]` tree + clone |
| Common module dirs | **32** under `common/src/main/java/com/lunarclient/apollo/module/` | `[WEB]` clone |
| API module dirs | **36** under `api/src/main/java/com/lunarclient/apollo/module/` | `[WEB]` clone |

Platform support is real for five: Bukkit, Folia, BungeeCord, Velocity, Minestom `[WEB]`
(`docs/downloads.mdx`, `platform/`). `docs/public/platforms/sponge.png` exists but there is no
Sponge platform module and no Sponge download entry `[INFERRED]` leftover asset.

### 1.1 Maven / Buf artifacts `[WEB]`

Probed `https://repo.lunarclient.dev/com/lunarclient/<artifact>/maven-metadata.xml`:

| Artifact | Release | Latest | lastUpdated |
|---|---|---|---|
| `apollo-api` | **1.3.0** | 1.3.1-SNAPSHOT | 2026-12-02 22:33 |
| `apollo-common` | **1.3.0** | 1.3.1-SNAPSHOT | 2026-12-02 22:33 |
| `apollo-protos` | **0.2.10** | 0.2.10 | 2026-12-16 01:57 |
| `apollo-minestom` | **1.3.0** | — | — |
| `apollo-extra-adventure4` | pulled by community plugins at 1.2.0 (Armstrong) | — | — |
| `apollo-bukkit`, `apollo-velocity`, `apollo-bungee`, `apollo-folia` | **404** — not published; the platform plugin ships as a jar from the download page/GitHub releases | | |

`apollo-api` has 16 published versions from `1.2.3` to `1.3.1-SNAPSHOT`; `apollo-protos` has 26
versions from `0.0.6` to `0.2.10` (including `0.2.2-feat-snapshot-publishing.1`) `[WEB]`. Buf schema: https://buf.build/lunarclient/apollo ;
generated JS package `@buf/lunarclient_apollo.bufbuild_es` is consumed by `TBHGodPro/LC-Apollo-JS`
`[WEB]`.

### 1.2 Config and enable defaults `[WEB]` clone

- `api/.../module/ApolloModule.java` defines `ENABLE_OPTION_ON`/`ENABLE_OPTION_OFF`
  (node `enable`), and `ApolloModule` registers **`ENABLE_OPTION_ON` by default** (line 113).
- Only **three** modules register `ENABLE_OPTION_OFF`: `HeightLimitModule`,
  `InventoryModule`, `PacketEnrichmentModule`. Every other module is enabled by default.
- `config.yml` is generated per module as `modules.<module-id>.enable` plus each module option;
  Lunar Client mod overrides go to `mods.yml` (`ConfigTarget.GENERAL_SETTINGS` vs `MOD_SETTINGS`)
  `[WEB]` + `research/44` §1.
- `docs/server-owners/config.mdx` ships a `mods.yml` example with `zoom`, `chat`, `nametag`,
  `bossbar`, `freelook`, `lighting`, `damage-tint` keys `[WEB]`.

### 1.3 Events a plugin author uses `[WEB]` `docs/developers/events.mdx`

`ApolloRegisterPlayerEvent`, `ApolloUnregisterPlayerEvent`, `ApolloPlayerHandshakeEvent`
(`MinecraftVersion`, `LunarClientVersion`), `ApolloReceivePacketEvent`. The docs explicitly say
**do not use `PlayerJoinEvent`** to send Apollo data; wait for registration. Handshake exposes
`V1_7` … `V1_20_4` plus `UNKNOWN` for Minecraft versions and `gitBranch`/`gitCommit`/`semVer` for
Lunar Client versions.

---

## 2. Official examples: exact inventory

`example/bukkit/common/.../module/impl/` has **35** module examples. `example/bukkit/api/.../module/`
is the Apollo-API variant, `example/bukkit/json/.../module/` the manual JSON variant,
`example/bukkit/proto/.../module/` the raw-protobuf variant; all three have `chatbuttons/` and
`inventorybuttons/` layout helpers (`ChannelsLayout`, `StaffChatLayout`, `HubLayout`, `MenuLayout`,
`MinigameLayout`, `StaffLayout`). `[WEB]` tree.

Transport helpers worth reading for our Rust core (no Java API on our side):

| Path | Purpose |
|---|---|
| `example/bukkit/json/.../util/JsonPacketUtil.java` | build `apollo:json` payloads by hand |
| `example/bukkit/json/.../util/JsonUtil.java` | JSON object helpers |
| `example/bukkit/json/.../util/AdventureUtil.java` | adventure JSON text |
| `example/bukkit/proto/.../util/ProtobufPacketUtil.java` | `Any` pack + `lunar:apollo` send |
| `example/bukkit/proto/.../util/ProtobufUtil.java` | protobuf builders |
| `example/bukkit/nms/.../{NpcManager,PlayerNpc,NpcStore,NpcViewerListener,CosmeticOptionsAdapter,CommandCosmetic}.java` | NPC cosmetics without an entity |

### 2.1 Exact messages each module emits (from `common/.../module/*/*Impl.java`) `[WEB]` clone

| Module | S→C message classes found in the impl |
|---|---|
| beam | `DisplayBeaconBeamMessage`, `RemoveBeaconBeamMessage`, `ResetBeaconBeamsMessage` |
| border | `DisplayBorderMessage`, `RemoveBorderMessage`, `ResetBordersMessage` |
| chat | `DisplayLiveChatMessageMessage`, `RemoveLiveChatMessageMessage`, `DisplayChatButtonsMessage`, `RemoveChatButtonMessage`, `ResetChatButtonsMessage`, `UpdateChatButtonMessage` |
| coloredfire | `OverrideColoredFireMessage`, `ResetColoredFireMessage`, `ResetColoredFiresMessage` |
| cooldown | `DisplayCooldownMessage`, `RemoveCooldownMessage`, `ResetCooldownsMessage` |
| cosmetic | `EquipNpcCosmeticsMessage`, `UnequipNpcCosmeticsMessage`, `ResetNpcCosmeticsMessage`, `StartNpcEmoteMessage`, `StopNpcEmoteMessage`, `ResetNpcEmotesMessage`, `DisplaySprayMessage`, `RemoveSprayMessage`, `ResetSpraysMessage` |
| entity | `OverrideRainbowSheepMessage`, `ResetRainbowSheepMessage`, `FlipEntityMessage`, `ResetFlipedEntityMessage` |
| glow | `OverrideGlowEffectMessage`, `ResetGlowEffectMessage`, `ResetGlowEffectsMessage` |
| heightlimit | `OverrideHeightLimitMessage`, `RemoveHeightLimitMessage`, `ResetHeightLimitsMessage` |
| hologram | `DisplayHologramMessage`, `RemoveHologramMessage`, `ResetHologramsMessage` |
| inventory | `DisplayInventoryButtonsMessage`, `RemoveInventoryButtonMessage`, `ResetInventoryButtonsMessage`, `UpdateInventoryButtonMessage` |
| limb | `HideBodyPartMessage`, `ResetBodyPartMessage`, `HideArmorPiecesMessage`, `ResetArmorPiecesMessage` |
| marker | `DisplayMarkerMessage`, `RemoveMarkerMessage`, `ResetMarkersMessage` |
| modsettings | `OverrideConfigurableSettingsMessage` |
| nametag | `OverrideNametagMessage`, `ResetNametagMessage`, `ResetNametagsMessage` |
| nickhider | `OverrideNickHiderMessage`, `ResetNickHiderMessage` |
| notification | `DisplayNotificationMessage`, `ResetNotificationsMessage` |
| packetenrichment | `PlayerAttackMessage`, `PlayerChatOpenMessage`, `PlayerChatCloseMessage`, `PlayerInventoryOpenMessage`, `PlayerInventoryCloseMessage`, `PlayerUseItemMessage`, `PlayerUseItemBucketMessage` |
| paynow | `OpenPayNowEmbeddedCheckoutMessage` |
| richpresence | `OverrideServerRichPresenceMessage`, `ResetServerRichPresenceMessage` |
| serverlink | `OverrideServerLinkResourceMessage`, `ResetServerLinkResourceMessage`, `AddServerLinkMessage`, `RemoveServerLinkMessage`, `ResetServerLinksMessage` |
| staffmod | `EnableStaffModsMessage`, `DisableStaffModsMessage` (+ all-variants) |
| stopwatch | `AddStopwatchMessage`, `StartStopwatchMessage`, `StopStopwatchMessage`, `RemoveStopwatchMessage`, `ResetStopwatchMessage`, `AddTimerMessage`, `StartTimerMessage`, `StopTimerMessage`, `RemoveTimerMessage`, `ResetTimerMessage`, `ResetStopwatchesMessage`, `ResetTimersMessage` |
| team | `UpdateTeamMembersMessage`, `ResetTeamMembersMessage` |
| tebex | `OpenTebexEmbeddedCheckoutMessage` |
| title | `DisplayTitleMessage`, `ResetTitlesMessage` |
| tntcountdown | `SetTntCountdownMessage` |
| totemcounter | `OverrideTotemCountersMessage`, `ResetTotemCounterMessage`, `ResetTotemCountersMessage` |
| transfer | request/response types (ping + transfer), no `*Message` class in the impl |
| vignette | `DisplayVignetteMessage`, `ResetVignetteMessage` |
| waypoint | `DisplayWaypointMessage`, `ShowWaypointMessage`, `HideWaypointMessage`, `RemoveWaypointMessage`, `ResetWaypointsMessage` |

(Field numbers for every one of these are already in `research/63` and `research/93`; this file does
not repeat them.)

### 2.2 Exact example values (`example/bukkit/api/.../module/*ApiExample.java`) `[WEB]`

| Module | Exact example payload |
|---|---|
| Beam | id `"spawn-beacon"`, `Color.CYAN`, world `"world"`, x 0, y 60, z 0 |
| Border | id `"pvp-tagged-spawn"`, world `"world"`, `cancelEntry=true`, `cancelExit=true`, `canShrinkOrExpand=false`, `Color.RED`, `Cuboid2D(minX=-50,minZ=-50,maxX=50,maxZ=50)`, `durationTicks=1000` |
| Waypoint | name `"KoTH"`, world `"world"`, 500/100/500, `Color.ORANGE`, `preventRemoval=false`, `hidden=false`; second example name `"POI"`, -500/100/-500, `Color.GREEN`, `WaypointTextStyle(showIcons=true,labelScale=0.5,textIconScale=0.7)` |
| Cooldown | name `"enderpearl-cooldown"`, `Duration.ofSeconds(15)`, `ItemStackIcon.itemName("ENDER_PEARL")`; styled example name `"book-cooldown"`, 30 s, `CooldownStyle(circleStartColor=RED,circleEndColor=GREEN,circleEdgeColor=DARK_GRAY,textColor=LIGHT_PURPLE)`; player-texture example name `"player-head-cooldown"` |
| Notification | title `"UHC Announcement"` (green), description 3 lines (red/white/gold), `resourceLocation="textures/items/apple_golden.png"`, `displayTime=5 s` |
| Title | `TitleType.TITLE`, `"Hello, player!"` green bold, `scale=1.0`, display 1500 ms, fadeIn 250 ms, fadeOut 300 ms; interpolated variant `scale=0.1`, `interpolationScale=1.0`, `interpolationRate=0.01`, display 5000 ms |
| Vignette | `resourceLocation="textures/misc/pumpkinblur.png"`, `opacity=0.75` |
| Hologram | id `"welcome-hologram"`, world `"world"`, 5/105/0, lines `["Welcome to my server!","Type /help to get started!"]`, `showThroughWalls=true`, `showShadow=false`, `showBackground=true` |
| Nametag | lines `[Component("[StaffMode]", gray italic), Component(target name, red)]`, `visibilityOverride=NametagVisibilityOverride.NONE` |
| StaffMod | `Arrays.asList(StaffMod.XRAY, StaffMod.BHOP, StaffMod.NAMETAGS)`, `enabledByDefault=true` and the no-default overload |
| Limb | `hideArmorPieces(..., EnumSet.of(ArmorPiece.HELMET, ArmorPiece.LEGGINGS))`, `hideBodyParts(..., EnumSet.of(BodyPart.HEAD, BodyPart.RIGHT_ARM))` + resets |
| Marker | id `"loot-chest"`, world location, owner uuid, `MarkerFlag.INTEREST`, `BlockMarkerTarget.itemName("minecraft:chest")`, `duration=60 s`, `MarkerStyle(showOwner=NEVER, showDescription=ALWAYS)`; second id `"bounty"`, `MarkerFlag.DANGER`, `Color.RED`, `PlayerMarkerTarget(playerId=f17627d8-1a97-487b-92ea-c04f413394bd, playerName="ItsNature")`, `inGameNotification=true` |
| TotemCounter | `TotemCounter(playerUuid, pops=3)`; list variant sends several; `DISABLE_LOCAL_TRACKING` option |
| Stopwatch | id `"parkour-stopwatch"`, name `"Parkour"`, `resetOnStart=true`, `preventModification=true`, `hideWhenStopped=false`, `displayFormat="mm:ss"`, `textColor=DARK_AQUA`, `HudPosition(x=-30,y=30)`; timer `"game-timer"`, 45 s, `loop=false`, `titleText="Time's up!"`, `inGameNotification=true` |
| HeightLimit | world `"world_the_end"`, `limit=150`, `displayName="The End"` dark purple |
| ServerLink | resource `"lunar:logo/logo-100x100.png"`; links `website`/`support`/`status` with URLs; `LegacyServerLinkPlacement` / `ModernServerLinkPlacement` |
| Glow | `overrideGlow(Recipients.ofEveryone(), player)` / `resetGlow(...)` |
| Transfer | `transferModule.transfer(apolloPlayer, "mc.hypixel.net")`; ping request for `mc.hypixel.net` + `minehut.com` |

### 2.3 What the client renders (docs overviews + Artemis evidence)

| Module | Client surface | 1.8.9 note |
|---|---|---|
| waypoint | beam + block-outline highlight + styled label; can be hidden/shown/removed | full |
| beam | colored beacon column at a `BlockLocation`, through blocks | full |
| border | translucent colored walls on a `Cuboid2D`, shrink/expand over `duration_ticks`, entry/exit cancel | docs: **only 1.7–1.12** `[WEB]` |
| cooldown | HUD icon + ring + seconds, per `CooldownStyle` | full |
| notification | toast card, upper right, `display_time` | full |
| title | centered title/subtitle with fade timings and optional interpolated scale | full |
| team | TeamView HUD rows + markers/direction for teammates | full |
| staffmod | client-side XRAY, BHOP, NAMETAGS through walls for staff | full |
| nametag | replaces a player's nametag with up to 4 lines (Armstrong caps at 4) | full |
| limb | hides body parts / armor pieces per player | full |
| marker | world billboard with icon/owner/coords/distance | client cap 12 `[LOCAL]` `research/34` via 44 |
| hologram | multi-line billboard text at a location | full |
| glow | colored outline per player uuid | backport of 1.9+ glow |
| coloredfire | recolors a player's burning overlay | full |
| entity | rainbow sheep / flipped entity | full |
| heightlimit | build-limit HUD + world overlay | full |
| chat | live chat lines, buttons, tabs, popups | 1.8.9 has no tabs/popups `[LOCAL]` 34 via 44 |
| inventory | buttons around the inventory screen | full |
| modsetting | applies mod options from `mods.yml`/API | full |
| packetenrichment | none (serverbound ray trace/event data) | full |
| totemcounter | pop count on HUD/nametag/tab | docs: **1.12+** `[WEB]` |
| glint | recolor enchant glint | docs: **only 1.7–1.12** `[WEB]` |
| pingmarker | (protos exist, no public module) | no 1.8.9 handler `[LOCAL]` 34 |

---

## 3. Community server plugins (the real-world adoption evidence)

Metadata fetched 2026-12-18 `[WEB]`; module lists from local grep of each clone.

| Repo | License | Lang / Apollo dep | Modules used | What it does |
|---|---|---|---|---|
| https://github.com/Vaption/Armstrong | **GPL-3.0** | Java 8, `apollo-api 1.2.0`, `apollo-extra-adventure4 1.2.0` | **nametag, staffmod** | 4-line tiered nametags every 40 ticks (`NAMETAG.TICKS: 40`), permission tiers with weights, PlaceholderAPI, staff-mod toggle command, Lunar user list, optional `REQUIRE-LUNAR` kick. Descendant of `RefineDevelopment/LunarUtility`. |
| https://github.com/oyuh/lunarstuff | **no license** | Java, Spigot 1.21.4, `apollo-api 1.1.8`, BetterTeams 4.12.0, PlaceholderAPI 2.11.6 | **limb, nametag, richpresence, staffmod, team** | Hides limbs/armor, 3-line nametags from config, Discord rich presence every 5 s, staff-mode XRAY toggle, BetterTeams→Apollo team sync refreshed every tick. Description says used on SMP HUB's WW3 server. |
| https://github.com/al3xwarrior/LunarSkript | **no license** | Java, Skript 2.9.2 | **beam, staffmod, notification, nametag** | Skript elements: `showBeamWithId`, `removeAllBeams`, `removeBeamWithId`, enable/disable staff mods, `sendNotification`, `updateNametag`, `isOnLunar`. |
| https://github.com/CrystallicDev/Artemis-plugin | **MIT** | Java, fork of Apollo | **all Apollo modules** + Artemis bridge | Server companion of Artemis; adds `Apollo.getArtemis()` bridge: `isArtemis(uuid)`, hex chat, colored lightning. Platforms Bukkit/Velocity/Bungee/Minestom; README says no Folia (no 1.8.9 Folia). |
| https://github.com/Baba0bab/ApolloPlayerTransfer | **GPL-3.0** | Java 21, Velocity-CTD, `apollo-api 1.2.8` | **transfer** | On `ProxyPreShutdownEvent`, transfers `<1.20.5` Lunar players to the fallback proxy via `TransferModule#transfer`. No config of its own. |
| https://github.com/Shin-Ideal/LunarServerRedirect | **MIT** | Java | **transfer** | Server redirect through Apollo transfer. |
| https://github.com/txmydev/easy-apollo (Abyss Lunar Addon) | **no license** | Java 8, Bukkit 1.12, `apollo-api 1.1.4` | **border, chat, combat, cooldown, notification, serverrule, staffmod, team, title, waypoint** | HCF server addon; API + plugin; auto-downloads `apollo-bukkit` if absent and restarts on load error. |
| https://github.com/czQery/ToolKit | **CC-BY-SA-4.0** | Kotlin | **staffmod, waypoint, notification** (optional Apollo) | Uses `ApolloRegisterPlayerEvent` to enable `StaffMod`s per player, plus waypoints/notifications; also speaks legacy `lunarclient:pm` for client detection. |
| https://github.com/misieur/ClientLink | **GPL-3.0** | Java | **configurable, player world** via `apollo:json` | Feather-compatible server API; registers `lunar:apollo` + `apollo:json`, sends `UpdatePlayerWorldMessage` and `OverrideConfigurableSettingsMessage` as hand-built JSON with `@type`. |
| https://github.com/LunarClient/apollo-bucket-desync-fix | **no license file** | Java, packetevents | **packetenrichment** | Demo: consumes `PlayerUseItemBucketMessage` ray trace (`BlockHitResult`, `Direction`, `RayTraceResult`, `NetworkTypes.fromProtobuf`) to fix 1.7/1.8 bucket placement desync; replaces NMS bucket items. |
| https://github.com/xPao1dsko/AnimatedNametags2.1.0 | MIT | Java | detection only | Reads channel string `"lunarclient:apollo"` to hide a Lunar player's own nametag. (Official channel is `lunar:apollo`; the string in this plugin is its own constant `[WEB]`.) |

### 3.1 Client-side implementers (what a client must do)

**`CrystallicDev/Artemis`** (https://github.com/CrystallicDev/Artemis) `[WEB]` clone. No license file;
README keeps redistribution free with attribution. Forge 1.8.9 + an Ornithe port. Forge side has
module packages `beam, border, chat, coloredfire, cooldown, glint, glow, hologram, icon, inventory,
limb, marker, model, nametag, notification, team, vignette, waypoint`; Ornithe registers 13 handlers
(`Glow, Waypoint, Nametag, Hologram, Beam, Border, Cooldown, Team, Vignette, Marker, Notification,
ColoredFire, Limb`).

Constants worth copying `[WEB]`:
- `ApolloProtocol.CHANNEL = "lunar:apollo"`, `REGISTER_CHANNEL = "REGISTER"`,
  `TYPE_URL_PREFIX = "type.googleapis.com/"`.
- `ApolloBridge` parses `Any.parseFrom(payload)`, strips the type URL after the last `/`, dispatches
  by exact message name, logs unhandled types once.
- Exact handled type strings (Forge modules), e.g. `lunarclient.apollo.beam.v1.DisplayBeaconBeamMessage`,
  `...border.v1.DisplayBorderMessage`, `...coloredfire.v1.OverrideColoredFireMessage`,
  `...cooldown.v1.DisplayCooldownMessage`, `...glow.v1.OverrideGlowEffectMessage`,
  `...hologram.v1.DisplayHologramMessage`, `...limb.v1.HideBodyPartMessage`,
  `...marker.v1.DisplayMarkerMessage`, `...nametag.v1.OverrideNametagMessage`,
  `...notification.v1.DisplayNotificationMessage`, `...team.v1.UpdateTeamMembersMessage`,
  `...vignette.v1.DisplayVignetteMessage`, `...waypoint.v1.DisplayWaypointMessage`.

### 3.2 Pre-Apollo (legacy `com.lunarclient.bukkitapi`) plugins

These are historical only; `mizule-archive/LunarClientAPI` README says archived in favour of Apollo
`[WEB]`.

| Repo | License | Notes |
|---|---|---|
| https://github.com/TewPingz/LunarClientAPI | no license, archived | 2020 community Bukkit API |
| https://github.com/funkemunky/LunarClientAPI | GPL-3.0 | AgentManny's API release, 1.7.10–1.12.2 |
| https://github.com/mizule-archive/LunarClientAPI | GPL-3.0 | archived in favour of Apollo |
| https://github.com/ValoriomMX/LunarClientUtils | MIT | 2021 |
| https://github.com/FrozedClubDevelopment/LunarClientUtils | NOASSERTION | 2024, still `bukkitapi` |
| https://github.com/RefineDevelopment/LunarUtility | GPL-3.0 | 2024, uses `com.lunarclient.bukkitapi`; README points at Apollo; ancestor of Armstrong |
| https://github.com/seailz/LunarPlayerWaypoints | no license | legacy waypoint sender |

### 3.3 Lightweight JSON / proto codec libraries

| Repo | License | Notes |
|---|---|---|
| https://github.com/Oxtaly/lunar-apollo-protobuf | GPL-3.0 | Node protobufjs encoder/decoder generated from buf.build/lunarclient/apollo; exports `lunarclient.apollo.v1` types |
| https://github.com/TBHGodPro/LC-Apollo-JS | no license | TS library using `@buf/lunarclient_apollo.bufbuild_es`; `packets.d.ts` re-exports every module's messages |
| https://github.com/misieur/ClientLink | GPL-3.0 | manual `apollo:json` construction (see 3) |

---

## 4. Adoption tally (evidence, not marketing)

Counted across the 11 community server-side repos in §3 (official examples excluded; the Artemis
client counted separately below; one plugin can use several modules):

| Module | Independent plugins using it | Where |
|---|---:|---|
| staffmod | **5** | Armstrong, lunarstuff, LunarSkript, Abyss, ToolKit |
| nametag | **3** | Armstrong, lunarstuff, LunarSkript |
| notification | **3** | LunarSkript, Abyss, ToolKit |
| team | **2** | lunarstuff, Abyss |
| waypoint | **2** | Abyss, ToolKit |
| transfer | **2** | ApolloPlayerTransfer, LunarServerRedirect |
| beam | 1 | LunarSkript |
| border | 1 | Abyss |
| chat | 1 | Abyss |
| combat | 1 | Abyss |
| cooldown | 1 | Abyss |
| serverrule | 1 | Abyss |
| title | 1 | Abyss |
| limb | 1 | lunarstuff |
| richpresence | 1 | lunarstuff |
| packetenrichment | 1 | apollo-bucket-desync-fix |
| configurable | 1 | ClientLink (JSON) |

Client-side (Artemis) additionally exercises glow, hologram, marker, vignette, coloredfire,
inventory and glint, which no server plugin in the sample uses directly `[WEB]`.

No public open-source **game server** that vendors Apollo was found beyond these plugin stacks;
GitHub code search is unauthenticated-blocked (HTTP 401) and grep.app returned HTTP 429 in this
sweep `[WEB]` `no-data`. Repository search over `topic:lunar-client` (68 repos), `apollo in:readme
lunarclient` (35 repos) and `apollo-minestom` (1 repo) was used instead `[WEB]`.

---

## 5. Ranked top-10: what to take next

Ranking weighs documented real-server use (§4), 1.8.9 support, and how much renderer work our
current codec/renderer already covers. `[INFERRED]` ordering, `[WEB]` evidence.

1. **Nametag override renderer.** Source: `LunarClient/Apollo` `common/.../module/nametag/` +
   Armstrong `NametagTask.java` (4 lines, 40-tick refresh, tier weights). 3 plugins, simplest text
   stack, currently `Unsupported` in our codec. Highest value per line of code.
2. **StaffMod full semantics.** Sources: Apollo `StaffModModule`/`StaffMod` enum, Armstrong
   `LunarStaffCommand`, lunarstuff `StaffManager`, LunarSkript `enableStaffMods`. 5 plugins; we
   have the codec but must confirm XRAY/BHOP/NAMETAGS behavior (`enabledByDefault` flag).
3. **TeamView render.** Sources: `TeamApiExample.java`, lunarstuff `TeamManager` (BetterTeams,
   refresh every tick), Abyss `AbyssTeamModule`. 2 plugins + client; we have the codec.
4. **Chat & Inventory buttons.** Sources: `example/bukkit/{api,json,proto}/.../chatbuttons/*` and
   `inventorybuttons/*`, Abyss `AbyssChatModule`, Artemis `chat/` + `inventory/`. Shared
   `Button`/`ButtonContent`/`ButtonTooltip` model; needed for menus on HCF/hub servers.
5. **Transfer (request/response).** Sources: Apollo `TransferModule` + `TransferApiExample`,
   ApolloPlayerTransfer `ApolloPlayerTransfer.java`, LunarServerRedirect. 2 plugins; proxy ops
   depend on it; round-trip request/response needs serverbound handling.
6. **Limb hiding.** Source: Apollo `LimbModule`, `LimbApiExample`, lunarstuff `LimbManager`,
   Artemis `LimbModule`. Cheap per-uuid mask, visible immediately.
7. **Marker + Hologram world billboards.** Sources: `MarkerApiExample` (block/player/item/entity
   targets, 12 client cap), `HologramApiExample`, Artemis `MarkerModule`/`HologramModule`. Shared
   text billboard renderer; used by clients even where plugins are rare.
8. **Vignette.** Sources: `VignetteApiExample` (`textures/misc/pumpkinblur.png`, 0.75), Artemis
   `VignetteModule`. Trivial fullscreen texture; good regression test for resource-location paths.
9. **Configurable/JSON path hardening.** Sources: `example/bukkit/json/.../JsonPacketUtil.java`,
   ClientLink `JsonPacketUtil.java` + `ApolloPlayerJsonListener.java`. Real servers without the
   plugin still send `apollo:json`; our client should accept both transports (`research/44` §3).
10. **PacketEnrichment serverbound ray trace.** Sources: `apollo-bucket-desync-fix`
    (`ApolloItemBucket.java`, `BucketPlaceManager.java`, `PlayerUseItemBucketMessage`), Apollo
    `packetenrichment` impl. Needed to understand what modern servers expect from 1.8.9 clients
    (bucket desync fix is an official Lunar demo).

Honourable mentions: HeightLimit (HUD + overlay), Stopwatch/Timer (HUD text), TotemCounter (1.12+
only per docs), Glow (Artemis only), ColoredFire (Artemis only), ModStatus private API.

---

## 6. Gaps / no-data

- **GitHub code search:** HTTP 401 without auth (same as `research/54`) `[WEB]`.
- **grep.app:** HTTP 429 in this sweep `[WEB]`.
- **open-source game servers using Apollo:** none found beyond the plugin stacks above `no-data`.
- **Sponge platform:** docs image only; no module, no Maven artifact `[INFERRED]`.
- **`apollo-bukkit`/`apollo-velocity`/`apollo-bungee`/`apollo-folia` on Maven:** 404; distribute via
  the download page `[WEB]`.
- Artemis license is not a standard SPDX license (README terms only) `[WEB]`; treat as reference.
- Armstrong/lunarstuff/LunarSkript/Abyss have no or restrictive licenses; read for protocol facts,
  do not copy code `[WEB]`.

## Sources (all accessed 2026-12-18)

- `[WEB]` https://github.com/LunarClient/Apollo (MIT, v1.3.0) and https://buf.build/lunarclient/apollo
- `[WEB]` https://repo.lunarclient.dev/com/lunarclient/{apollo-api,apollo-common,apollo-protos,apollo-minestom}/maven-metadata.xml
- `[WEB]` https://lunarclient.dev/apollo/developers/{general,events,options,modules,mods,private-modules,minestom,lightweight/json} and https://lunarclient.dev/apollo/downloads
- `[WEB]` community repos named inline in §3.
- `[LOCAL]` `research/44-apollo-plugin-study.md`, `research/63-apollo-protos-public.md`, `research/93-lunar-protocol-proto-inventory.md`, `research/34-lunar-apollo-rendering-re.md`.
