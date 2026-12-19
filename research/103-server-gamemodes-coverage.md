# 103 - Server gamemode coverage matrix (Lunar parity register)

Date: 2026-12-18. Scope: research only. This file extends `docs/SERVER-FEATURES.md`
(the start of the register) into an exhaustive matrix of every server gamemode Lunar
supports, what Lunar shows in each, where the data comes from, the exact Lunar option
names, and the current state of this repo.

Evidence tags used in every table:

- `[LOCAL]` - read from artifacts or source in this repo (paths in section 1).
- `[WEB]` - Lunar/Hypixel public docs, the Lunar server-mappings CDN, or live player counts.
- `[INFERRED]` - reasoned from the above, not directly stated by an artifact.

Nothing here is invented as data: a field the server does not send is never claimed. Where a
"what Lunar shows" claim is inferred from a module name/option rather than from a description
string, it carries `[INFERRED]`.

---

## 1. Sources

Local:

- `research/data/lunar-modules-options.json` - `lunar.jar 2.23.41`, 102 top-level mods,
  1,553 options. The option names in section 4 come from here.
- `java/ojbs-helper/assets/lunar-lang/lang/lunar/en_US.json` - 398 `features` entries and
  4,243 `settings` keys. Feature names, HUD child ids and descriptions.
- `research/17/lunar-harvest/` - extracted `lunar.jar` assets and `install/offline/multiver`
  data:
  - `install/offline/multiver/hypixel/quickplay.json` - 22 Hypixel games, 115 modes.
  - `install/offline/multiver/hypixel/teamview.json` - Team View party-support and blacklist
    game types.
  - `install/offline/multiver/hypixel/bedwars.json` - per-map bed locations (18 maps) and
    build heights.
  - `install/offline/multiver/hypixel/skyblock/` - 37 data files including
    `tab-widgets.json` (45 widgets).
  - `install/offline/multiver/tier-tagger.json` - tier gamemodes for Lunar, MCTiers,
    PvPHQ and subtiers.
  - `install/offline/multiver/user-message-patterns.json` - named chat shapes
    (`hypixel`, `hypixelSkyBlock`, `hypixelPit`, ...).
  - `install/offline/multiver/waypoint-patterns.json` - coordinate chat patterns,
    including the `hcf` pattern.
  - `install/offline/multiver/kill-sound-chat-patterns.json` - Hypixel kill patterns for
    `BEDWARS`, `SKYWARS`, `DUELS`.
  - `jar/assets/profiles/{arena_pvp,hypixel_skyblock,uhc}/mods.json` - Lunar's stock
    per-activity mod sets.
  - `install/textures/assets/lunar/icons/hypixel/*.webp` - 25 Hypixel game icons.
- `crates/ojbs-core/src/` - `modules.rs` (121 registry rows, 23 implemented),
  `hcf.rs`, `teamview.rs`, `hypixel.rs`, `chat_patterns.rs`, `game_state.rs`,
  `server_mappings.rs`, `apollo/team.rs`, `apollo/nametag.rs`.
- `crates/ojbs-hud/src/` - `hud_modules.rs` (23 core HUD rows), `hud_extras.rs`
  (11 HUD-only extras).
- `java/ojbs-helper/src/` - `OjbsHelper.java` (HUD table, 66 elements),
  `OjbsWorld.java` (world/nametag render), `OjbsScreen.java` (mod menu).
- `research/81-module-parity-matrix.md`, `research/82-hud-editor-parity-matrix.md`,
  `research/56-lunar-hud-exact-port.md`, `research/60-lunar-reversal-code-map.md`.

Web:

- Lunar Apollo docs, `https://lunarclient.dev/apollo/developers/mods/hypixelbedwars` and the
  mods index (102 documented mods; `uhc-overlay`, `sba`, `neu` are legacy and have no page).
- Lunar server mappings, `https://servermappings.lunarclientcdn.com/servers.json`
  (1,502 entries, fetched 2026-12-18).
- Live Hypixel counts, `https://hytrack.me` (snapshot 2026-12-18: 22,323 players).

---

## 2. Gamemode inventory

### 2.1 Hypixel catalog (Lunar `quickplay.json`, 22 games / 115 modes) [LOCAL]

Live players are one `hytrack.me` snapshot [WEB]; they move constantly and are only used for
priority ordering.

| Hypixel game | quickplay modes | Live players | Lunar first-class evidence [LOCAL] |
|---|---:|---:|---|
| SkyBlock | - | 12,478 | `SKYBLOCK` mod (80 opts) + `SBA` (90) + `NEU` (1) + 45 tab widgets + 50 HUD children + Skyblock profile |
| Bed Wars | 7 | 2,715 | `HYPIXEL_BEDWARS` mod (10 opts) + 4 child HUDs + `HEIGHT_LIMIT_BEDWARS` + `HYPIXEL_STATS_BEDWARS` |
| Housing | - | 839 | Team View blacklist only; no module |
| Arcade | 23 | 583 | Team View blacklist; quickplay |
| SMP | - | 520 | Team View party support; quickplay |
| Prototype | 1 | 439 | Team View blacklist; quickplay |
| Duels | 28 | 391 | `HYPIXEL_STATS_DUELS` + `HEIGHT_LIMIT_BRIDGE` + Tier Tagger + quickplay |
| Build Battle | 5 | 326 | Team View blacklist; quickplay |
| The Pit | - | 224 | `hypixelPit` chat pattern; Team View blacklist |
| Murder Mystery | 4 | 206 | `HYPIXEL_STATS_MURDER_MYSTERY` + Team View blacklist + quickplay |
| SkyWars | 8 | 168 | `HYPIXEL_STATS_SKYWARS` + kill sounds + quickplay |
| TNT Games | 5 | 136 | Team View blacklist; quickplay |
| Wool Games | 3 | 56 | Team View blacklist; quickplay |
| Blitz SG | 2 | 39 | Team View blacklist; quickplay |
| Cops and Crims | 5 | 30 | Team View blacklist; quickplay |
| UHC | 3 | 29 | `UHC_OVERLAY` mod (6 opts) + UHC profile + Team View blacklist |
| Mega Walls | 2 | 28 | Team View blacklist; quickplay |
| Classic Games | 9 | 4 | Team View blacklist; quickplay |
| Smash Heroes | 5 | 1 | Team View blacklist; quickplay |
| Warlords | 3 | 1 | Team View blacklist; quickplay |
| Speed UHC | 2 | 0 | Team View blacklist; quickplay |
| Main Lobby / Limbo / Replay / AFK | - | 3,110 combined | not gamemodes |

### 2.2 Lunar server-mapping `gameTypes` (32 types across 1,502 servers) [WEB]

This is Lunar's own category vocabulary for non-Hypixel servers. A server can carry several.

| gameType | servers | gameType | servers |
|---|---:|---|---:|
| PvP | 949 | KitPvP | 66 |
| Survival | 833 | Roleplay | 64 |
| Minigames | 444 | Adventure | 59 |
| Skyblock | 214 | Parkour | 57 |
| Prison | 130 | HCF | 55 |
| PvE | 118 | Casual | 55 |
| Practice | 112 | Crystal PvP | 43 |
| Factions | 109 | BoxPvP | 38 |
| Competitive | 85 | Lifesteal | 37 |
| UHC | 81 | Hardcore | 36 |
| Creative | 78 | Anarchy | 24 |
| Open World | 77 | OneBlock | 20 |
| | | Tycoon | 18 |
| | | Vanilla | 16 |
| | | MMORPG | 16 |
| | | Towny | 12 |
| | | Soup PvP | 12 |
| | | Cobblemon | 6 |
| | | Earth | 6 |
| | | Modded | 3 |

Single-server modes named by Hypixel but not by the mapping vocabulary (Bedwars, SkyWars,
Duels, Murder Mystery, Pit, Housing, Arcade) are covered through the Hypixel integration and
generic parsing, not through a mapping category.

### 2.3 First-class vs generic support

Lunar has a dedicated first-class mod for exactly five mode families:

1. Hypixel SkyBlock (`skyblock`, `sba`, `neu`, tab widgets, dungeon assets).
2. Hypixel Bed Wars (`hypixel-bedwars`, its four child HUDs, Bedwars height limit, stats).
3. Hypixel UHC (`uhc-overlay`; the UHC profile enables it).
4. Hypixel PvP ladders through Hypixel Stats (`Bed Wars`, `SkyWars`, `Duels`,
   `Murder Mystery`) plus Tier Tagger for practice/duel tiers.
5. HCF/factions/tiers through Team View, Apollo Team, Markers and the `hcf` waypoint chat
   pattern - no dedicated module, but named data and named parsing.

Every other mode is served by the generic mods: Scoreboard, Tab Editor, Boss Bar, Cooldowns,
Titles, Chat, Team View, Markers, Nametag, Quickplay, PvP Info, Playtime, Day Counter.

---

## 3. Mode-by-mode matrix

`Repo` is this repo's state for that mode's Lunar surface:
`FULL` / `PARTIAL` / `ROW-ONLY` / `MISSING`. Module-level detail is in section 5.

### 3.1 Hypixel modes

