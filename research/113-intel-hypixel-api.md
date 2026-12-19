# 113 - Hypixel data sources (API, SkyBlock, Bedwars, open-source consumers)

Scope: everything our Hypixel / SkyBlock / Bedwars modules can read data from. Official API first, then public
alternatives, item/NBT schema sources, Bedwars stat shapes, open-source consumers with file paths, and what Lunar
itself ships/shows. Every row is tagged:

- `[WEB]` - fetched or searched this pass (URL given).
- `[LOCAL]` - read from this repo / the Lunar harvest.
- `[INFERRED]` - from prior knowledge or derived from a fetched page; verify before depending on it.

The official API surface is `[WEB]` https://api.hypixel.net/ (OpenAPI docs) and the SkyBlock wiki page
https://hypixelskyblock.minecraft.wiki/w/SkyBlock_API, read 2026-12-18.

---

## 1. Official Hypixel Public API (v2)

Base URL `https://api.hypixel.net`. All responses JSON. UUID parameters accept dashed and undashed forms.
Dates are Unix epoch milliseconds. Keys are passed either as the `API-Key` header (documented scheme) or the legacy
`?key=` query parameter (still used by most open-source consumers).

### Auth and keys

- Key source: Hypixel Developer Dashboard (`https://developer.hypixel.net/dashboard`) -> "Create API Key" (dev key,
  300 req / 5 min, expires in 72 h) or "Create App" -> Personal API Key (same default limit, does not expire).
  `[WEB]` SkyBlock wiki page above.
- Production applications need a Production app; higher limits are approved per app. One app per project; no
  multi-key limit bypass; no proxying the API for third parties. `[WEB]` API policy page (developer.hypixel.net/policies).
- Mod policy: do not ship a key in a public mod; the mod should ask the user for their own key or use keyless
  endpoints. Continuous player polling / session tracking is explicitly disallowed; caching for hours or days is
  expected. `[WEB]` same policy page.

### Rate limits

- Per-key limit over a 5-minute window, tier dependent. Default is 300 requests / 5 minutes (1 rps average).
  `[WEB]` wiki + policy.
- Response headers: `RateLimit-Limit` (per minute), `RateLimit-Remaining`, `RateLimit-Reset` (seconds).
  Keyless endpoints do not send them. `[WEB]` API docs.
- Global throttle exists on top of the per-key limit; 429 can fire before the key's own budget is spent. `[WEB]` API docs.
- Recommended backoff: read `RateLimit-Remaining`, stop at 0, sleep `RateLimit-Reset`, cache per-UUID responses.

### Player endpoints (require key unless noted)

| Endpoint | Params | Top-level keys | Notes |
|---|---|---|---|
| `GET /v2/player` | `uuid` | `success`, `player` | `player` carries `uuid`, `displayname`, `rank`, `packageRank`, `newPackageRank`, `monthlyPackageRank`, `firstLogin`, `lastLogin`, `lastLogout`, `stats` (per-game objects), `achievements`, `networkExp`, `level`, pets, etc. `[WEB]` |
| `GET /v2/recentgames` | `uuid` | `success`, `uuid`, `games[]` | Each game: `date`, `gameType`, `mode`, `map`, `ended`. `[WEB]` |
| `GET /v2/status` | `uuid` | `success`, `uuid`, `online`, `session` | `session` has `online`, `gameType`, `mode`, `map` when in a game. `[WEB]` for endpoint; exact inner keys `[INFERRED]` (docs sample is empty). |
| `GET /v2/guild` | `id` or `player` or `name` | `success`, `guild` | `guild` has `_id`, `name`, `members[]`, ranks, `coins`, `expirience`/`experience`, `created`. `[WEB]` endpoint; inner keys `[INFERRED]`. |