| Mode | What Lunar shows | Data source | Lunar surface | Repo |
|---|---|---|---|---|
| **SkyBlock** | Action-bar stat HUDs; 50 HUD children (health, mana, defense/EHP, speed, vitality, quiver, visitor, composter, powder, dungeon blessings/milestones, wither health, Storm/tick timers, Livid solver, terminal status/splits, revive, unopened chests, death counter, farming, fishing, angle, bingo, skill progress/globe/XP, raffle, nether boss respawn, spider rain, Jacob's contest, greenhouse growth, harvest feast, Hoppity egg, Scatha, whispers, Diana mobs); dungeon map; item-lore overlays (dungeon quality, item id, price); menu solvers; SBA and NEU overlays; boss/miniboss alerts; slayer boss timer; waypoints; profile viewer | Action bar, tab list (45 widgets), sidebar, chat, item NBT/lore, inventory menus, Apollo `SkyblockService` (`BroadcastDungeonUpdate`), price API (`api.lunarclientprod.com/game/skyblock/lowest-bins`) | `skyblock` 80 opts; `sba` 90; `neu` 1; `SKYBLOCK_TAB_WIDGET_CHILD`; `SKYBLOCK_*` HUD children | **ROW-ONLY** (`skyblock`); **MISSING** (`sba`, `neu`); data loaders in `hypixel.rs` |
| **Bed Wars** | Coloured beds, practice colour, hardcore hearts after bed loss, hide food/armour bars, trap alert + colours + mute; Resource Counter (inventory + ender chest); Upgrade Display (sharpness, protection, haste, forge, regeneration, feather falling, damage, traps); Team Display (teammate health); Timers; height-limit overlay; stats HUD (level, W/L, WLR, K/D, KDR, finals, FKDR, beds, BBLR, winstreak, games, average game time, session time, XP/h, coins, souls, heads, tokens); TNT countdown; kill sounds; quickplay | Tab list (team + stats), sidebar (upgrades, next events, timers), inventory/ender chest (resources), chat (trap/bed alerts), item lore, Hypixel API (stats), `bedwars.json` (18 maps, beds, build heights) | `hypixel-bedwars` 10 opts; `HYPIXEL_BEDWARS_{RESOURCE_COUNTER,UPGRADE_DISPLAY,TEAM_DISPLAY,TIMERS_CHILD_HUD}`; `HYPIXEL_STATS_BEDWARS`; `HEIGHT_LIMIT_BEDWARS`; `tnt-countdown`; `kill-sounds`; `quickplay` | **ROW-ONLY** |
| **SkyWars** | Hypixel Stats SkyWars HUD (wins, losses, WLR, kills, deaths, KDR, winstreak, games, XP, coins, souls, heads); kill sounds; quickplay; Team View blacklisted | Tab list, sidebar, chat, Hypixel API | `HYPIXEL_STATS_SKYWARS`; `kill-sounds`; `quickplay` | **ROW-ONLY** |
| **Duels** | Hypixel Stats Duels HUD; Tier Tagger on duels/practice players; Bridge height limit; kill sounds; quickplay (28 modes); PvP Info | Tab list, sidebar, chat, Hypixel API, tier API (`thirdpartycache.lunarclientprod.com/tier-tagger/...`) | `HYPIXEL_STATS_DUELS`; `tier-tagger` 24 opts; `HEIGHT_LIMIT_BRIDGE`; `pvp-info`; `kill-sounds` | **ROW-ONLY** |
| **Murder Mystery** | Hypixel Stats Murder Mystery HUD (murderer/detective/innocent/survivor/infected games); quickplay; Team View blacklisted; chat tabs | Tab list, sidebar, chat, Hypixel API | `HYPIXEL_STATS_MURDER_MYSTERY`; `quickplay`; `CHAT_TAB_*` | **ROW-ONLY** |
| **The Pit** | Pit chat parsing, scoreboard/tab, Team View blacklisted; no dedicated module | Chat (`hypixelPit` pattern), tab, sidebar | `chat`; `tab`; `scoreboard` | **PARTIAL** (generic only) |
| **UHC** | UHC Overlay scales gold ingot/nugget/ore, golden apple and skull; UHC profile; Team View blacklisted; quickplay | Inventory/hotbar item render; sidebar timer | `uhc-overlay` 6 opts | **MISSING** |
| **Housing** | Team View blacklisted; otherwise generic HUD | Tab, sidebar, chat | `tab`; `scoreboard`; `chat` | **PARTIAL** (generic only) |
| **Arcade** | 23 quickplay modes; Team View blacklisted; generic HUD | Tab, sidebar, chat | `quickplay`; `tab`; `scoreboard` | **PARTIAL** (generic only) |
| **SMP** | Team View always shows the party; quickplay; generic HUD | Tab, sidebar, chat, Apollo team | `team-view`; `quickplay` | **PARTIAL** (generic only) |
| **Build Battle / TNT Games / Wool Games / Blitz SG / Cops and Crims / Mega Walls / Warlords / Smash Heroes / Classic Games / Speed UHC / Prototype** | Quickplay entry, Team View blacklist, generic scoreboard/tab/bossbar/cooldowns/titles | Tab, sidebar, chat | `quickplay`; `tab`; `scoreboard`; `bossbar`; `cooldowns`; `titles` | **PARTIAL** (generic only) |

Hypixel-wide mods (`hypixel-mod`, 26 options) apply in every Hypixel mode: Auto GG / Anti
GG, Auto Friend, Auto Tip, Auto Who, Level Head, Hypixel autocomplete, Bedwars levels format,
chat channel hiding (team/party/guild/shout/spectator/private), lobby statuses, join/leave
messages, Soul Well and Mystery Box announcements. **Repo: ROW-ONLY.**

### 3.2 Network modes

| Mode | What Lunar shows | Data source | Lunar surface | Repo |
|---|---|---|---|---|
| **HCF** | Faction name + DTR on nametags; own-faction HUD (faction, DTR, lives, balance, focus, rally, KOTH); team view / teammate markers; KOTH, Citadel, Hell and conquest timers; DTR colours by raidable state | Tab list, sidebar, chat (`/f show`, DTR updates), Apollo `team.v1`, waypoint `hcf` chat pattern | `team-view` (5 opts), `nametag` (10), `markers` (23), `tab`, `scoreboard`, Team/Apollo team module | **PARTIAL** - full `hcf.rs` parser, no row, no bridge, no HUD, no nametag |
| **Factions** | Same shapes as HCF minus DTR normally; faction roster, team colours, teammate markers | Tab list, sidebar (`/f show`), chat, Apollo team | `team-view`, `markers`, `tab`, `scoreboard` | **PARTIAL** (HCF parser covers `[Faction] Player`) |
| **Prison** | No dedicated Lunar module. Generic HUD: rank/prefix, mine and reset timers, kit cooldowns, sell/balance, boss bars, titles, cooldown HUD | Sidebar, tab list, chat, boss bar, item lore | `scoreboard`, `tab`, `bossbar`, `cooldowns`, `titles`, `chat` | **PARTIAL** (generic) |
| **KitPvP** | Generic HUD; PvP Info; Tier Tagger on some networks | Tab, sidebar, chat | `pvp-info`, `tier-tagger`, `scoreboard`, `tab` | **PARTIAL** (generic) |
| **Practice** | Tier Tagger (bridge, sumo, boxing, nodebuff, builduhc, emeraldrush, fireballfight, bedfight, ...); PvP Info; combo/reach/ping HUDs | Chat, tab, scoreboard, tier API | `tier-tagger`, `pvp-info`, `combo`, `reach-display`, `ping` | **PARTIAL** (generic) |
| **UHC (non-Hypixel)** | UHC Overlay; generic timer/scoreboard; team view | Sidebar, tab, chat | `uhc-overlay`, `scoreboard`, `team-view` | **MISSING** (`uhc-overlay`) |
| **Skyblock (non-Hypixel)** | Generic sidebar/tab HUD, bazaar/AH lore helpers where the server uses the same text | Sidebar, tab, chat, item lore | `scoreboard`, `tab`, `chat` | **PARTIAL** (generic) |
| **Anarchy** | Coordinates/waypoints, generic HUD; no team features by design | Tab, chat, position | `coordinates`, `waypoints`, `scoreboard` | **PARTIAL** (generic) |
| **Survival / SMP** | Generic HUD; Team View for parties/friends; waypoints | Tab, chat, Apollo team | `team-view`, `waypoints`, `scoreboard` | **PARTIAL** (generic) |
| **Minigames** | Generic scoreboard/tab/bossbar/titles/cooldowns | Sidebar, tab, chat | `scoreboard`, `tab`, `bossbar`, `titles`, `cooldowns` | **PARTIAL** (generic) |
| **Lifesteal** | Generic HUD; faction/team-ish tab parsing; hearts lore | Tab, sidebar, chat, item lore | `scoreboard`, `tab`, `team-view` | **PARTIAL** (generic) |
| **Crystal PvP** | Tier Tagger `CRYSTAL`; PvP Info; ping/combo/reach | Chat, tab, tier API | `tier-tagger`, `pvp-info` | **PARTIAL** (generic) |
| **BoxPvP / Soup PvP** | Generic scoreboard/tab/chat | Sidebar, tab | `scoreboard`, `tab` | **PARTIAL** (generic) |
| **OneBlock / Towny / MMORPG / Parkour / Creative / Roleplay / Hardcore / Competitive / PvE / Open World / Casual / Adventure / Vanilla / Cobblemon / Earth / Modded** | Generic HUD only; no Lunar-specific overlay exists | Sidebar, tab, chat | `scoreboard`, `tab`, `bossbar`, `cooldowns`, `titles` | **PARTIAL** (generic) |

---

## 4. Exact Lunar option names (mode-relevant modules)

From `research/data/lunar-modules-options.json` [LOCAL]. Full lists, in catalog order.

### 4.1 Hypixel modules

`hypixel-bedwars` (10): `enabled`, `colored-beds`, `enable-practice-color`,
`bw-hardcore-hearts`, `bw-hide-food-bar`, `bw-hide-armor-bar`, `custom-trap-alert`,
`mute-alert-sound`, `alert-primary-color`, `alert-sub-color`.

`hypixel-mod` (26): `enabled`, `remove-guild-on-tab`, `remove-guild-motd`,
`short-channel-names`, `auto-friend`, `auto-tip`, `auto-g-g`, `anti-g-g`, `auto-who`,
`level-head`, `hypixel-autocomplete`, `level-color`, `level-head-number-color`,
`level-above`, `use-bedwars-levels-format`, `hide-private-messages`, `hide-team-chat`,
`hide-party-chat`, `hide-guild-chat`, `hide-shout`, `hide-spectator-chat`,
`remove-lobby-statuses`, `hide-join-messages`, `hide-leave-messages`,
`hide-soul-well-announcements`, `hide-mystery-box-announcements`.

`hypixel-stats` (1): `enabled`. Child HUD ids from the lang file:
`HYPIXEL_STATS_BEDWARS`, `HYPIXEL_STATS_SKYWARS`, `HYPIXEL_STATS_DUELS`,
`HYPIXEL_STATS_MURDER_MYSTERY`.

`skyblock` (80): `enabled`, `skyblock-alert-scale`, `middle-click-armor-fix`,
`skyblock-autocomplete-warps`, `skyblock-hide-hearts`, `skyblock-hide-absorb`,
`only-movers-on-skyblock`, `skyblock-subject-color`, `skyblock-separator-color`,
`skyblock-value-color`, `fix-lava-bobber`, `skyblock-use-tick-timers`,
`skyblock-line-thickness`, `custom-chime-volume-enabled`, `custom-chime-volume`,
`auto-copy-rare-drops`, `sky-block-middle-click-items`, `sky-block-creation-date`,
`sky-block-item-id`, `skyblock-hide-ex-coops`, `skyblock-hide-magic-soup-messages`,
`skyblock-hide-players-near-n-p-cs`, `skyblock-hide-others-gifts`, `skyblock-adblock`,
`skyblock-hide-hunger`, `skyblock-hide-armor`, `griffin-burrow-estimates`,
`burrow-estimate-color`, `burrow-estimate-line`, `burrow-estimate-beam`,
`burrow-estimates-prioritize-player-waypoints`, `burrow-warp-to-nearest-alert`,
`burrow-mob-color`, `burrow-treasure-color`, `burrow-start-color`,
`burrow-unknown-color`, `burrow-beam`, `highlight-glowing-mushrooms`,
`sky-block-wishing-compass`, `sky-block-finished-commissions`,
`sky-block-metal-detector`, `sky-block-metal-detector-line`,
`replace-lava-with-water-crimson`, `replace-lava-with-water-everywhere`,
`skyblock-fishing-hide-players`, `skyblock-fishing-hotspot-locator`,
`slayer-boss-timer`, `slayer-mini-boss-alert`, `inactive-effigy-waypoints`,
`vampire-steak-display`, `vampire-ichor-display`, `gravity-well-waypoints`,
`show-kuudra-health`, `highlight-end-nodes`, `show-giant-h-p-at-feet`,
`show-professor-guardian-h-p`, `skyblock-dungeon-quality`,
`skyblock-secrets-collected`, `skyblock-hide-non-starred`,
`skyblock-terminal-split-timers`, `enable-dungeon-routes`,
`default-secret-routes-enabled`, `secret-routes-names-at-start`,
`secret-routes-name-color`, `secret-routes-disable-help-text`,
`secret-routes-allow-pearling`, `secret-routes-disable-superboom`,
`secret-routes-disable-block`, `secret-routes-disable-lever`,
`secret-routes-disable-etherwarp`, `secret-routes-disable-secret`,
`secret-routes-disable-misc`, `secret-routes-disable-pearls`,
`hide-midas-staff`, `hide-falling-blocks`, `sb-menu-click-to-command`,
`skyblock-bow-reequip`, `skyblock-hide-random-bossbars`, `taller-crops`,
`dungeon-secrets-collected`.

`sba` (90): `enabled`, `hide-health-bar`, `hide-food-bar`, `hide-pet-health-bar`,
`skeleton-helmet-bars`, `cooldown-prediction`, `leg-monkey-lvl100`, `compact-tab-list`,
`show-item-cooldowns`, `use-lunar-cooldowns`, `hide-true-defense`, `special-zealot-alert`,
`zealot-counter-explosive-bow-support`, `zealot-color-boolean`, `zealot-color`,
`lock-slots`, `stop-dropping-selling-rare-items`, `avoid-blinking-night-vision`,
`make-backpack-inventories-colored`, `fishing-sound-indicator`,
`change-bar-color-for-potions`, `color-ender-chest-in-end`, `end-ender-chest-color`,
`outbid-alert-sound`, `outbid-alert-sound-in-other-games`, `hide-other-player-presents`,
`entity-glow`, `dropped-items-glow`, `dropped-items-glow-on-island`,
`hide-sven-pup-nametags`, `hide-players-in-lobby`, `hide-spawn-point-players`,
`hide-bones`, `bigger-fishing-wake`, `stop-rat-sounds`, `stop-only-rat-squeak`,
`fishing-particle-overlay`, `fishing-particle-overlay-color`, `dungeon-teammates-glow`,
`critical-health-dungeon-teammate-warning`, `show-dungeon-teammate-name-overlay`,
`show-healing-circle-wall`, `healing-circle-opacity`, `stop-bonzo-staff-sounds`,
`show-salvage-essences-counter`, `reset-salvaged-essences-after-leaving-menu`,
`change-dungeon-map-zoom-with-keyboard`, `hide-enchant-description`,
`enable-message-when-breaking-park`, `show-backpack-preview`,
`show-backpack-holding-shift`, `backpack-preview-ah`, `cake-bag-preview`,
`backpack-opening-sound`, `fancy-warp-menu`, `warp-advanced-mode`,
`disable-enderman-teleportion-effect`, `hide-grey-enchants`, `show-item-anvil-uses`,
`replace-roman-numerals-with-numbers`, `dont-replace-roman-numerals-in-item-name`,
`show-enchantments-reforges`, `show-broken-fragments`,
`show-base-stat-boost-percentage`, `base-stat-boost-color-by-rarity`,
`show-item-dungeon-floor`, `show-rarity-upgraded`, `show-stacking-enchant-progress`,
`show-sword-kills`, `enchantment-lore-parsing`, `highlight-special-enchantments`,
`show-experimentation-table-tooltips`, `developer-mode`, `show-sky-block-item-i-d`,
`dont-reset-cursor-inventory`, `show-personal-compactor-preview`, `reforge-filter`,
`show-ender-chest-preview`, `disable-empty-glass-panes`,
`disable-teleport-pad-messages`, `disable-magical-soup-messages`, `disable-mort-messages`,
`disable-boss-messages`, `disable-spirit-sceptre-messages`, `player-symbols-in-chat`,
`show-profile-type`, `show-nether-faction`, `trevor-the-trapper-features`,
`trevor-highlight-tracked-entity`, `trevor-show-quest-cooldown`.

`neu` (1): `enabled`.

`uhc-overlay` (6): `enabled`, `gold-ingot-scale`, `gold-nugget-scale`, `gold-ore-scale`,
`gold-apple-scale`, `skull-scale`.

### 4.2 Cross-mode modules

`team-view` (5): `enabled`, `apollo-teams`, `teamview-hypixel`, `hypixel-team-color`,
`hypixel-party-color`.

`tier-tagger` (24): `enabled`, `switch-order`, `combine-separate-nametags`,
`color-h-t1`, `color-m-t1`, `color-l-t1`, `color-h-t2`, `color-m-t2`, `color-l-t2`,
`color-h-t3`, `color-m-t3`, `color-l-t3`, `color-h-t4`, `color-m-t4`, `color-l-t4`,
`color-h-t5`, `color-m-t5`, `color-l-t5`, `mc-tiers-format`, `suffix`, `separate-nametag`,
`show-gm-icons`, `show-region`, `show-retired`.

`markers` (23): `enabled`, `ding-volume-self`, `ding-volume-others`,
`middle-click-remove`, `chat-notify`, `lunar-notify`, `team-members`, `scoreboard-teams`,
`apollo-teams`, `color-teams`, `hypixel-party`, `lunar-friends`, `scale`,
`visible-duration`, `animate-marker`, `compact-mode`, `text-shadow`, `background`,
`background-color`, `marker-color`, `danger-marker-color`, `info-marker-color`,
`interest-marker-color`.

`tab` (27): `enabled`, `toggle-key-tab`, `disable-header`, `display-player-head`,
`disable-footer`, `hide-n-p-c`, `show-lunar-icons-on-right`, `header-color`,
`footer-color`, `background-color`, `ping-row`, `rows-color`, `highlight-own-name`,
`name-color`, `name-shadow`, `move-self-to-top`, `hide-ping`, `hide-ping-if-over500`,
`display-ping-as-number`, `ping-number-shadow`, `dynamic-ping-color`,
`low-ping-number-color`, `medium-ping-number-color`, `high-ping-number-color`,
`extreme-ping-number-color`, `ping-number-color`, `tab-logo`.

`scoreboard` (12): `enabled`, `scale`, `numbers`, `hide-scoreboard`, `text-shadow`,
`border-thickness`, `border`, `lock-to-vanilla-position`, `display-toggle-message`,
`background-color`, `header-color`, `border-color`.

`bossbar` (8): `enabled`, `scale`, `render-bar`, `render-boss-text`, `custom-boss-bar`,
`bar-color`, `lock-to-vanilla-position`, `use-minecraft-g-u-i-scale`.

`cooldowns` (6): `enabled`, `scale`, `cooldown-circle-start-color`,
`cooldown-circle-end-color`, `cooldown-edge-color`, `text-color`.

`titles` (10): `enabled`, `scale`, `show-in-hud-editor`, `title-color`,
`subtitle-color`, `keep-title-centered`, `show-title`, `show-subtitle`,
`lock-to-vanilla-position`, `use-minecraft-g-u-i-scale`.

`playtime` (15): `enabled`, `scale`, `text-shadow`, `brackets`, `bracket-color`,
`background`, `static-background-width`, `static-background-height`, `background-width`,
`background-height`, `border`, `border-thickness`, `border-color`, `background-color`,
`text-color`.

`day-counter` (16): `enabled`, `scale`, `use-world-type`, `text-shadow`, `brackets`,
`bracket-color`, `background`, `static-background-width`, `static-background-height`,
`background-width`, `background-height`, `border`, `border-thickness`, `border-color`,
`background-color`, `text-color`.

`quickplay` (1): `enabled`.

`pvp-info` (2): `enabled`, `reset-on-world-change`.

`nametag` (10): `enabled`, `nametag-shadow`, `nametag`, `toggle-nametags`,
`hide-nametags-in-f1`, `nametag-background-opacity`, `hide-nametag-f5-passengers`,
`replace-own-nametag-color`, `own-nametag-color`, `nametag-logo`.

### 4.3 HUD children and tab widgets

Bed Wars child HUDs: `HYPIXEL_BEDWARS_RESOURCE_COUNTER_CHILD`,
`HYPIXEL_BEDWARS_UPGRADE_DISPLAY_CHILD`, `HYPIXEL_BEDWARS_TEAM_DISPLAY_CHILD`,
`HYPIXEL_BEDWARS_TIMERS_CHILD_HUD`.

Hypixel Stats child HUDs: `HYPIXEL_STATS_BEDWARS`, `HYPIXEL_STATS_SKYWARS`,
`HYPIXEL_STATS_DUELS`, `HYPIXEL_STATS_MURDER_MYSTERY`.

SkyBlock HUD children (50, lang keys ending `_HUD`): `SKYBLOCK_ANGLE_HUD`,
`SKYBLOCK_ARROW_POISON_HUD`, `SKYBLOCK_BINGO_HUD`, `SKYBLOCK_CAUGHT_CRITTERS_HUD`,
`SKYBLOCK_COMPOSTER_HUD`, `SKYBLOCK_CRITTER_CHECKLIST_HUD`, `SKYBLOCK_CROP_TRACKER_HUD`,
`SKYBLOCK_DEATH_COUNTER_HUD`, `SKYBLOCK_DEF_HUD`, `SKYBLOCK_DEPLOYABLE_HUD`,
`SKYBLOCK_DIANA_MOB_HUD`, `SKYBLOCK_DUNGEON_BLESSING_HUD`,
`SKYBLOCK_DUNGEON_MILESTONE_HUD`, `SKYBLOCK_FARMING_HUD`, `SKYBLOCK_FISHING_BAIT_HUD`,
`SKYBLOCK_FISHING_INFO_HUD`, `SKYBLOCK_FISHING_REEL_TIMER_HUD`,
`SKYBLOCK_GREENHOUSE_GROWTH_HUD`, `SKYBLOCK_HARVEST_FEAST_TRACKER_HUD`,
`SKYBLOCK_HEALTH_HUD`, `SKYBLOCK_HOPPITY_EGG_HUD`, `SKYBLOCK_INVINCIBILITY_HUD`,
`SKYBLOCK_JACOBS_CONTEST_HUD`, `SKYBLOCK_KUUDRA_ARMOR_STACKS_HUD`,
`SKYBLOCK_LEGION_HUD`, `SKYBLOCK_LIVID_SOLVER_HUD`, `SKYBLOCK_MANA_HUD`,
`SKYBLOCK_NETHER_BOSS_HUD`, `SKYBLOCK_POWDER_TRACKER_HUD`, `SKYBLOCK_QUIVER_HUD`,
`SKYBLOCK_RAFFLE_TASKS_HUD`, `SKYBLOCK_REVIVE_HUD`, `SKYBLOCK_SCATHA_TRACKER_HUD`,
`SKYBLOCK_SKELETON_HELMET_HUD`, `SKYBLOCK_SKILL_GLOBE_HUD`,
`SKYBLOCK_SKILL_PROGRESS_BAR_HUD`, `SKYBLOCK_SKILL_PROGRESS_HUD`,
`SKYBLOCK_SKILL_XP_TRACKER_HUD`, `SKYBLOCK_SPEED_HUD`, `SKYBLOCK_SPIDER_DEN_RAIN_HUD`,
`SKYBLOCK_STORM_HUD`, `SKYBLOCK_TICK_TIMER_HUD`, `SKYBLOCK_UNOPENED_CHESTS_HUD`,
`SKYBLOCK_VISITOR_HUD`, `SKYBLOCK_VISITOR_SHOPPING_LIST_HUD`,
`SKYBLOCK_VISITOR_TRACKER_HUD`, `SKYBLOCK_VITALITY_HUD`,
`SKYBLOCK_WHISPER_TRACKER_HUD`, `SKYBLOCK_WITHER_HEALTH_HUD`.

SkyBlock tab widgets (45, `tab-widgets.json`): `general_info`, `profile`, `pet`,
`fire_sales`, `election`, `events`, `minions`, `bestiary`, `collection`, `daily_quests`,
`effects`, `forge`, `skills`, `stats`, `timers`, `trackers`, `accessory_bag`, `composter`,
`pests`, `pest_traps`, `visitors`, `jacobs_contest`, `crop_milestones`, `crystals`,
`commissions`, `powder`, `essence`, `frozen_corpses`, `slayer`, `trophy_fish`, `rift`,
`barry`, `pity`, `pickaxe_ability`, `trapper`, `trophy_frog`, `agathas_contest`,
`forest_whispers`, `desert_whispers`, `starborn_temple`, `salts`, `shard_traps`,
`moonglade_beacon`, `torrhus_beacon`, `puzzles`.

### 4.4 Named chat and pattern sets

`user-message-patterns.json` names: `vanilla`, `vanillaWhisper`, `hypixel`,
`hypixelWhisper`, `hypixelSkyBlock`, `hypixelPit`.

`waypoint-patterns.json` names: `coordinates`, `hcf`.

`kill-sound-chat-patterns.json` game types: `BEDWARS`, `SKYWARS`, `DUELS` (plus
`MINECRAFT_DEFAULTS` for vanilla death messages).

Team View game rules (`teamview.json`): party support always in `SKYBLOCK` and `SMP`;
blacklisted in `TNTGAMES`, `MURDER_MYSTERY`, `HOUSING`, `VAMPIREZ`, `WALLS3`, `PROTOTYPE`,
`QUAKECRAFT`, `ARCADE`, `UHC`, `LEGACY`, `MCGO`, `WOOL_GAMES`, `SURVIVAL_GAMES`,
`BATTLEGROUND`, `ARENA`, `WALLS`, `SKYWARS`, `BEDWARS`, `PAINTBALL`, `SUPER_SMASH`,
`TRUE_COMBAT`, `PIT`, `SPEED_UHC`, `DUELS`, `GINGERBREAD`, `BUILD_BATTLE`.

---

## 5. Repo status

Registry facts [LOCAL]: `crates/ojbs-core/src/modules.rs` has 121 rows - 23 implemented
HUD modules plus 98 catalog rows. `crates/ojbs-hud/src/hud_modules.rs` registers the 23 and
`hud_extras.rs` adds 11 HUD-only rows (`tps`, `mouse-strokes`, `block-place-count`,
`item-tracker`, `item-lore`, `in-game-time`, `custom-text`, `c-counter`, `entity-counter`,
`inventory-grid`, `player-preview`).

| Lunar module | Options | Row | HUD draw | Status |
|---|---:|---|---|---|
| `hypixel-bedwars` | 10 | yes | no | ROW-ONLY |
| `hypixel-mod` | 26 | yes | no | ROW-ONLY |
| `hypixel-stats` | 1 | yes | no | ROW-ONLY |
| `hypixeltps` | child | yes | no | ROW-ONLY |
| `skyblock` | 80 | yes | no | ROW-ONLY |
| `sba` | 90 | no | no | MISSING |
| `neu` | 1 | no | no | MISSING |
| `uhc-overlay` | 6 | no | no | MISSING |
| `team-view` | 5 | yes | no | ROW-ONLY |
| `tier-tagger` | 24 | yes | no | ROW-ONLY |
| `markers` | 23 | yes | no | ROW-ONLY |
| `tab` | 27 | yes | no | ROW-ONLY |
| `scoreboard` | 12 | yes | yes | PARTIAL (sidebar text only) |
| `bossbar` | 8 | yes | no | ROW-ONLY |
| `cooldowns` | 6 | yes | no | ROW-ONLY |
| `titles` | 10 | yes | no | ROW-ONLY |
| `playtime` | 15 | yes | yes | PARTIAL |
| `day-counter` | 16 | yes | yes | PARTIAL |
| `quickplay` | 1 | yes | no | ROW-ONLY |
| `pvp-info` | 2 | yes | no | ROW-ONLY |
| `nametag` | 10 | yes | no | ROW-ONLY |
| `kill-sounds` | 1 | yes | no | ROW-ONLY |
| `height-limit` | 15 | yes | no | ROW-ONLY |

Mode-specific code that already exists but is not wired to a surface:

- `crates/ojbs-core/src/hcf.rs` - HCF/factions tab-list and sidebar parser, DTR token
  grammar (`MAX`, `FREEZE`, numeric, `1.5/3.0`), raidable colours, 64-entry roster.
  Exported from `lib.rs`; no config row and no `setHcfData` in `OjbsWorld.java`
  (the doc comment names a bridge that does not exist yet).
- `crates/ojbs-core/src/teamview.rs` - teammate indicators, edge arrows, dimension and
  nether x8 handling. Apollo `team.v1` decode in `apollo/team.rs`; `setTeamMembers` bridge
  exists in `crates/ojbs-agent/src/render.rs`. No HUD element draws it.
- `crates/ojbs-core/src/hypixel.rs` - tolerant parsers for Lunar's Hypixel datasets
  (autocomplete, Bedwars prestige formats, quickplay, Skyblock data files).
- `crates/ojbs-core/src/chat_patterns.rs` - Lunar chat regex engine, able to load
  `user-message-patterns.json`, `waypoint-patterns.json` and kill-sound patterns.
- `OjbsHelper.java` HUD table already reserves rows for `team-view`, `tab-list`,
  `nametag`, `pvp-info`, `markers`, `hypixel-bedwars`, `skyblock`; they are layout rows,
  not drawn mode widgets.
- `HUD_BEDWARS_KEYS` and `HUD_SKYBLOCK_KEYS` in `OjbsHelper.java` are keyword lists only.

---

## 6. Generic parser vs mode-specific logic

One parser layer, per-mode pattern tables. Most modes do not need code, they need a row in a
table.

Generic, one implementation covers many modes:

- **Sidebar**: `GameState.sidebar_title` + `sidebar_lines` already carry up to 15 lines of
  128 chars. A per-mode pattern table (`MODE -> [label regex, value grammar]`) covers HCF,
  Factions, Prison, Bed Wars timers, Skyblock timers, UHC timer, Duels streaks. The HCF
  sidebar parser in `hcf.rs` is the model: label/value pair with a tolerant separator set.
- **Tab list**: `GameState.tab_players` today is display names only (20 x 48 chars). HCF
  needs the raw tab line shape (faction | player | DTR | lives) - `hcf.rs` already parses it.
  Bed Wars team display and Skyblock tab widgets need the same "raw line" input.
- **Chat**: `chat_patterns.rs` loads Lunar's named regex sets. Per-mode chat rows
  (`hypixel`, `hypixelSkyBlock`, `hypixelPit`, `hcf` waypoint) reuse one engine.
- **Item lore**: a lore scanner keyed per mode (Bedwars upgrades, Skyblock enchant/item id,
  Prison kit cooldowns, Lifesteal hearts).
- **Boss bar / titles / cooldowns**: already generic HUD shapes; mode tables only colour
  and label them.
- **Server detection**: `server_mappings.rs` already resolves a host to categories. The
  missing piece is a `ModeDetector` that combines host + brand + sidebar title tokens
  (e.g. `BED WARS`, `SKYBLOCK`, `DTR`, `Prison`, `KitPvP`) into one enum.

Mode-specific, cannot be table-driven:

- Hypixel API stats (Bed Wars/SkyWars/Duels/Murder Mystery) - player UUID lookups and
  per-game stat schema; winstreaks need the API plus session tracking.
- Bed Wars map data - bed colours per map, build heights (`bedwars.json`), team upgrades
  and next-event timers.
- SkyBlock - item NBT/IDs, dungeon map, tab widgets, 50 HUDs, SBA/NEU semantics, price API,
  Apollo dungeon updates.
- UHC Overlay - per-item render scale of held/inventory items.
- Tier Tagger - remote tier API, nametag suffix, gamemode icon table.
- HCF DTR scaling - max DTR by online members, freeze/regeneration state; the parser has
  the tokens but not the model.
- Team View / Markers - Apollo team state to world/HUD projection (`teamview.rs` math is
  done).

---

## 7. Prioritised implementation order (top 25)

Ranking: live players where known [WEB], Lunar-mapped server entries for network modes
[WEB], and owner demand for HCF. Visibility boosts entries with a dedicated Lunar mod
(Skyblock, Bedwars, UHC, HCF). Effort: S < 1 day, M 1-3 days, L 3+.

| # | Mode | Why it ranks here | Effort | Primary file |
|---:|---|---|---|---|
| 1 | Hypixel SkyBlock | 12,478 live players; 3 Lunar mods + 50 HUDs | L | `crates/ojbs-core/src/hypixel.rs` (data), then `crates/ojbs-hud/src/hud_extras.rs` |
| 2 | Bed Wars | 2,715 live; dedicated Lunar mod + 4 HUDs | L | `crates/ojbs-core/src/game_state.rs` (sidebar/tab parser) |
| 3 | HCF | Owner plays; 55 mapped servers; parser already written | M | `java/ojbs-helper/src/OjbsWorld.java` (nametag), bridge first |
| 4 | Housing | 839 live; generic only | S | `crates/ojbs-hud/src/hud_extras.rs` |
| 5 | Arcade | 583 live; 23 modes; generic | S | `crates/ojbs-hud/src/hud_extras.rs` |
| 6 | SMP | 520 live; party Team View | S | `crates/ojbs-hud/src/hud_extras.rs` |
| 7 | Prototype | 439 live; generic | S | `crates/ojbs-hud/src/hud_extras.rs` |
| 8 | Duels | 391 live; stats + Tier Tagger | M | `crates/ojbs-hud/src/hud_extras.rs` |
| 9 | Build Battle | 326 live; generic | S | `crates/ojbs-hud/src/hud_extras.rs` |
| 10 | The Pit | 224 live; chat parser | M | `crates/ojbs-core/src/chat_patterns.rs` |
| 11 | Murder Mystery | 206 live; stats child HUD | M | `crates/ojbs-hud/src/hud_extras.rs` |
| 12 | SkyWars | 168 live; stats child HUD | M | `crates/ojbs-hud/src/hud_extras.rs` |
| 13 | TNT Games | 136 live; generic | S | `crates/ojbs-hud/src/hud_extras.rs` |
| 14 | UHC | 29 live but dedicated Lunar overlay; also 81 network servers | M | `java/ojbs-helper/src/OjbsHelper.java` (item scale) |
| 15 | Factions | 109 mapped servers; reuses HCF parser | M | `crates/ojbs-core/src/hcf.rs` |
| 16 | Prison | 130 mapped servers; rank/mine/kit timers | M | `crates/ojbs-core/src/game_state.rs` |
| 17 | Practice | 112 mapped servers; Tier Tagger/PvP Info | S | `crates/ojbs-hud/src/hud_extras.rs` |
| 18 | KitPvP | 66 mapped servers; generic PvP HUD | S | `crates/ojbs-hud/src/hud_extras.rs` |
| 19 | Skyblock (network) | 214 mapped servers; generic sidebar | M | `crates/ojbs-core/src/game_state.rs` |
| 20 | UHC (network) | 81 mapped servers; UHC overlay shared | S | `java/ojbs-helper/src/OjbsHelper.java` |
| 21 | Lifesteal | 37 mapped servers; hearts/faction tab | S | `crates/ojbs-core/src/game_state.rs` |
| 22 | Crystal PvP | 43 mapped servers; Tier Tagger `CRYSTAL` | S | `crates/ojbs-hud/src/hud_extras.rs` |
| 23 | Anarchy | 24 mapped servers; coords/waypoints only | S | `crates/ojbs-hud/src/hud_extras.rs` |
| 24 | Wool Games | 56 live; generic | S | `crates/ojbs-hud/src/hud_extras.rs` |
| 25 | Blitz SG | 39 live; generic | S | `crates/ojbs-hud/src/hud_extras.rs` |

Cross-cutting work that unblocks most rows: a `ModeDetector` (host + brand + sidebar
tokens) in `crates/ojbs-core/src/game_state.rs`, raw tab-line capture in
`crates/ojbs-agent/src/hooks.rs`, and one generic "text panel from a pattern table" HUD in
`crates/ojbs-hud/src/hud_extras.rs`.

---

## 8. Machine-readable matrix

```json
{
  "doc": "103-server-gamemodes-coverage",
  "generated": "2026-12-18",
  "snapshot": {
    "hypixel_players_online": 22323,
    "hypixel_source": "hytrack.me",
    "lunar_server_mappings_entries": 1502,
    "lunar_server_mappings_game_types": 32,
    "lunar_quickplay_games": 22,
    "lunar_quickplay_modes": 115,
    "lunar_hypixel_icons": 25
  },
  "repo": {
    "core_registry_rows": 121,
    "core_implemented_hud": 23,
    "hud_only_extras": 11,
    "lunar_catalog_modules": 102,
    "lunar_catalog_options": 1553,
    "hcf_parser": "FULL",
    "hcf_surface": "MISSING",
    "teamview_math": "FULL",
    "teamview_hud": "MISSING",
    "hypixel_data_loaders": "FULL",
    "skyblock_hud": "MISSING",
    "bedwars_hud": "MISSING",
    "uhc_overlay": "MISSING"
  },
  "module_options": {
    "hypixel-bedwars": ["enabled", "colored-beds", "enable-practice-color", "bw-hardcore-hearts", "bw-hide-food-bar", "bw-hide-armor-bar", "custom-trap-alert", "mute-alert-sound", "alert-primary-color", "alert-sub-color"],
    "hypixel-mod": ["enabled", "remove-guild-on-tab", "remove-guild-motd", "short-channel-names", "auto-friend", "auto-tip", "auto-g-g", "anti-g-g", "auto-who", "level-head", "hypixel-autocomplete", "level-color", "level-head-number-color", "level-above", "use-bedwars-levels-format", "hide-private-messages", "hide-team-chat", "hide-party-chat", "hide-guild-chat", "hide-shout", "hide-spectator-chat", "remove-lobby-statuses", "hide-join-messages", "hide-leave-messages", "hide-soul-well-announcements", "hide-mystery-box-announcements"],
    "hypixel-stats": ["enabled"],
    "skyblock": ["enabled", "skyblock-alert-scale", "middle-click-armor-fix", "skyblock-autocomplete-warps", "skyblock-hide-hearts", "skyblock-hide-absorb", "only-movers-on-skyblock", "skyblock-subject-color", "skyblock-separator-color", "skyblock-value-color", "fix-lava-bobber", "skyblock-use-tick-timers", "skyblock-line-thickness", "custom-chime-volume-enabled", "custom-chime-volume", "auto-copy-rare-drops", "sky-block-middle-click-items", "sky-block-creation-date", "sky-block-item-id", "skyblock-hide-ex-coops", "skyblock-hide-magic-soup-messages", "skyblock-hide-players-near-n-p-cs", "skyblock-hide-others-gifts", "skyblock-adblock", "skyblock-hide-hunger", "skyblock-hide-armor", "griffin-burrow-estimates", "burrow-estimate-color", "burrow-estimate-line", "burrow-estimate-beam", "burrow-estimates-prioritize-player-waypoints", "burrow-warp-to-nearest-alert", "burrow-mob-color", "burrow-treasure-color", "burrow-start-color", "burrow-unknown-color", "burrow-beam", "highlight-glowing-mushrooms", "sky-block-wishing-compass", "sky-block-finished-commissions", "sky-block-metal-detector", "sky-block-metal-detector-line", "replace-lava-with-water-crimson", "replace-lava-with-water-everywhere", "skyblock-fishing-hide-players", "skyblock-fishing-hotspot-locator", "slayer-boss-timer", "slayer-mini-boss-alert", "inactive-effigy-waypoints", "vampire-steak-display", "vampire-ichor-display", "gravity-well-waypoints", "show-kuudra-health", "highlight-end-nodes", "show-giant-h-p-at-feet", "show-professor-guardian-h-p", "skyblock-dungeon-quality", "skyblock-secrets-collected", "skyblock-hide-non-starred", "skyblock-terminal-split-timers", "enable-dungeon-routes", "default-secret-routes-enabled", "secret-routes-names-at-start", "secret-routes-name-color", "secret-routes-disable-help-text", "secret-routes-allow-pearling", "secret-routes-disable-superboom", "secret-routes-disable-block", "secret-routes-disable-lever", "secret-routes-disable-etherwarp", "secret-routes-disable-secret", "secret-routes-disable-misc", "secret-routes-disable-pearls", "hide-midas-staff", "hide-falling-blocks", "sb-menu-click-to-command", "skyblock-bow-reequip", "skyblock-hide-random-bossbars", "taller-crops", "dungeon-secrets-collected"],
    "sba": ["enabled", "hide-health-bar", "hide-food-bar", "hide-pet-health-bar", "skeleton-helmet-bars", "cooldown-prediction", "leg-monkey-lvl100", "compact-tab-list", "show-item-cooldowns", "use-lunar-cooldowns", "hide-true-defense", "special-zealot-alert", "zealot-counter-explosive-bow-support", "zealot-color-boolean", "zealot-color", "lock-slots", "stop-dropping-selling-rare-items", "avoid-blinking-night-vision", "make-backpack-inventories-colored", "fishing-sound-indicator", "change-bar-color-for-potions", "color-ender-chest-in-end", "end-ender-chest-color", "outbid-alert-sound", "outbid-alert-sound-in-other-games", "hide-other-player-presents", "entity-glow", "dropped-items-glow", "dropped-items-glow-on-island", "hide-sven-pup-nametags", "hide-players-in-lobby", "hide-spawn-point-players", "hide-bones", "bigger-fishing-wake", "stop-rat-sounds", "stop-only-rat-squeak", "fishing-particle-overlay", "fishing-particle-overlay-color", "dungeon-teammates-glow", "critical-health-dungeon-teammate-warning", "show-dungeon-teammate-name-overlay", "show-healing-circle-wall", "healing-circle-opacity", "stop-bonzo-staff-sounds", "show-salvage-essences-counter", "reset-salvaged-essences-after-leaving-menu", "change-dungeon-map-zoom-with-keyboard", "hide-enchant-description", "enable-message-when-breaking-park", "show-backpack-preview", "show-backpack-holding-shift", "backpack-preview-ah", "cake-bag-preview", "backpack-opening-sound", "fancy-warp-menu", "warp-advanced-mode", "disable-enderman-teleportion-effect", "hide-grey-enchants", "show-item-anvil-uses", "replace-roman-numerals-with-numbers", "dont-replace-roman-numerals-in-item-name", "show-enchantments-reforges", "show-broken-fragments", "show-base-stat-boost-percentage", "base-stat-boost-color-by-rarity", "show-item-dungeon-floor", "show-rarity-upgraded", "show-stacking-enchant-progress", "show-sword-kills", "enchantment-lore-parsing", "highlight-special-enchantments", "show-experimentation-table-tooltips", "developer-mode", "show-sky-block-item-i-d", "dont-reset-cursor-inventory", "show-personal-compactor-preview", "reforge-filter", "show-ender-chest-preview", "disable-empty-glass-panes", "disable-teleport-pad-messages", "disable-magical-soup-messages", "disable-mort-messages", "disable-boss-messages", "disable-spirit-sceptre-messages", "player-symbols-in-chat", "show-profile-type", "show-nether-faction", "trevor-the-trapper-features", "trevor-highlight-tracked-entity", "trevor-show-quest-cooldown"],
    "neu": ["enabled"],
    "uhc-overlay": ["enabled", "gold-ingot-scale", "gold-nugget-scale", "gold-ore-scale", "gold-apple-scale", "skull-scale"],
    "team-view": ["enabled", "apollo-teams", "teamview-hypixel", "hypixel-team-color", "hypixel-party-color"],
    "tier-tagger": ["enabled", "switch-order", "combine-separate-nametags", "color-h-t1", "color-m-t1", "color-l-t1", "color-h-t2", "color-m-t2", "color-l-t2", "color-h-t3", "color-m-t3", "color-l-t3", "color-h-t4", "color-m-t4", "color-l-t4", "color-h-t5", "color-m-t5", "color-l-t5", "mc-tiers-format", "suffix", "separate-nametag", "show-gm-icons", "show-region", "show-retired"],
    "markers": ["enabled", "ding-volume-self", "ding-volume-others", "middle-click-remove", "chat-notify", "lunar-notify", "team-members", "scoreboard-teams", "apollo-teams", "color-teams", "hypixel-party", "lunar-friends", "scale", "visible-duration", "animate-marker", "compact-mode", "text-shadow", "background", "background-color", "marker-color", "danger-marker-color", "info-marker-color", "interest-marker-color"],
    "tab": ["enabled", "toggle-key-tab", "disable-header", "display-player-head", "disable-footer", "hide-n-p-c", "show-lunar-icons-on-right", "header-color", "footer-color", "background-color", "ping-row", "rows-color", "highlight-own-name", "name-color", "name-shadow", "move-self-to-top", "hide-ping", "hide-ping-if-over500", "display-ping-as-number", "ping-number-shadow", "dynamic-ping-color", "low-ping-number-color", "medium-ping-number-color", "high-ping-number-color", "extreme-ping-number-color", "ping-number-color", "tab-logo"],
    "scoreboard": ["enabled", "scale", "numbers", "hide-scoreboard", "text-shadow", "border-thickness", "border", "lock-to-vanilla-position", "display-toggle-message", "background-color", "header-color", "border-color"],
    "bossbar": ["enabled", "scale", "render-bar", "render-boss-text", "custom-boss-bar", "bar-color", "lock-to-vanilla-position", "use-minecraft-g-u-i-scale"],
    "cooldowns": ["enabled", "scale", "cooldown-circle-start-color", "cooldown-circle-end-color", "cooldown-edge-color", "text-color"],
    "titles": ["enabled", "scale", "show-in-hud-editor", "title-color", "subtitle-color", "keep-title-centered", "show-title", "show-subtitle", "lock-to-vanilla-position", "use-minecraft-g-u-i-scale"],
    "playtime": ["enabled", "scale", "text-shadow", "brackets", "bracket-color", "background", "static-background-width", "static-background-height", "background-width", "background-height", "border", "border-thickness", "border-color", "background-color", "text-color"],
    "day-counter": ["enabled", "scale", "use-world-type", "text-shadow", "brackets", "bracket-color", "background", "static-background-width", "static-background-height", "background-width", "background-height", "border", "border-thickness", "border-color", "background-color", "text-color"],
    "quickplay": ["enabled"],
    "pvp-info": ["enabled", "reset-on-world-change"],
    "nametag": ["enabled", "nametag-shadow", "nametag", "toggle-nametags", "hide-nametags-in-f1", "nametag-background-opacity", "hide-nametag-f5-passengers", "replace-own-nametag-color", "own-nametag-color", "nametag-logo"]
  },
  "modes": [
    {"id": "hypixel-skyblock", "family": "Skyblock", "server": "Hypixel", "players_online": 12478, "lunar_first_class": true, "lunar_surface": ["skyblock", "sba", "neu", "tab-widgets", "skyblock-hud-children"], "data_sources": ["action_bar", "tab_list", "sidebar", "chat", "item_nbt", "item_lore", "inventory_menu", "apollo_skyblock", "price_api"], "repo_status": "ROW-ONLY", "repo_modules": {"skyblock": "ROW-ONLY", "sba": "MISSING", "neu": "MISSING"}, "priority": 1, "effort": "L", "lands_in": "crates/ojbs-core/src/hypixel.rs"},
    {"id": "hypixel-bedwars", "family": "Bed Wars", "server": "Hypixel", "players_online": 2715, "lunar_first_class": true, "lunar_surface": ["hypixel-bedwars", "hypixel-stats-bedwars", "height-limit-bedwars", "tnt-countdown", "kill-sounds", "quickplay"], "data_sources": ["tab_list", "sidebar", "inventory", "ender_chest", "chat", "item_lore", "hypixel_api", "bedwars_map_data"], "repo_status": "ROW-ONLY", "priority": 2, "effort": "L", "lands_in": "crates/ojbs-core/src/game_state.rs"},
    {"id": "hcf", "family": "HCF", "server": "network", "lunar_server_entries": 55, "owner_plays": true, "lunar_first_class": true, "lunar_surface": ["team-view", "nametag", "markers", "tab", "scoreboard", "apollo-team", "hcf-waypoint-chat-pattern"], "data_sources": ["tab_list", "sidebar", "chat", "apollo_team"], "repo_status": "PARTIAL", "repo_modules": {"hcf-parser": "FULL", "hcf-hud": "MISSING", "hcf-nametag": "MISSING", "teamview-math": "FULL", "teamview-hud": "MISSING"}, "priority": 3, "effort": "M", "lands_in": "java/ojbs-helper/src/OjbsWorld.java"},
    {"id": "hypixel-housing", "family": "Housing", "server": "Hypixel", "players_online": 839, "lunar_first_class": false, "lunar_surface": ["tab", "scoreboard", "chat"], "data_sources": ["tab_list", "sidebar", "chat"], "repo_status": "PARTIAL", "priority": 4, "effort": "S", "lands_in": "crates/ojbs-hud/src/hud_extras.rs"},
    {"id": "hypixel-arcade", "family": "Arcade", "server": "Hypixel", "players_online": 583, "quickplay_modes": 23, "lunar_first_class": false, "lunar_surface": ["quickplay", "tab", "scoreboard"], "data_sources": ["tab_list", "sidebar", "chat"], "repo_status": "PARTIAL", "priority": 5, "effort": "S", "lands_in": "crates/ojbs-hud/src/hud_extras.rs"},
    {"id": "hypixel-smp", "family": "SMP", "server": "Hypixel", "players_online": 520, "lunar_first_class": true, "lunar_surface": ["team-view", "quickplay"], "data_sources": ["tab_list", "sidebar", "chat", "apollo_team"], "repo_status": "PARTIAL", "priority": 6, "effort": "S", "lands_in": "crates/ojbs-hud/src/hud_extras.rs"},
    {"id": "hypixel-prototype", "family": "Prototype", "server": "Hypixel", "players_online": 439, "quickplay_modes": 1, "lunar_first_class": false, "lunar_surface": ["quickplay", "tab", "scoreboard"], "data_sources": ["tab_list", "sidebar", "chat"], "repo_status": "PARTIAL", "priority": 7, "effort": "S", "lands_in": "crates/ojbs-hud/src/hud_extras.rs"},
    {"id": "hypixel-duels", "family": "Duels", "server": "Hypixel", "players_online": 391, "quickplay_modes": 28, "lunar_first_class": true, "lunar_surface": ["hypixel-stats-duels", "tier-tagger", "height-limit-bridge", "pvp-info", "kill-sounds", "quickplay"], "data_sources": ["tab_list", "sidebar", "chat", "hypixel_api", "tier_api"], "repo_status": "ROW-ONLY", "priority": 8, "effort": "M", "lands_in": "crates/ojbs-hud/src/hud_extras.rs"},
    {"id": "hypixel-build-battle", "family": "Build Battle", "server": "Hypixel", "players_online": 326, "quickplay_modes": 5, "lunar_first_class": false, "lunar_surface": ["quickplay", "tab", "scoreboard"], "data_sources": ["tab_list", "sidebar", "chat"], "repo_status": "PARTIAL", "priority": 9, "effort": "S", "lands_in": "crates/ojbs-hud/src/hud_extras.rs"},
    {"id": "hypixel-pit", "family": "The Pit", "server": "Hypixel", "players_online": 224, "lunar_first_class": true, "lunar_surface": ["chat-pattern-hypixel-pit", "team-view-blacklist", "tab", "scoreboard"], "data_sources": ["chat", "tab_list", "sidebar"], "repo_status": "PARTIAL", "priority": 10, "effort": "M", "lands_in": "crates/ojbs-core/src/chat_patterns.rs"},
    {"id": "hypixel-murder-mystery", "family": "Murder Mystery", "server": "Hypixel", "players_online": 206, "quickplay_modes": 4, "lunar_first_class": true, "lunar_surface": ["hypixel-stats-murder-mystery", "quickplay", "chat-tabs"], "data_sources": ["tab_list", "sidebar", "chat", "hypixel_api"], "repo_status": "ROW-ONLY", "priority": 11, "effort": "M", "lands_in": "crates/ojbs-hud/src/hud_extras.rs"},
    {"id": "hypixel-skywars", "family": "SkyWars", "server": "Hypixel", "players_online": 168, "quickplay_modes": 8, "lunar_first_class": true, "lunar_surface": ["hypixel-stats-skywars", "kill-sounds", "quickplay"], "data_sources": ["tab_list", "sidebar", "chat", "hypixel_api"], "repo_status": "ROW-ONLY", "priority": 12, "effort": "M", "lands_in": "crates/ojbs-hud/src/hud_extras.rs"},
    {"id": "hypixel-tnt-games", "family": "TNT Games", "server": "Hypixel", "players_online": 136, "quickplay_modes": 5, "lunar_first_class": false, "lunar_surface": ["quickplay", "tab", "scoreboard"], "data_sources": ["tab_list", "sidebar", "chat"], "repo_status": "PARTIAL", "priority": 13, "effort": "S", "lands_in": "crates/ojbs-hud/src/hud_extras.rs"},
    {"id": "hypixel-uhc", "family": "UHC", "server": "Hypixel", "players_online": 29, "quickplay_modes": 3, "lunar_first_class": true, "lunar_surface": ["uhc-overlay"], "data_sources": ["item_render", "sidebar"], "repo_status": "MISSING", "priority": 14, "effort": "M", "lands_in": "java/ojbs-helper/src/OjbsHelper.java"},
    {"id": "factions", "family": "Factions", "server": "network", "lunar_server_entries": 109, "lunar_first_class": true, "lunar_surface": ["team-view", "markers", "tab", "scoreboard"], "data_sources": ["tab_list", "sidebar", "chat", "apollo_team"], "repo_status": "PARTIAL", "priority": 15, "effort": "M", "lands_in": "crates/ojbs-core/src/hcf.rs"},
    {"id": "prison", "family": "Prison", "server": "network", "lunar_server_entries": 130, "lunar_first_class": false, "lunar_surface": ["scoreboard", "tab", "bossbar", "cooldowns", "titles", "chat"], "data_sources": ["sidebar", "tab_list", "chat", "bossbar", "item_lore"], "repo_status": "PARTIAL", "priority": 16, "effort": "M", "lands_in": "crates/ojbs-core/src/game_state.rs"},
    {"id": "practice", "family": "Practice", "server": "network", "lunar_server_entries": 112, "lunar_first_class": true, "lunar_surface": ["tier-tagger", "pvp-info", "combo", "reach-display", "ping"], "data_sources": ["chat", "tab_list", "sidebar", "tier_api"], "repo_status": "PARTIAL", "priority": 17, "effort": "S", "lands_in": "crates/ojbs-hud/src/hud_extras.rs"},
    {"id": "kitpvp", "family": "KitPvP", "server": "network", "lunar_server_entries": 66, "lunar_first_class": false, "lunar_surface": ["pvp-info", "tier-tagger", "scoreboard", "tab"], "data_sources": ["tab_list", "sidebar", "chat"], "repo_status": "PARTIAL", "priority": 18, "effort": "S", "lands_in": "crates/ojbs-hud/src/hud_extras.rs"},
    {"id": "network-skyblock", "family": "Skyblock", "server": "network", "lunar_server_entries": 214, "lunar_first_class": false, "lunar_surface": ["scoreboard", "tab", "chat"], "data_sources": ["sidebar", "tab_list", "chat", "item_lore"], "repo_status": "PARTIAL", "priority": 19, "effort": "M", "lands_in": "crates/ojbs-core/src/game_state.rs"},
    {"id": "network-uhc", "family": "UHC", "server": "network", "lunar_server_entries": 81, "lunar_first_class": true, "lunar_surface": ["uhc-overlay", "scoreboard", "team-view"], "data_sources": ["sidebar", "tab_list", "chat"], "repo_status": "MISSING", "priority": 20, "effort": "S", "lands_in": "java/ojbs-helper/src/OjbsHelper.java"},
    {"id": "lifesteal", "family": "Lifesteal", "server": "network", "lunar_server_entries": 37, "lunar_first_class": false, "lunar_surface": ["scoreboard", "tab", "team-view"], "data_sources": ["tab_list", "sidebar", "chat", "item_lore"], "repo_status": "PARTIAL", "priority": 21, "effort": "S", "lands_in": "crates/ojbs-core/src/game_state.rs"},
    {"id": "crystal-pvp", "family": "Crystal PvP", "server": "network", "lunar_server_entries": 43, "lunar_first_class": true, "lunar_surface": ["tier-tagger", "pvp-info"], "data_sources": ["chat", "tab_list", "tier_api"], "repo_status": "PARTIAL", "priority": 22, "effort": "S", "lands_in": "crates/ojbs-hud/src/hud_extras.rs"},
    {"id": "anarchy", "family": "Anarchy", "server": "network", "lunar_server_entries": 24, "lunar_first_class": false, "lunar_surface": ["coordinates", "waypoints", "scoreboard"], "data_sources": ["position", "tab_list", "chat"], "repo_status": "PARTIAL", "priority": 23, "effort": "S", "lands_in": "crates/ojbs-hud/src/hud_extras.rs"},
    {"id": "hypixel-wool-games", "family": "Wool Games", "server": "Hypixel", "players_online": 56, "quickplay_modes": 3, "lunar_first_class": false, "lunar_surface": ["quickplay", "tab", "scoreboard"], "data_sources": ["tab_list", "sidebar", "chat"], "repo_status": "PARTIAL", "priority": 24, "effort": "S", "lands_in": "crates/ojbs-hud/src/hud_extras.rs"},
    {"id": "hypixel-blitz-sg", "family": "Blitz SG", "server": "Hypixel", "players_online": 39, "quickplay_modes": 2, "lunar_first_class": false, "lunar_surface": ["quickplay", "tab", "scoreboard"], "data_sources": ["tab_list", "sidebar", "chat"], "repo_status": "PARTIAL", "priority": 25, "effort": "S", "lands_in": "crates/ojbs-hud/src/hud_extras.rs"},
    {"id": "hypixel-cops-and-crims", "family": "Cops and Crims", "server": "Hypixel", "players_online": 30, "quickplay_modes": 5, "lunar_first_class": false, "lunar_surface": ["quickplay", "tab", "scoreboard"], "data_sources": ["tab_list", "sidebar", "chat"], "repo_status": "PARTIAL", "priority": null, "effort": "S", "lands_in": "crates/ojbs-hud/src/hud_extras.rs"},
    {"id": "hypixel-mega-walls", "family": "Mega Walls", "server": "Hypixel", "players_online": 28, "quickplay_modes": 2, "lunar_first_class": false, "lunar_surface": ["quickplay", "tab", "scoreboard"], "data_sources": ["tab_list", "sidebar", "chat"], "repo_status": "PARTIAL", "priority": null, "effort": "S", "lands_in": "crates/ojbs-hud/src/hud_extras.rs"},
    {"id": "hypixel-classic-games", "family": "Classic Games", "server": "Hypixel", "players_online": 4, "quickplay_modes": 9, "lunar_first_class": false, "lunar_surface": ["quickplay", "tab", "scoreboard"], "data_sources": ["tab_list", "sidebar", "chat"], "repo_status": "PARTIAL", "priority": null, "effort": "S", "lands_in": "crates/ojbs-hud/src/hud_extras.rs"},
    {"id": "hypixel-smash-heroes", "family": "Smash Heroes", "server": "Hypixel", "players_online": 1, "quickplay_modes": 5, "lunar_first_class": false, "lunar_surface": ["quickplay", "tab", "scoreboard"], "data_sources": ["tab_list", "sidebar", "chat"], "repo_status": "PARTIAL", "priority": null, "effort": "S", "lands_in": "crates/ojbs-hud/src/hud_extras.rs"},
    {"id": "hypixel-warlords", "family": "Warlords", "server": "Hypixel", "players_online": 1, "quickplay_modes": 3, "lunar_first_class": false, "lunar_surface": ["quickplay", "tab", "scoreboard"], "data_sources": ["tab_list", "sidebar", "chat"], "repo_status": "PARTIAL", "priority": null, "effort": "S", "lands_in": "crates/ojbs-hud/src/hud_extras.rs"},
    {"id": "hypixel-speed-uhc", "family": "Speed UHC", "server": "Hypixel", "players_online": 0, "quickplay_modes": 2, "lunar_first_class": false, "lunar_surface": ["quickplay", "tab", "scoreboard"], "data_sources": ["tab_list", "sidebar", "chat"], "repo_status": "PARTIAL", "priority": null, "effort": "S", "lands_in": "crates/ojbs-hud/src/hud_extras.rs"},
    {"id": "survival", "family": "Survival", "server": "network", "lunar_server_entries": 833, "lunar_first_class": false, "lunar_surface": ["scoreboard", "tab", "team-view", "waypoints"], "data_sources": ["tab_list", "sidebar", "chat", "apollo_team"], "repo_status": "PARTIAL", "priority": null, "effort": "S", "lands_in": "crates/ojbs-hud/src/hud_extras.rs"},
    {"id": "minigames", "family": "Minigames", "server": "network", "lunar_server_entries": 444, "lunar_first_class": false, "lunar_surface": ["scoreboard", "tab", "bossbar", "titles", "cooldowns"], "data_sources": ["sidebar", "tab_list", "chat"], "repo_status": "PARTIAL", "priority": null, "effort": "S", "lands_in": "crates/ojbs-hud/src/hud_extras.rs"},
    {"id": "boxpvp", "family": "BoxPvP", "server": "network", "lunar_server_entries": 38, "lunar_first_class": false, "lunar_surface": ["scoreboard", "tab"], "data_sources": ["sidebar", "tab_list"], "repo_status": "PARTIAL", "priority": null, "effort": "S", "lands_in": "crates/ojbs-hud/src/hud_extras.rs"},
    {"id": "soup-pvp", "family": "Soup PvP", "server": "network", "lunar_server_entries": 12, "lunar_first_class": false, "lunar_surface": ["scoreboard", "tab"], "data_sources": ["sidebar", "tab_list"], "repo_status": "PARTIAL", "priority": null, "effort": "S", "lands_in": "crates/ojbs-hud/src/hud_extras.rs"},
    {"id": "oneblock", "family": "OneBlock", "server": "network", "lunar_server_entries": 20, "lunar_first_class": false, "lunar_surface": ["scoreboard", "tab"], "data_sources": ["sidebar", "tab_list"], "repo_status": "PARTIAL", "priority": null, "effort": "S", "lands_in": "crates/ojbs-hud/src/hud_extras.rs"},
    {"id": "towny", "family": "Towny", "server": "network", "lunar_server_entries": 12, "lunar_first_class": false, "lunar_surface": ["scoreboard", "tab"], "data_sources": ["sidebar", "tab_list"], "repo_status": "PARTIAL", "priority": null, "effort": "S", "lands_in": "crates/ojbs-hud/src/hud_extras.rs"},
    {"id": "mmorpg", "family": "MMORPG", "server": "network", "lunar_server_entries": 16, "lunar_first_class": false, "lunar_surface": ["scoreboard", "tab", "bossbar"], "data_sources": ["sidebar", "tab_list", "bossbar"], "repo_status": "PARTIAL", "priority": null, "effort": "S", "lands_in": "crates/ojbs-hud/src/hud_extras.rs"},
    {"id": "parkour", "family": "Parkour", "server": "network", "lunar_server_entries": 57, "lunar_first_class": false, "lunar_surface": ["scoreboard", "tab"], "data_sources": ["sidebar", "tab_list"], "repo_status": "PARTIAL", "priority": null, "effort": "S", "lands_in": "crates/ojbs-hud/src/hud_extras.rs"},
    {"id": "creative", "family": "Creative", "server": "network", "lunar_server_entries": 78, "lunar_first_class": false, "lunar_surface": ["scoreboard", "tab"], "data_sources": ["sidebar", "tab_list"], "repo_status": "PARTIAL", "priority": null, "effort": "S", "lands_in": "crates/ojbs-hud/src/hud_extras.rs"},
    {"id": "roleplay", "family": "Roleplay", "server": "network", "lunar_server_entries": 64, "lunar_first_class": false, "lunar_surface": ["scoreboard", "tab", "chat"], "data_sources": ["sidebar", "tab_list", "chat"], "repo_status": "PARTIAL", "priority": null, "effort": "S", "lands_in": "crates/ojbs-hud/src/hud_extras.rs"},
    {"id": "hardcore", "family": "Hardcore", "server": "network", "lunar_server_entries": 36, "lunar_first_class": false, "lunar_surface": ["scoreboard", "tab"], "data_sources": ["sidebar", "tab_list"], "repo_status": "PARTIAL", "priority": null, "effort": "S", "lands_in": "crates/ojbs-hud/src/hud_extras.rs"},
    {"id": "competitive", "family": "Competitive", "server": "network", "lunar_server_entries": 85, "lunar_first_class": false, "lunar_surface": ["scoreboard", "tab", "pvp-info"], "data_sources": ["sidebar", "tab_list", "chat"], "repo_status": "PARTIAL", "priority": null, "effort": "S", "lands_in": "crates/ojbs-hud/src/hud_extras.rs"},
    {"id": "pve", "family": "PvE", "server": "network", "lunar_server_entries": 118, "lunar_first_class": false, "lunar_surface": ["scoreboard", "tab", "bossbar"], "data_sources": ["sidebar", "tab_list", "bossbar"], "repo_status": "PARTIAL", "priority": null, "effort": "S", "lands_in": "crates/ojbs-hud/src/hud_extras.rs"},
    {"id": "open-world", "family": "Open World", "server": "network", "lunar_server_entries": 77, "lunar_first_class": false, "lunar_surface": ["scoreboard", "tab", "waypoints"], "data_sources": ["sidebar", "tab_list", "chat"], "repo_status": "PARTIAL", "priority": null, "effort": "S", "lands_in": "crates/ojbs-hud/src/hud_extras.rs"},
    {"id": "casual", "family": "Casual", "server": "network", "lunar_server_entries": 55, "lunar_first_class": false, "lunar_surface": ["scoreboard", "tab"], "data_sources": ["sidebar", "tab_list"], "repo_status": "PARTIAL", "priority": null, "effort": "S", "lands_in": "crates/ojbs-hud/src/hud_extras.rs"},
    {"id": "adventure", "family": "Adventure", "server": "network", "lunar_server_entries": 59, "lunar_first_class": false, "lunar_surface": ["scoreboard", "tab"], "data_sources": ["sidebar", "tab_list"], "repo_status": "PARTIAL", "priority": null, "effort": "S", "lands_in": "crates/ojbs-hud/src/hud_extras.rs"},
    {"id": "vanilla", "family": "Vanilla", "server": "network", "lunar_server_entries": 16, "lunar_first_class": false, "lunar_surface": ["scoreboard", "tab"], "data_sources": ["sidebar", "tab_list"], "repo_status": "PARTIAL", "priority": null, "effort": "S", "lands_in": "crates/ojbs-hud/src/hud_extras.rs"},
    {"id": "cobblemon", "family": "Cobblemon", "server": "network", "lunar_server_entries": 6, "lunar_first_class": false, "lunar_surface": ["scoreboard", "tab"], "data_sources": ["sidebar", "tab_list"], "repo_status": "PARTIAL", "priority": null, "effort": "S", "lands_in": "crates/ojbs-hud/src/hud_extras.rs"},
    {"id": "earth", "family": "Earth", "server": "network", "lunar_server_entries": 6, "lunar_first_class": false, "lunar_surface": ["scoreboard", "tab"], "data_sources": ["sidebar", "tab_list"], "repo_status": "PARTIAL", "priority": null, "effort": "S", "lands_in": "crates/ojbs-hud/src/hud_extras.rs"},
    {"id": "modded", "family": "Modded", "server": "network", "lunar_server_entries": 3, "lunar_first_class": false, "lunar_surface": ["scoreboard", "tab"], "data_sources": ["sidebar", "tab_list"], "repo_status": "PARTIAL", "priority": null, "effort": "S", "lands_in": "crates/ojbs-hud/src/hud_extras.rs"}
  ]
}
```

---

## 9. FILLs and open items

- Non-Hypixel player counts are not in the server-mappings file; only server entry counts are.
  Ranking for those modes is [INFERRED] from mapping coverage plus owner demand.
- Hypixel Stats needs the Hypixel API (or an Apollo equivalent) and a UUID key; no key is
  held in this repo. The stat labels are known from the lang file, the fetch is not.
- HCF max-DTR scaling with online members and DTR freeze/regeneration timing are not present
  in `hcf.rs`; the token grammar is, the model is not.
- `setHcfData` is named by `hcf.rs` doc comments but does not exist in `OjbsWorld.java`.
- SkyBlock tab-widget parsing needs raw tab lines; `GameState.tab_players` only carries
  display names.
- Lunar's per-mode detector classes were not part of this harvest; mode detection is
  [INFERRED] from the host, sidebar title and tab tokens.