GameType ids/names (`[WEB]` API docs): `58 BEDWARS` -> database name `Bedwars`, clean name `Bed Wars`;
`63 SKYBLOCK` -> `SkyBlock`; `51 SKYWARS`; `61 DUELS`; `64 PIT`. Stats live under
`player.stats.<DatabaseName>` (e.g. `player.stats.Bedwars`, `player.stats.SkyWars`), so the same schema covers every
minigame.

### Keyless resource endpoints

| Endpoint | Top-level keys | What it is |
|---|---|---|
| `/v2/resources/games` | `success`, `lastUpdated`, `games` | GameType metadata: per game `id`, `name`, `databaseName`, `modeNames`. `[WEB]` fetched |
| `/v2/resources/achievements` | `success`, `lastUpdated`, `achievements` | Per-game achievement definitions. `[WEB]` |
| `/v2/resources/challenges` | `success`, `lastUpdated`, `challenges` | `[WEB]` |
| `/v2/resources/quests` | `success`, `lastUpdated`, `quests` | `[WEB]` |
| `/v2/resources/guilds/achievements` | `success`, `lastUpdated`, ... | `[WEB]` |
| `/v2/boosters`, `/v2/counts`, `/v2/leaderboards`, `/v2/punishmentstats`, `/v2/housing/active` | `success`, ... | Keyless, explicitly intended for continuous polling at respectful intervals. `[WEB]` policy |

### SkyBlock endpoints

Keyless (`[WEB]` wiki + docs):

| Endpoint | Top-level keys | Notes |
|---|---|---|
| `/resources/skyblock/collections` | `success`, `lastUpdated`, `collections` | Collection tiers per item |
| `/resources/skyblock/skills` | `success`, `lastUpdated`, `skills` | Skill XP tables / max levels |
| `/resources/skyblock/items` | `success`, `lastUpdated`, `items[]` | Each item: `material`, `color`, `name`, `category`, `tier`, `stats`, `npc_sell_price`, `id` `[WEB]` docs sample |
| `/resources/skyblock/election` | `success`, `lastUpdated`, `mayor` | Current mayor + perks, minister, election candidates |
| `/resources/skyblock/bingo` | `success`, `lastUpdated`, `id`, `name`, `goals[]` | Current bingo event and goals |
| `/skyblock/auctions` | `success`, `page`, `totalPages`, `totalAuctions`, `lastUpdated`, `auctions[]` | Paginated ~1000 pages; each auction: `uuid`, `item_name`, `item_bytes` (base64 gzip NBT), `bin`, `starting_bid`, `highest_bid_amount`, `claimed`, `tier`, `category`, `extra` |
| `/skyblock/auctions_ended` | `success`, `lastUpdated`, `auctions[]` | Auctions that ended in the last 60 s (poll for price history) |
| `/skyblock/bazaar` | `success`, `lastUpdated`, `products{}` | Per product: `product_id`, `sell_summary`, `buy_summary`, `quick_status{sellPrice,sellVolume,buyPrice,buyVolume,…}` |
| `/skyblock/firesales` | `success`, `lastUpdated`, `sales[]` | Active/upcoming fire sales |
| `/skyblock/news` | `success`, `items[]` | News items (keyless in the continuous-polling exception) |

Keyed (`[WEB]` wiki):

| Endpoint | Params | Top-level keys | Notes |
|---|---|---|---|
| `/skyblock/profiles` | `uuid` | `success`, `profiles[]` | Each profile: `profile_id`, `cute_name`, `game_mode`, `selected`, `members{uuid:{…}}`, banking, community upgrades. Per-member keys include `profile`, `player_data`, `inventory`, `skills`, `collection`, `slayer`, `dungeons`, `currencies`, `pets_data`, `jacobs_contest`. This is the endpoint weight/networth calculators live on. |
| `/skyblock/profile` | `profile` | `success`, `profile` | Same object, by profile id |
| `/skyblock/bingo` | `uuid` | `success`, `events[]` | Per-event bingo progress |
| `/skyblock/auction` | `uuid` / `player` / `profile` | `success`, `auctions[]` | Only one filter per request |
| `/skyblock/museum` | `profile` | `success`, `members` | Museum items per member |
| `/skyblock/garden` | `profile` | `success`, `garden` | Garden/compost/visitors |
| `/skyblock/news` | - | `success`, `items[]` | Keyed variant |

Inventory and item payloads are `item_bytes` / inventory fields = base64 of gzipped NBT. Decode:
base64 -> gzip -> NBT compound `{ i: [ { id, Count, tag: { display, ExtraAttributes, … } } ] }`. `[WEB]` API docs note
plus forum examples.

---

## 2. Public alternatives (stats viewers, wrappers, oracles)

| Service | URL | Auth | Data / shape | Notes |
|---|---|---|---|---|
| Plancke | https://plancke.io/ | none (web) | Player/guild stats, leaderboards, stat-image generators, boosters, punishment stats | The oldest general stats front-end; scraped by `xanning/Plancke-Wrapper-API` `[WEB]`. No public JSON API documented `[INFERRED]`. Their Bedwars XP calculator is open: https://github.com/Plancke/hypixel-php `src/util/games/bedwars/ExpCalculator.php` `[WEB]` forum reference. |
| SkyCrypt / sky.shiiyu.moe | https://sky.shiiyu.moe/ | none (web) | SkyBlock profile viewer: skills, slayers, dungeons, networth, talismans, pets, garden, rift | V2 launched 2025-03-30; the SkyCrypt public API was discontinued with V2 - "migrate to Hypixel's API" `[WEB]` forum announcement. Source: https://github.com/SkyCryptWebsite/SkyCrypt `[INFERRED]`. |
| HyTrack | https://hytrack.me/ | none | Live player counts per minigame (SkyBlock included) | Listed by the SkyBlock wiki community page `[WEB]`. Backed by `/counts` `[INFERRED]`. |
| Soopy (SoopyV2 / SoopyAddons) | https://github.com/Soopyboo32/SoopyV2 `[INFERRED]` | mod-side key | SkyBlock QoL mod; chat triggers, dungeon helpers, profit trackers | Not fetched this pass; treat as consumer reference, not API. |
| Senither facade | https://hypixel-api.senither.com/ | your Hypixel key (query or `Authorization`) | `/v1/profiles/:uuid`, `/v1/profiles/:uuid/weight` | Stateless facade over the Hypixel API; resolves skills, slayers, dungeons and profile selection strategies (`weight`, `skills`, `slayers`, `catacombs`, `last_used`). MIT, https://github.com/Senither/hypixel-skyblock-facade `[WEB]` |
| SkyHelper API | https://api.altpapier.dev | own tokens + Hypixel key | `/v1/profiles/:user`, `/v1/profile/:user/:profile`, `/v1/items/...`, `/v1/bingo/:user`, `/v1/calendar`, networth + Senither/Lily weight + dungeons + slayers | Built on the facade, SkyCrypt and MaroAPI; https://github.com/DuckySoLucky/SkyHelperAPI `[WEB]` |
| Stats Fifths | https://statsfifths.co `[INFERRED]` | none | Bedwars/duels stat lookup + skins | Not fetched this pass. |
| Hypixel SkyBlock Wiki | https://hypixelskyblock.minecraft.wiki/ | none | Item pages, stat semantics, API guide | Official-ish community wiki; the API page is the best field reference `[WEB]`. |
| Fandom SkyBlock wiki | https://hypixel-skyblock.fandom.com/ | none | Older wiki, still the reference NEU item `info` URLs point at | `[WEB]` |
| hypixel-leaderboard.senither.com | https://hypixel-leaderboard.senither.com/ | none | Player/guild leaderboards for skills, slayers, dungeons | `[WEB]` community page listing |

Weight formulas (needed if we compute weight ourselves): Senither skill weight
`(level*10)^(base + level/100) / 1250` with per-skill bases (mining 1.68207448, foraging 1.732826,
enchanting 1.46976583, farming 1.717848139, combat 1.65797687265, fishing 1.906418, alchemy 1.5, taming 1.64744);
slayer `xp / divider` (rev 2208, tara 2118, sven 1962, eman 1430); catacombs `level^4.5 * 0.0002149604615`,
class `level^4.5 * 0.0000045254834`; overflow terms use exponent 0.968 (skills/dungeons) and 0.942 (slayers).
`[WEB]` Hypixel forum guides. Lily weight is a different, skill-heavier formula:
https://github.com/Antonio32A/lilyweight `[WEB]`.

---

## 3. SkyBlock item / NBT schema sources

| Source | Path / URL | Shape |
|---|---|---|
| NEU-REPO (canonical item JSON) | https://github.com/NotEnoughUpdates/NotEnoughUpdates-REPO | `items/{INTERNAL_NAME}.json` `[WEB]` |
| NEU-REPO item file | `items/DIAMOND_SWORD.json` | `itemid`, `displayname`, `internalname`, `nbttag` (JSON-encoded NBT string), `damage`, `lore[]`, `clickcommand`, `crafttext`, `modver`, `infoType`, `info[]`, `vanilla`, `recipe{A1..C3}`, `parent` `[WEB]` |
| NEU-REPO NBT inside `nbttag` | - | `ExtraAttributes{ id, uuid, enchantments{}, modifier, dungeon_item_level, hot_potato_count, rarity_upgrades, runes{}, attributes{}, petInfo, timestamp, originTag, … }`, `HideFlags`, `Unbreakable`, `display{Name,Lore[]}` `[WEB]` |
| NEU-REPO other trees | repo root | `items/`, constants, mob loot, fairy souls; consumed by NEU, Skyblocker, SkyHanni `[WEB]` |
| NEU item editor (producer) | https://github.com/NotEnoughUpdates/NotEnoughUpdates `src/main/java/io/github/moulberry/notenoughupdates/NEUManager.java`, `.../itemeditor/NEUItemEditor.java` | Writes the JSON above; `getJsonForItem`, `createItemJson`, `getItemFileForInternalName` `[WEB]` |
| Hypixel `/resources/skyblock/items` | https://api.hypixel.net/resources/skyblock/items | Server-side item catalogue: `id`, `name`, `material`, `tier`, `category`, `stats`, `npc_sell_price` `[WEB]` |
| Hypixel wiki item pages | https://hypixelskyblock.minecraft.wiki/ | NBT/`ExtraAttributes` key meanings, per-item stat text `[WEB]` |
| Fandom ExtraAttributes thread | https://hypixel.net/threads/nbt-list-of-all-possible-extraattributes.5043739 | Community list of `ExtraAttributes` keys `[WEB]` |
| SkyHanni item utils | https://github.com/hannibal002/SkyHanni `src/main/java/at/hannibal2/skyhanni/utils/ItemUtils.kt`, `SkyBlockItemModifierUtils` | `getHypixelEnchantments()`, `getPetInfo()`, `getGemstones()`, `getHotPotatoCount()`, `isRecombobulated()` `[WEB]` |
| lowestbins (Rust NBT reader) | https://docs.rs/lowestbins/latest/src/lowestbins/nbt_utils.rs.html | Serde structs for `i[].tag.ExtraAttributes{ id, petInfo, enchantments, potion, potion_level, enhanced, runes, attributes }` - a ready-made Rust shape for us `[WEB]` |

Practical rule: `ExtraAttributes.id` is the join key between an in-game item, NEU-REPO and the auction house.
Lore text is display-only and changes with every stat rebalance - never parse numbers out of lore when the NBT id +
`/resources/skyblock/items` stats can answer.

---

## 4. Bedwars stats shape

All under `player.stats.Bedwars` in `/v2/player` (`[WEB]` forum examples + Breezil parser docs):

- Global: `Experience` (raw XP; level is derived, not stored), `Experience_new`, `coins`/`tokens`, `winstreak`,
  `games_played_bedwars`, `wins_bedwars`, `losses_bedwars`, `kills_bedwars`, `deaths_bedwars`,
  `final_kills_bedwars`, `final_deaths_bedwars`, `beds_broken_bedwars`, `beds_lost_bedwars`,
  `resources_collected_bedwars`, `void_final_kills_bedwars`, `void_kills_bedwars`, `items_purchased_bedwars`.
- Per mode, prefix the same keys: `eight_one_` (solo), `eight_two_` (doubles), `four_three_` (3s),
  `four_four_` (4s), `castle_`, plus Dream modes and `tourney` variants (`[WEB]` parser docs / forum script).
- `player.achievements.bedwars_level` is the integer level Hypixel computes; the exact level comes from
  `Experience` via the Plancke `ExpCalculator` (`[WEB]` forum thread).
- Lunar ships its own prestige table at
  `research/17/lunar-harvest/jar/assets/lunar/hypixel/bedwars_levels_format.json` `[LOCAL]`:
  `formats[]` of `{ name, colors, symbol }`, one entry per prestige, level = index * 100. `colors` is a 7-char
  gradient string; `symbol` is the star glyph (`✫` U+272B, `✪` U+272A, `⚝` U+269D, `✥` U+2725, `✭` U+272D).
  Our parser is `crates/ojbs-core/src/hypixel.rs` (`BedwarsLevels`, `PRESTIGE_LEVEL_STEP = 100`,
  `MAX_BEDWARS_PRESTIGES = 256`) `[LOCAL]`.

---

## 5. Open-source consumers (file paths)

| Project | Repo | Paths that matter |
|---|---|---|
| Hypixel ModAPI | https://github.com/HypixelDev/ModAPI | `src/main/java/net/hypixel/modapi/HypixelModAPI.java` (packet registry), `packet/impl/clientbound/{ClientboundPingPacket,ClientboundPartyInfoPacket,ClientboundPlayerInfoPacket}.java`, `packet/impl/clientbound/event/ClientboundLocationPacket.java` `[WEB]` |
| Forge 1.8.9 ModAPI | https://github.com/HypixelDev/ForgeModAPI | `net.hypixel:mod-api-forge` - the 1.8.9 implementation we would actually target `[WEB]` |
| HM API (Fabric library) | https://github.com/AzureAaron/hm-api | `src/main/java/net/azureaaron/hmapi/network/HypixelNetworking.java`, `events/HypixelPacketEvents.java` `[WEB]` |
| PublicAPI (Java wrapper) | https://github.com/HypixelDev/PublicAPI | Java client for api.hypixel.net `[WEB]` |
| Skyblocker | https://github.com/SkyblockerMod/Skyblocker | `src/main/java/de/hysky/skyblocker/utils/{ApiAuthentication,ApiUtils,Http,NEURepoManager,ProfileUtils}.java`, `skyblock/profileviewer2/ProfileViewer.java`, `profileviewer2/utils/{ItemLoader,PetLoader,ProfileItemStorage}.java`, `profileviewer2/pages/{SkillsPage,SlayersPage,InventoryPage}.java`, `utils/datafixer/LegacyItemStackFixer.java`, `utils/mayor/MayorUtils.java` `[WEB]` DeepWiki |
| NotEnoughUpdates | https://github.com/NotEnoughUpdates/NotEnoughUpdates | `src/main/java/io/github/moulberry/notenoughupdates/NEUManager.java`, `util/ItemResolutionQuery.java`, `itemeditor/NEUItemEditor.java` `[WEB]` |
| SkyHanni | https://github.com/hannibal002/SkyHanni | `src/main/java/at/hannibal2/skyhanni/utils/ItemUtils.kt`, `utils/SkyBlockItemModifierUtils` `[WEB]` DeepWiki |
| Senither facade | https://github.com/Senither/hypixel-skyblock-facade | `src/` - profile parsing, weight strategies, `Pets` weight generator `[WEB]` |
| Lily weight | https://github.com/Antonio32A/lilyweight | `getWeightRaw(skillLevels, skillXp, cataCompletion, masterCompletion, cataXp, slayerXp)` `[WEB]` |
| SkyHelper API | https://github.com/DuckySoLucky/SkyHelperAPI | `v1/profiles`, `v1/items`, `v1/bingo`, `v1/calendar` routes `[WEB]` |
| SkyCrypt | https://github.com/SkyCryptWebsite/SkyCrypt | Next.js/JS profile viewer - the best open reference for networth + talisman logic `[INFERRED]` |
| Plancke PHP | https://github.com/Plancke/hypixel-php | `src/util/games/bedwars/ExpCalculator.php` `[WEB]` |
| Breezil (TS typed parsers) | https://github.com/breezil (docs: breezil.github.io) | `hypixel-api` (`parsePlayer`), `hypixel-parsers` (`parseBedWars`), `packet-defs` (`HYPIXEL_CHANNELS = { HELLO: "hyp:hello", LOCATION: "hyp:location", PARTY_INFO: "hyp:party_info", PING: "hyp:ping" }`) `[WEB]` |

### Hypixel Mod API (plugin messages, no HTTP)

`[WEB]` HypixelDev/ModAPI + the preview forum thread:

- Channels: `hypixel:hello`, `hypixel:ping`, `hypixel:party_info`, `hypixel:player_info`,
  `hypixel:register`, event channel `hyevent:location` (Breezil docs use `hyp:` short forms).
- `location`: `serverName`, `serverType` (optional), `lobbyName`, `mode`, `map` - the `/locraw` replacement.
- `party_info`: in-party flag, members (`uuid`, role, etc.).
- `player_info`: player rank, package rank, monthly package rank, prefix.
- Each message carries a version byte; server replies start with a success boolean, then either fields or an error string.
- Use-case for us: detecting "on Hypixel / in lobby / in Bedwars map" without a key at all.

---

## 6. What Lunar itself ships / shows

`[LOCAL]` from the Lunar harvest and the mod catalog (`research/data/lunar-modules-options.json`,
`research/17/lunar-harvest/...`, `crates/ojbs-core/src/hypixel.rs`):

- Modules: `hypixel-bedwars` (10 options), `hypixel-mod` (26), `hypixel-stats` (1), `skyblock` (80) -
  `research/81-module-parity-matrix.md`.
- Bedwars HUD children (`Hypixel Skyblock-mods.json` profile data): `HYPIXEL_BEDWARS_HEIGHT_LIMIT_CHILD`,
  `HYPIXEL_BEDWARS_RESOURCE_COUNTER_CHILD`, `HYPIXEL_BEDWARS_UPGRADE_DISPLAY_CHILD` (with `excludedItems`),
  plus `HYPIXEL_TPS` under `HYPIXEL_MOD`, and team/timers children in the module id list.
- `hypixel-bedwars` options: colored beds (team colour), practice-mode colour, hardcore hearts after bed loss,
  hide food bar, hide armor bar, custom trap alert + mute + primary/sub colours.
- `hypixel-mod` options: level head (number colour, colour, above-head), Hypixel autocomplete,
  Bedwars level format, auto-gg/anti-gg, auto-tip, auto-friend, auto-who, guild/tab/MOTD cleanup,
  chat hiding (PM/team/party/guild/shout/spectator/join/leave/lobby statuses), soul-well and mystery-box
  announcement hiding.
- `hypixel-stats`: enabled only - "Tracks stats across different Hypixel games"; the stat rows come from
  Lunar's backend, not the public API.
- `skyblock` options: health/mana/defense/speed HUDs, dungeon solvers, terminal solvers, Livid solver,
  powder/whisper/farming visitor trackers, garden pests, sea creature alerts, fairy souls, Kuudra, slayers,
  bingo tab widgets (`skyBlockTabWidgetHuds: ["Visitors","Pests"]`), command UI keybind.
- Bundled datasets Lunar reads: `hypixel/quickplay.json`, `hypixel/teamview.json`, `hypixel/bedwars.json`
  (18 maps, bed locations, build heights), `hypixel/skyblock/**` (47 JSON files: `pets`, `enchants`, `minions`,
  `skill-xp`, `max-levels`, `fairy-souls`, `dungeon/{rooms,routes,quiz-key,trash-items,waterboard-solutions}`,
  `fishing/{sea-creatures,baits,...}`, `api-items-override`, `unlisted-items`, `item-textures`, …),
  `data/hypixel/autocomplete.json`, `hypixel/bedwars_levels_format.json`.
- Lunar backend (not the public API): `thirdpartycache.lunarclientprod.com/hypixel/{skyblock/profile,
  ursa-minor/player, ursa-minor/v2/{election,garden,items,profiles}}` and
  `api.lunarclientprod.com/game/skyblock/lowest-bins` - `research/66-lunar-network-auth-altmanager-re.md`
  lines 88-89. Lunar proxies/caches Hypixel data server-side and serves its own lowest-bin prices.

---

## 7. What our modules could display

| Our module | Source | Fields to show |
|---|---|---|
| Hypixel stats HUD (`hypixel-stats`) | `/v2/player` (cached), `/v2/status`, ModAPI `location` | Network level (`networkExp`), rank/prefix, karma, current game + map, online friends, guild tag |
| Bedwars HUD | `stats.Bedwars.*` + Lunar prestige table | Star level + prestige colour, FK/ FD ratio, W/L, winstreak, beds broken/lost, per-mode breakdown, resources |
| Bedwars overlay (in-game) | Scoreboard/tab (no API needed) | Team beds, generators, height limit, upgrades - Lunar's `bedwars.json` has map bed locations/build heights |
| SkyBlock HUD | `/skyblock/profiles` (cached), NEU-REPO item JSON | Skill average, cata level, slayer levels, purse, magical power, networth, profile weight (Senither/Lily), active pet |
| SkyBlock item tooltips | `ExtraAttributes` NBT + NEU-REPO + `/resources/skyblock/bingo|items` | Internal id, rarity, stars, enchants, pet level, bingo goal progress |
| Bingo | `/resources/skyblock/bingo` (keyless) + `/skyblock/bingo` | Current event goals, completed goals |
| Mayor / election | `/resources/skyblock/election` (keyless) | Current mayor, perks, minister, candidates |
| Bazaar / auction price HUD | `/skyblock/bazaar`, `/skyblock/auctions` (keyless) | Buy/sell price, flip margin, lowest BIN (Lunar uses its own lowest-bins backend) |
| Quickplay / team view | `hypixel/quickplay.json`, `teamview.json` `[LOCAL]` | Game list, party colours - no network |
| Level head / chat cleanup | `/v2/player` (cached) + chat patterns | Bedwars star, network level, rank prefix |

Integration notes:

- A mod cannot ship a Hypixel API key. Either ask the user for one (store it locally, never log it), or build on
  the keyless endpoints + ModAPI + scoreboard/tab parsing. Lunar itself is exempt in practice because it is a
  first-party partner; we are not.
- Cache hard: player/profile responses minutes-to-hours, resources endpoints (items, skills, collections,
  election) days or until `lastUpdated` changes. Batch `/skyblock/profiles` once per player rather than per HUD
  tick.
- Bounded parsing: item NBT comes from the server and can be hostile - cap the decoded size, depth and list
  lengths before walking it (our `SkyblockIndex` caps at 64 KiB per entry, 512 entries, depth 16).
- Prefer `ExtraAttributes.id` + `/resources/skyblock/items` over lore parsing.
- 429 handling: read the `RateLimit-*` headers, back off, and keep serving stale cache.
