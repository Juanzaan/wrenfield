# 92 - Web intel: cosmetics, emotes, waypoints, chat, emoji

Agent 5 of 5, intel sweep, 2026-12-18. Read-only: no `crates/`, `java/` or existing `research/*.md` was touched. Downloads went to `%TEMP%\swarm\intel5\`.

Tags used below:

- `[WEB]` - fetched over HTTP in this pass (CDN, GitHub raw/codeload, lunarclient.dev, mctiers/subtiers docs, store sitemap).
- `[LOCAL]` - read from this machine (the Reversal tree at `%TEMP%\swarm\web\Lunar-Client-Reversal`, the installed `lunar.jar`, `%USERPROFILE%\.lunarclient` data files, `assets\lunar-metadata`).
- `[INFERRED]` - deduction from the cited facts, not observed directly.
- `no-data` - searched and found nothing public.

Relevant prior dossiers: `research/61` (Reversal data harvest), `research/78` (cosmetics UI contract), plus `research/29`, `research/65` (chat), `research/68` (waypoints), `research/20`, `research/51`, `research/62` (cosmetics renderer/model).

---

## 0. Numbers at a glance

| Quantity | Value | Evidence |
|---|---:|---|
| Public Lunar CDN index paths | 12,784 (12,321 + 463) | `[WEB]` `textures.lunarclientcdn.com/index/<hash>` |
| `assets/lunar/cosmetics.json` on CDN | 3,367,634 B, sha1 `ff9cfb73715e4a9f624616b4fb5224aeac4925ea`, **5,494 entries** | `[WEB]` |
| `assets/lunar/emotes/emotes.json` on CDN | 33,255 B, sha1 `0cf2a6363f01b99c0394dda7b1046296b6e39f5a`, **182 emotes**, 12 props files, 9 action files, 54 mesh-table entries | `[WEB]` |
| `assets/lunar/sprays.json` on CDN | 1,903 B, sha1 `09586ddb5b28c768f21406a280787642ea333249`, **5 sprays** | `[WEB]` |
| `assets/lunar/badges.json` on CDN | 9,068 B, sha1 `72bbe8531e8def1bba1b27b687fcbb09ba5b85df`, **42 badges** | `[WEB]` |
| Legacy `assets/lunar/cosmetics/index` CSV | 624,931 B, sha1 `d8467e2e551369c9947e39ed521b4197526df041`, **4,911 rows**, 12 columns | `[WEB]` |
| Store sitemap | 5,119 URLs: **4,731 product pages**, 24 collections, 212 partner pages | `[WEB]` `store.lunarclient.com/sitemap.xml` |
| Lunar emoji shortcodes (jar) | **1,912** | `[LOCAL]` `assets/lunar/emoji/shortcodes.json`, 175,456 B |
| Lunar emoji unicode maps (jar) | `unicodeAll` 1,377, `unicodeModern` 1,377, `unicode` 56, `characters` 1,328 | `[LOCAL]` |
| Lunar emoji bitmap sheets (jar) | 8 (`emoji_0..7.png`), glyph height 8, ascent 7 | `[LOCAL]` `assets/lunar/font/emoji.json` |
| Waypoint file sample | `version: 44`, `coreVersion: 4` | `[LOCAL]` `%USERPROFILE%\.lunarclient\settings\game\waypoints.json` |
| Vanilla cape list | **51** entries | `[LOCAL]` `offline\multiver\vanilla_capes.json` |
| Tier providers in config | 4: `tiertests`, `mctiers`, `subtiers`, `pvphq` | `[LOCAL]` `tier-tagger.json` |
| Kill sound types | 6 | `[LOCAL]` `KillSoundType` enum |
| Kill-message filters | 2 filters, 5 patterns total | `[LOCAL]` `kill-sound-chat-patterns.json` |

---

## 1. Lunar's public asset CDN

Base URL: `https://textures.lunarclientcdn.com` (CORS `*`). Two URLs:

- `index/<sha1>` - root index, a plain-text line per asset: `path sha1 size mtime`.
- `file/<sha1>` - one asset by content hash.

Root indexes used by the public assetviewer `[WEB]` (`src/config.ts`):

```
https://textures.lunarclientcdn.com/index/8a23771c424b9d0ada1e6ba339d70dec72e75fd7   (12,321 paths)
https://textures.lunarclientcdn.com/index/fd50b83af05c7cb6fc8cc886fed06f5e1ee16b1f   (463 paths)
```

### 1.1 In-scope metadata files, exact hashes

| CDN path | sha1 | bytes | mtime (UTC) |
|---|---|---:|---|
| `assets/lunar/cosmetics.json` | `ff9cfb73715e4a9f624616b4fb5224aeac4925ea` | 3,367,634 | 2026-08-24 22:12 |
| `assets/lunar/emotes/emotes.json` | `0cf2a6363f01b99c0394dda7b1046296b6e39f5a` | 33,255 | 2026-07-22 02:55 |
| `assets/lunar/sprays.json` | `09586ddb5b28c768f21406a280787642ea333249` | 1,903 | 2026-08-24 22:12 |
| `assets/lunar/badges.json` | `72bbe8531e8def1bba1b27b687fcbb09ba5b85df` | 9,068 | 2026-08-24 22:12 |
| `assets/lunar/cosmetics/index` (legacy CSV) | `d8467e2e551369c9947e39ed521b4197526df041` | 624,931 | 2026-01-05 02:18 |
| `assets/lunar/cosmetics/indexes/bodywear.json` | `8d5dd96bc87d9596754aac5cde5a042df13898ef` | 77,331 | 2026-05-06 20:29 |
| `assets/lunar/cosmetics/indexes/hats.json` | `d4aa5a180e1dfce27d7b940d5760154f4c641614` | 119,911 | 2026-05-06 20:29 |
| `assets/lunar/cosmetics/indexes/cosmetic_morphs.json` | `0c6940ca6b0d775b04eb2ac33eb645e1080829ca` | 415 | 2026-08-24 22:12 |
| `assets/lunar/cosmetics/indexes/shader_textures.json` | `8eb3f611349999fbf21d8b2f73d464e09717f49c` | 3,632 | 2026-06-12 00:16 |

Fetch pattern: `https://textures.lunarclientcdn.com/file/<sha1>`.

### 1.2 What the CDN does NOT carry

Searched all 12,784 index paths for `font/emoji`, `emoji/shortcodes`, `kill-sound`, `killsound`, `tier-tagger`, `waypoint`, `vanilla_capes`, `chat-pattern`, `shortcodes`: **no-data**. Those files live inside `lunar.jar` (emoji, profanity) or in the per-user data dir (waypoints, kill patterns, tier config, vanilla capes). The CDN is cosmetics/particles/icons only.

---

## 2. Catalogue state: repo snapshot vs public CDN vs installed client

| Source | Entries | Newest `releasedAt` | Max id | Notes |
|---|---:|---|---:|---|
| `assets/lunar-metadata/reversal-2.22.35/cosmetics.json` | 5,582 | 2026-09-15 | 9,712 | `[LOCAL]` Reversal snapshot |
| Public CDN `cosmetics.json` | 5,494 | 2026-08-24 | 9,605 | `[WEB]` fetched this pass |
| Installed `%USERPROFILE%\.lunarclient\textures\assets\lunar\cosmetics.json` | 5,866 | 2026-12-17 | 10,022 | `[LOCAL]` freshest |

Set comparison `[LOCAL]` + `[WEB]`:

- Repo vs CDN: **0 CDN-only ids**, **88 repo-only ids** (all >= 9,606). The public CDN is a strict subset of the Reversal snapshot.
- So the public CDN is *older in content* than the Reversal snapshot even though it is fetched now; the CDN `cosmetics.json` was last written 2026-08-24, before Reversal 2.22.35 (repo pushed 2026-09-16).
- The installed textures copy is newer than both and has 284 ids above the Reversal set (max 10,022) - the same merge story as `research/61` section 6, now with the public CDN as a fourth source.

Other metadata, same pattern `[WEB]` vs `[LOCAL]`:

| List | Public CDN | Reversal snapshot | Installed |
|---|---:|---:|---:|
| Emotes | 182 | 182 | **184** |
| Sprays | 5 | 5 | **7** |
| Badges | 42 | 42 | **46** |

Answer to "were cosmetics JSON / emote definitions updated publicly": the CDN is public and updated (cosmetics mtime 2026-08-24), but it lags the installed client. No new emote definitions appeared publicly since 2026-07-22; the installed client has 2 more. Cosmetics gained entries up to id 9,605 publicly vs 10,022 installed. `[WEB]` + `[LOCAL]` + `[INFERRED]` (CDN is a public mirror updated on its own cadence, not per client release).

Merge rule stays: **by numeric id, never array position** (`research/61`).

---

## 3. Store catalogue (public, unauthenticated)

- `https://store.lunarclient.com/sitemap.xml` - 947,398 B, 5,119 `<loc>` entries: **4,731 product URLs**, 24 collection URLs, 212 partner URLs `[WEB]`.
- Product URL shape: `https://store.lunarclient.com/products/<numericId>/<slug>` (e.g. `/products/7145853/yeti-hat`, `/products/6333800/bicep-curl`).
- Product pages are server-rendered and carry: category, tags, price and discount, a `Released:` date, related products, and the description. Example `[WEB]` Clouds Kanji: `$12.50` / `$11.25` / `1069` coins, tags Clouds/Sky/Japanese/Text, "Released: September 26, 2022", category cloak.
- No `application/ld+json` blocks on the partner page probed `[WEB]`. The data is in the Next.js payload, so a harvester needs to parse the flight data or the rendered HTML `[INFERRED]`.
- No documented public store API was found. Probes of `/api/products`, `/api/categories`, `/api/store` all failed `[LOCAL]` probe, so treat the sitemap + pages as the public surface.
- Store product ids are a different namespace from cosmetic ids (7-digit store ids vs cosmetic ids up to 10,022) `[INFERRED]`.

Store categories seen across pages: Wings, Coins, Lunar FM, Jams, Emotes, Lunar+, Pets, Bundles, Bodywear, Cloaks, Suits, Auras, Headwear, Companions.

---

## 4. Metadata schemas on the CDN

### 4.1 `cosmetics.json` (5,494 entries, 15 fields)

```json
{"id":9605,"name":"Anime Beach","resource":"lunar:cosmetics/cloaks/anime_beach.webp",
 "category":"cloak","indexType":"NONE","morph":"","morphDuration":null,
 "geckolibCosmetic":false,"special":false,"animated":false,
 "hideOnProfileExternal":false,"colors":["BLUE","YELLOW"],
 "tags":["AESTHETIC","SUMMER"],"releasedAt":"2026-08-24T19:27:50.000Z","scalable":false}
```

Category counts on the CDN copy:

| Category | Count | Category | Count |
|---|---:|---|---:|
| cloak | 2,623 | auras | 66 |
| hat | 480 | neckwear | 61 |
| bandanna | 448 | shields | 43 |
| pet | 440 | belts | 39 |
| dragon_wings | 412 | glasses | 39 |
| mask | 255 | companion | 19 |
| suits | 204 | wristwear | 10 |
| backpack | 157 | shovel | 3 |
| bodywear | 101 | sword | 2 |
| shoes | 91 | hand | 1 |

Id range 1..9,605. **`slots` and `compatibilityPreset` are absent on all 5,494 CDN entries** `[WEB]`; `research/78` found both fields on all 5,866 installed entries. The CDN carries the older schema.

### 4.2 `emotes.json`

`{props: string[12], actions: string[9], meshes: {name: {visible?, texture?}} [54], emotes: [...]}`.
Emote entry: `{id, name, duration, looping, author, morph?, stopOnMove?, renderCloak?, meshes?: [{name, show_at}], particleEffect?}`. All 182 entries match the Reversal snapshot count.

### 4.3 `sprays.json` (5)

`{id, name, resource, canCover, animated, glowing, particleColor, width, height, offsetX, offsetY, durationTicks, durationMilliseconds}`. Example: id 69 "Lunar (Gold)", `particleColor FFAA00`, `canCover true`.

### 4.4 `badges.json` (42)

`{id, name, description, resource, releasedAt, animated}`. Animated badges load `<file>.gif` instead of `.webp` (`BadgeManager.method4`, `research/78` section 8).

### 4.5 Legacy CSV `cosmetics/index` (4,911 rows, 12 columns)

No header. Sample rows:

```
9003,,,BSOD Shades,,true,glasses,NONE,cosmetics/models/gek/hats/bsod_shades/bsod_shades.gek.json,true,8_BIT,BLUE|BLACK
1,,,YouTube Red,,false,cloak,NONE,cosmetics/cloaks/youtube_1.webp,false,SIMPLE|LOGO,WHITE|RED
```

Column use per assetviewer `[WEB]`: `0` id, `3` name, `6` category, `7` indexType, `8` resource path, `10` tags (`|`-joined), `11` colors (`|`-joined). Columns `5` and `9` look like animated/geckolib flags `[INFERRED]`. It is a legacy list, a subset-plus-typos of the JSON catalogue, useful only for ids the JSON lacks.

---

## 5. Community cosmetics tools and renderer references

| Project | URL | What it is | Value |
|---|---|---|---|
| **assetviewer** (Prometheus) | `https://github.com/prometheusreengineering/assetviewer` - live at `https://assetviewer.prometheusreengineer.ing` | AGPL-3.0 Vue/three.js viewer for Lunar + Dawn + Essential cosmetics | The best public renderer reference: reads the CDN indexes, parses geckolib/OBJ/2D wings/cloaks/emotes |
| **minecraft-lunar** (Prometheus patch) | `https://github.com/prometheusreengineering/minecraft-lunar` | Mixin patch that unlocks all cosmetics and saves equipped state | Persistence file layout: `outfit_tree.bin`, `emotes.bin`, `sprays.bin`, `lunar_plus.bin`, `logo_color.bin`; uses `hasAll` flag, never individual ids |
| **Lunar-Client-Unlockall** | `https://github.com/SmtimesIWndr/Lunar-Client-Unlockall` | Java agent that unlocks cosmetics, emotes, badges, sprays, Lunar+ | Another implementation of the same `hasAll` approach |
| **lunar-client-qt** | `https://github.com/Nilsen84/lunar-client-qt` | Launcher rewrite with cosmetics unlocker | Historical reference |
| **lunar-unlocker** | `https://github.com/0n4u/lunar-unlocker` | Windows x64 loader + JVM bridge + bytecode transform | Runtime mapping approach; author stopped maintaining 2026-12-12 |
| **lunar-client-capes** | `https://github.com/TheExploration/lunar-client-capes` | Forge 1.8.9 mod showing Lunar capes | Repo is now only README/LICENSE (4 KB); claims 660+ capes, missing ~350 cloaks at release `[WEB]` claim, not verifiable from the repo |

assetviewer renderer specifics `[WEB]` (`src/providers/lunar/catalog.ts`, `emotes.ts`, `index.ts`):

- `Kind = gek | obj | wing2d | cloak | emote | image | file`.
- Cloaks are loaded as the OptiFine 22x17 cape layout, scaled by an integer; animated cloaks stack frames.
- 2D wings draw a flat webp on `simple_2d_wings.geo.json`.
- Legacy hats/bandannas/masks are shared OBJ models keyed by `indexType`.
- Emotes are Blockbuster `.bobj` actions played on the player body; action blocks are extracted from multi-MB action files, props come from `emotes/models/props.bobj`, particles from `particles/configuration.json` morphs or `particleEffect`.
- `GEK_CATEGORY` maps model folders to catalogue categories: hats, suits, pets, wings, shoes, shields, auras, backpacks, companions, wristwear, items.

This is the same asset pipeline documented locally in `research/20`, `51`, `62`, but with a working open-source consumer that is worth diffing against our renderer.

---

## 6. Emoji and chat data

### 6.1 Lunar's own emoji tables (in `lunar.jar`)

`[LOCAL]` entries: `assets/lunar/emoji/shortcodes.json` (175,456 B), `assets/lunar/font/emoji.json` (14,959 B), `assets/lunar/textures/font/emoji_0..7.png` (8 sheets, 2,869,507 B total).

`shortcodes.json` top-level schema:

```
twemoji      "17.0.3"
emojibase    "17.0.0"
shortcodes   { <shortcode>: <emoji> }        1,912 entries
unicodeAll   { <emoji>: <shortcode> }        1,377
unicode      { <emoji>: <shortcode> }           56
unicodeModern{ <emoji>: <shortcode> }        1,377
characters   { <char>: <name> }              1,328
textSymbols  "<49 chars>"
```

Caveats: these are unique-key counts after JSON parse (duplicate keys collapse), and the console cannot render the glyphs - the file itself is UTF-8 emoji. `[LOCAL]`

`font/emoji.json` is a Minecraft font `providers` array: 8 bitmap providers, `lunar:font/emoji_0.png` … `emoji_7.png`, `height: 8`, `ascent: 7`. `[LOCAL]`

Consumption in the client `[LOCAL]` (`ChatEmojiTransformer`, `Chat2`): shortcode regex `:([A-Za-z0-9_+-]+):`, lookup map loaded from `shortcodes.json`, emoji font copied to a resource pack from `/assets/lunar/font/emoji.json`, chat option `CHAT_EMOJI`, `CHAT_EMOJI_UNICODE_ONLY`, `CHAT_EMOJI_CONVERT_SHORTCODES`, max 20 autocomplete suggestions.

### 6.2 Lunar chat mod options (official docs)

`https://lunarclient.dev/apollo/developers/mods/chat` `[WEB]`. Verified from the start of the option list (the page continues past what was extracted): `ENABLED`, `UNLIMITED_CHAT`, `MODERN_CHAT_LENGTH_HYPIXEL`, `LONG_CHAT_SINGLEPLAYER`, `STACK_MESSAGES`, `STACK_MESSAGES_TIME_BASED`, `TIME_BASED_STACK_MESSAGES_TIMEFRAME` (Integer, default 10, 1..60), `CHAT_STACK_IGNORE_BLANK`, `CHAT_STACK_IGNORE_BREAK`, `CHAT_HEIGHT`, `CHAT_SHADOW`, `DISABLE_CHAT`, `NO_CLOSE_MY_CHAT`, `CHAT_PING_EXACT_MATCH`, `CHAT_HEADS`, `CHAT_HEADS_FETCH_UNKNOWN`, `CHAT_EMOJI`, `CHAT_EMOJI_UNICODE_ONLY`, `CHAT_EMOJI_CONVERT_SHORTCODES`, `COPY_CHAT`, `COPY_CHAT_RIGHT_CLICK`, `HOVER_IMAGE_PREVIEW`, `MIN_IMAGE_SIZE` (extraction cut here).

Chat image hosts `[LOCAL]` (`ChatImagePreview` / `Chat5`): `https://lunr.pics/<id>` is rewritten to `https://lunr.pics/i/<id>.png`; `https://imgur.com/<id>` to `https://i.imgur.com/<id>.png`.

Chat filters in the jar `[LOCAL]`:

- `assets/lunar/profanity/profanity_filter.json` (3,762 B): `{words: {normal: 14, high: 34}, regex: {normal: 11, high: 72}}`.
- `assets/lunar/streamer/filter` (2,205 B, 75 lines): streamer-name filter list.

### 6.3 Public emoji data equivalents

| Source | URL | Status |
|---|---|---|
| emojibase (what Lunar vendors, 17.0.0) | `https://github.com/milesj/emojibase` | `[WEB]` repo exists; `emojibase-data/<locale>/{data,compact}.json`, `shortcodes/<preset>.json` |
| iamcal/emoji-data | `https://raw.githubusercontent.com/iamcal/emoji-data/master/emoji.json` | `[WEB]` HTTP 200, 1,359,023 B |
| github/gemoji | `https://raw.githubusercontent.com/github/gemoji/master/db/emoji.json` | `[WEB]` HTTP 200, 413,367 B |
| Twemoji (maintained fork) | `https://github.com/jdecked/twemoji` | `[WEB]` repo exists; Lunar vendors twemoji 17.0.3 |
| Pixel Twemoji resource packs | `https://github.com/AmberWat/PixelTwemojiMC-18` (also `-9`) | `[WEB]` pack with `assets/emoji_shortcodes/lang/en_us.json` |

Lunar's own `shortcodes.json` is **not public** as a standalone file; it is only inside `lunar.jar` (or extractable by hash if ever pushed to the CDN, which it is not - see 1.2). `no-data` for a public copy.

### 6.4 Chatting (Polyfrost)

- Repo: `https://github.com/Polyfrost/Chatting`, Modrinth `https://modrinth.com/mod/chatting` (2,355,313 downloads, updated 2026-12-09) `[WEB]`.
- Supports Minecraft 1.8.9 on Ornithe, plus 1.21.x / 26.x on Fabric `[WEB]` README.
- Features: chat tabs, message buttons (copy/delete/save as image), search, chat window move/scale, player heads with 3D hat layer, chat peek, smooth scrolling, shortcuts.
- Chat tab file `[WEB]` `docs/chattabs.md`: `{MINECRAFT}/OneConfig/profiles/{PROFILE}/chattabs.json` (before 1.4.2-beta5: `W-OVERFLOW/Chatting/chattabs.json`).

`chattabs.json` schema (version 6):

```json
{"tabs":[{"enabled":true,"name":"ALL","unformatted":false,"lowercase":false,
          "starts":["..."],"contains":["..."],"ends":["..."],"equals":["..."],
          "regex":["..."],"color":14737632,"hovered_color":16777120,
          "selected_color":10526880,"prefix":"/pc "}],"version":6}
```

Default tabs: `ALL`, `PARTY`, `GUILD`, `PM`. The PARTY tab ships a full set of Hypixel party regexes, the GUILD tab matches `Guild >` / `G >`, the PM tab regex is `^(?<type>To|From) (?<prefix>.+): (?<message>.*)(?:)?$`. Colours are packed RGB ints. This is a directly usable spec for our chat tab model.

Other chat mods found `[WEB]`: `ChattingEnthusiast`, `Chat Heads`, `converse`, `ChatUtility`, `WeirdChat` (`https://github.com/SarahIsWeird/WeirdChat`, Discord shortcode -> Twemoji), `mod-chat-enhanced` (`@` player tagging + emoticons).

---

## 7. Waypoints

### 7.1 Official docs `[WEB]`

- Mod options: `https://lunarclient.dev/apollo/developers/mods/waypoints`. Option keys: `enabled`, `add-waypoints-from-chat`, `confirm-delete`, `death-waypoint`, `limit-death-waypoints`, `max-death-waypoints` (Integer, default 3, 1..20), `waypoint-beams`, `box-border`, `text-shadow`, `box-padding` (Float 4.0, 1.0..8.0), `show-icons`, `label-scale` (1.0, 0.1..2.0), `icon-scale` (1.5, 0.1..3.0), `highlight-waypoint-block`, `highlight-waypoint-block-line-width` (4.0, 1.5..7.5), `waypoint-show-distance`, `only-show-when-looking-near`.
- Apollo Waypoint module: `https://lunarclient.dev/apollo/developers/modules/waypoint` - `DisplayWaypointMessage{name, location, color, prevent_removal, hidden}`, `ResetWaypointsMessage`, text styles, Lightweight JSON envelope (`@type: type.googleapis.com/lunarclient.apollo.waypoint.v1.DisplayWaypointMessage`).

### 7.2 On-disk schema `[LOCAL]` (full model in `research/68`)

Sample file `waypoints.json`:

```
{"version":44,"coreVersion":4,"totalDeaths":7,"sortIndex":0,
 "groups":{"<uuid>":{"id","addedAtMs","name","server","world","dimension",
   "sortIndex","visible","isDefault","renderOptionsOverrideMembers",
   "renderConfig":{"showBeam","showText","showDistance","highlightBlock","icon","color"?},
   "type"}},
 "waypoints":{"mp:host[:port]":{"<world>":{"<uuid>":{
   "id","name","addedAtMs","icon","location":{"x","y","z"},"dimension",
   "isLegacyWaypoint","groupId","isSkyBlockWaypoint","skyBlockLocation",
   "sortIndex","groupIndex","visible","unremovable",
   "renderConfig":{...},"isDeathWaypoint","type"}}}}}
```

Icon ids are Lunar PixelIcons (`PI_MAP_PIN_SOLID`). `dimension: -999` means all dimensions (`research/68`). Server keys are `mp:`, `sp:`, `realms`, `hostedworld:`.

Older public schema (what community tools write):

```
{"waypoints":{"mp:host:port":{"":{"<name>":{"location","icon","addedAtMs",
  "isDeathWaypoint","visible","dimension","isSkyBlockWaypoint","skyBlockLocation",
  "sortIndex","dimensionKey","renderConfig","groupId"}}}},
 "groups":{"<uuid>":{"id","name","visible","sortIndex","isDefault","addedAtMs",
  "renderOptionsOverrideMembers","server","renderConfig"}}}
```

The current local file uses `waypoints[server][world][uuid]`; the converter writes `waypoints[server][""][name]`. Version skew, not a different feature `[INFERRED]`.

### 7.7 Community tools

| Tool | URL | What it does |
|---|---|---|
| BLC -> Lunar converter | `https://github.com/LucasSchmirl/MC_BLC_Lunar_WaypointConverter` | Python; merges Badlion `newWaypoints` into Lunar `waypoints.json`; generates groups with UUIDs, `mp:host:port` keys, `dimensionKey`, `renderConfig`; writes a Markdown table |
| Sharepoint | `https://github.com/JonnyP0g/Sharepoint` | Fabric 1.8.9 mod + relay to share waypoint packs; validates JSON depth <= 64, size <= 5 MiB; backups to `sharepoint-backups/` |
| LunarPlayerWaypoints | `https://github.com/seailz/LunarPlayerWaypoints` | Bukkit plugin setting a Lunar waypoint at a player's location |
| waypointAPI | `https://github.com/lyn1dev/waypointAPI` | Bukkit plugin skeleton for server-side waypoints (stub in the zip) |
| Artemis | `https://github.com/CrystallicDev/Artemis` | Forge 1.8.9 Apollo client for non-Lunar clients; implements waypoint, marker, chat, team-view modules |
| Fairy Soul waypoint packs | `https://hypixel.net/threads/skyblock-fairy-soul-waypoints-for-lunar-client.4530143` | Community waypoint JSON packs for SkyBlock |

---

## 8. Tier tagger

### 8.1 Lunar's config `[LOCAL]` `tier-tagger.json`

Top-level providers and their keys:

```
tiertests: apiUrl, gamemodesEndpointLegacy, gamemodesEndpointModern, tierEndpoint,
           fallbackGameModes, fallbackGameModesModern, gameModeData, mcTiersFormat
mctiers:   fallbackGameModes_com, fallbackGameModes_io, gameModeData
subtiers:  fallbackGameModes, gameModeData
pvphq:     gameModes, gameModeData
```

tiertests values:

```
apiUrl                  https://thirdpartycache.lunarclientprod.com/tier-tagger/tiertests
gamemodesEndpointLegacy gamemodes/legacy
gamemodesEndpointModern gamemodes/modern
tierEndpoint            tiers/current/all?minecraftUuid=%s
```

`gameModeData` maps a gamemode to `{icon, color}` (e.g. `BEDWARS: BW #8c1616`, `UHC: heart #cd484a`, `SWORD: dagger #6195d9`). `mcTiersFormat` maps a tier string (`S`, `A_PLUS`, `A_MINUS`, ...) to `{displayName, tier, pos}`.

Public endpoint verified live `[WEB]`:

```
GET https://thirdpartycache.lunarclientprod.com/tier-tagger/tiertests/gamemodes/modern
-> 200, 8,960 B, {"success":true,...}
   7 gamemodes: SPEARMACE, SWORD, UHC, SMP, NETH, MACE, CRYSTAL
```

Each entry carries Discord role/channel ids, an emoji, a unicode glyph, `colorHex` and scoring details. `gamemodes/legacy` and `tiers/current/all?minecraftUuid=<uuid>` are the other routes. No auth was required for `gamemodes/modern`.

### 8.2 Official docs and public tier APIs

- Tier tagger options: `https://lunarclient.dev/apollo/developers/mods/tiertagger` `[WEB]`. Defaults: `ENABLED false`, `SWITCH_ORDER false`, `COMBINE_SEPARATE_NAMETAGS false`.
- Tier colours `[WEB]`: HT1 `#FFFFCF4A`, MT1 `#FFEAC14F`, LT1 `#FFD5B355`; HT2 `#FFA4B3C7`, MT2 `#FF96A0AE`, LT2 `#FF888D95`; HT3 `#FFDD8849`, MT3 `#FFC8783C`, LT3 `#FFB36830`; HT4/MT4/LT4 `#FF655B79`; HT5/MT5/LT5 `#FF655B79`.
- MCTiers API v2: `https://mctiers.com/docs/v2` (OAS 3.1.1, v2.1.0; v1 deprecated 2026-06-01) `[WEB]`.
- SubTiers API: `https://www.subtiers.net/api-docs` (public GET, no auth; serves an MCTiers-compatible v2.1.0 read API) `[WEB]`.
- TierTests official tagger: `https://tiertests.com/resources/tier-tagger` `[WEB]`.
- PvPTiers: `https://pvptiers.com` (referenced by Lunar's provider list and third-party mods).

---

## 9. Kill sounds

Official mod options `[WEB]` (`https://lunarclient.dev/apollo/developers/mods/killsounds`): only `ENABLED` (Boolean, default false).

Enum `[LOCAL]` `KillSoundType`: `PLAYER_KILL, MELEE_KILL, BOW_KILL, ROD_KILL, THROWABLE_KILL, BEDWARS_WIN`; default `PLAYER_KILL`.

Per-type settings `[LOCAL]` `KillSoundSettings`: `volume` (default 100, 0..100), `fileName`, linked `KillSoundEntry`. Sounds are `mp3` or `wav` files in `<game profile dir>/killsounds/`, watched live by `DirectoryWatcher` and played via `bridge$playMp3FromURL`.

Chat-pattern file `[LOCAL]` `kill-sound-chat-patterns.json` (963 B, in the multiver data dir). Schema is the `KillSoundFilter` shape:

```json
[{"name":"MINECRAFT_DEFAULTS","patterns":["^<target> was (killed|slain|...) by \\b<username>\\b", "..."],
  "type":"ALL","gameTypes":[]},
 {"name":"HYPIXEL_GAMEMODES","patterns":["^<target>.* (was|by|of|to|...) .*\\b<username>\\b"],
  "type":"HYPIXEL","gameTypes":["BEDWARS","SKYWARS","DUELS"]}]
```

Placeholders: `<username>` is the local player (regex-quoted), `<target>` becomes `(?<target>\b[a-zA-Z0-9_-]{3,16}\b)`. `type` is one of `ALL`, `HYPIXEL`, `OTHER`. Two filters, five patterns total (4 + 1).

Public pattern lists: **no-data**. No repo, gist or docs page with Lunar's full pattern list was found; the file arrives in the user's data dir and is not on the CDN (1.2).

---

## 10. Capes, badges, sprays

### Capes

Two different things:

- **Vanilla/Mojang capes** `[LOCAL]`: `%USERPROFILE%\.lunarclient\offline\multiver\vanilla_capes.json` (6,669 B), schema `[{hash, name, rarity}]`, **51 entries**: COMMON 12, LEGENDARY 19, EPIC 6, RARE 5, UNCOMMON 6, MOJANG 3. Colour per rarity (`VanillaCapeManager`): UNCOMMON rgb(98,214,90), RARE rgb(56,194,224), EPIC rgb(179,0,224), LEGENDARY rgb(255,187,0), MOJANG rgb(224,41,43); COMMON falls through to no colour.
- **Lunar cloaks** `[WEB]`: category `cloak` in `cosmetics.json` - 2,623 on the CDN, 2,660 in the Reversal snapshot. Textures at `assets/lunar/cosmetics/cloaks/*.webp` (22x17 OptiFine layout). This is the real "Lunar cape list".

`vanilla_capes.json` is not on the CDN and no public copy was found `no-data`; it ships in the client data dir.

### Badges / sprays

- Badges: 42 public CDN, 42 Reversal, 46 installed. Schema in 4.4. Rendered in nametag/tab/profile chrome and stored in `Outfit.badge_id` (`research/78`).
- Sprays: 5 public CDN, 5 Reversal, 7 installed. 8 equipped slots, 8-segment wheel, max 1 active by default, max 8 covered blocks per placement (`research/78`).

---

## 11. What is already covered

- `assets/lunar-metadata/reversal-2.22.35` already stores the Reversal copies: `cosmetics.json` (5,582), `emotes/emotes.json` (182), `sprays.json` (5), `badges.json` (42), old-schema `cosmetics/compat.json`, `constants.molang`, `functions.molang`, `cosmetics/indexes/{bodywear,cosmetic_morphs,hats,shader_textures}.json`, and the particle schemes.
- `research/61` already documents: counts, category breakdown, emote summary, merge-by-id rule, and the 5,866 installed catalogue number.
- `research/78` already documents: the Locker UI contract, category tree, per-item payload, old vs new `compat.json` schemas, emote/spray wheels, badge/cape profile surface, data flow, and the missing pieces in our repo.
- Adjacent coverage: `research/29`/`65` chat UI and options; `research/68` waypoint model and file format; `research/20`/`51`/`62` cosmetics renderer and model pipeline; `research/63` Apollo protos.

Not covered before this file: the live CDN index and its current hashes; the legacy CSV; the store sitemap; assetviewer as a renderer reference; Lunar's emoji shortcode/font tables; profanity/streamer filters; kill-sound patterns and enum; tier-tagger provider config and public APIs; Chatting's tab schema.

---

## 12. Ranked top-10 data/assets to harvest

Ranked by value to the Lunar One replication, with coverage against what we already hold.

| # | Asset | Where | What to take | Already covered? |
|---|---|---|---|---|
| 1 | **Current CDN metadata set** | `textures.lunarclientcdn.com/file/{ff9cfb73..., 0cf2a636..., 09586ddb..., 72bbe853...}` + `cosmetics/index` `d8467e2e...` | Fresh `cosmetics.json`, `emotes.json`, `sprays.json`, `badges.json`, legacy CSV; verify ids against our snapshot | Partly: same files exist from Reversal in `assets/lunar-metadata`, but not the current CDN copies |
| 2 | **Installed textures catalogue** | `%USERPROFILE%\.lunarclient\textures\assets\lunar\` | 5,866 cosmetics (with `slots` + `compatibilityPreset`), 184 emotes, 7 sprays, 46 badges, new-schema `compat.json` | Counts only cited in `61`/`78`; the files are not in the repo |
| 3 | **Store product catalogue** | `https://store.lunarclient.com/sitemap.xml` (4,731 products) | Names, slugs, numeric ids, categories, prices, `Released:` dates, related items | No |
| 4 | **assetviewer source** | `https://github.com/prometheusreengineering/assetviewer` | CDN index reader, catalogue builder, geckolib/OBJ/2D-wing/cloak/emote loader, camera and fitting code | No; renderer knowledge exists in `20`/`51`/`62`, not this consumer |
| 5 | **Lunar emoji data** | `lunar.jar` (`assets/lunar/emoji/shortcodes.json`, `font/emoji.json`, `textures/font/emoji_*.png`) + public `milesj/emojibase`, `jdecked/twemoji` | 1,912 shortcodes, 1,377 unicode maps, 8 bitmap sheets; upstream refresh for future emoji | No |
| 6 | **Waypoint schemas and tools** | `waypoints.json` + `https://github.com/LucasSchmirl/MC_BLC_Lunar_WaypointConverter` + `https://github.com/JonnyP0g/Sharepoint` + lunarclient.dev docs | Current v44 schema, older community schema, group/renderConfig fields, option keys | Yes for the model (`research/68`); no for the public tools and version-skew matrix |
| 7 | **Chatting source + `chattabs.json`** | `https://github.com/Polyfrost/Chatting`, `docs/chattabs.md` | Tab schema v6, Hypixel party/guild/PM regex defaults, match keys, colours, prefixes | No; `29`/`65` cover Lunar's own chat, not Chatting |
| 8 | **Tier-tagger config + public APIs** | `tier-tagger.json` + `thirdpartycache.lunarclientprod.com/tier-tagger/tiertests/...` + `mctiers.com/docs/v2` + `subtiers.net/api-docs` | Provider list, gamemode icons/colours, tier format, endpoint shapes | No |
| 9 | **Kill-sound enum + chat patterns** | `KillSoundType.java`, `KillSoundFilter.java`, `kill-sound-chat-patterns.json` | 6 sound types, filter schema, `<username>`/`<target>` placeholders, 2 filters / 5 patterns | No |
| 10 | **Chat filters and emoji-adjacent data** | `assets/lunar/profanity/profanity_filter.json`, `assets/lunar/streamer/filter`, `https://github.com/AmberWat/PixelTwemojiMC-18` | Profanity words/regex by severity, streamer list, pixel Twemoji pack for the vanilla-style toggle | No |

Honourable mentions: the Apollo Cosmetic module docs (`https://lunarclient.dev/apollo/developers/private-modules/cosmetic` - emote ids, metadata variants, spray ids, NPC cosmetics), and `GET https://api.lunarclientprod.com/v1/user/{uuid}/appearance` (rank, nametag logo, Lunar+ colours, badge, equipped cosmetics; cached 60 s). The appearance endpoint is documented as public but an unauthenticated probe returned 400 for an undashed UUID and 404 for a dashed one `[LOCAL]` probe, so it needs a valid user or credentials `[INFERRED]`.

---

## 13. Negative results / no-data

- No public standalone copy of Lunar's `shortcodes.json` or `font/emoji.json`; both are jar-only (CDN search in 1.2).
- No public kill-sound chat-pattern list.
- No public dump of `tier-tagger.json`; it ships in the data dir (the public APIs it points at are documented).
- No public `vanilla_capes.json`.
- No public copy of `waypoints.json` binary/other format; JSON only.
- No documented public store API; sitemap is the only machine-readable index found.
- No files matching `font/emoji`, `emoji/shortcodes`, `kill-sound`, `tier-tagger`, `waypoint`, `vanilla_capes` anywhere in the 12,784-path CDN index.
- Lunar-Client-Reversal has had no push since 2026-09-16T20:56:24Z (`[WEB]` GitHub API), and its newest cosmetic is dated 2026-09-15 - no newer public Reversal data exists than what `assets/lunar-metadata` already holds.
- No gist with Lunar cosmetics JSON was surfaced by search; GitHub code search needs auth and was not used `[WEB]` search only.

---

## 14. Evidence index

Fetched `[WEB]`: `textures.lunarclientcdn.com` root indexes `8a23771c...`, `fd50b83a...` and files `ff9cfb73...` (cosmetics), `0cf2a636...` (emotes), `09586ddb...` (sprays), `72bbe853...` (badges), `d8467e2e...` (legacy CSV); `store.lunarclient.com/sitemap.xml` and partner/product pages; `lunarclient.dev/apollo/developers/mods/{chat,killsounds,tiertagger,waypoints}` and `/http-api/users/get-user-appearance`; `thirdpartycache.lunarclientprod.com/tier-tagger/tiertests/gamemodes/modern`; raw.githubusercontent.com for assetviewer (`config.ts`, `cdn.ts`, `src/providers/lunar/*.ts`, `README.md`) and emoji-data HEAD checks; codeload zips for Polyfrost/Chatting, MC_BLC_Lunar_WaypointConverter, Sharepoint, waypointAPI, lunar-client-capes; GitHub API repo metadata for Lunar-Client-Reversal, assetviewer, lunar-client-capes.

Read `[LOCAL]`: `lunar.jar` entries `assets/lunar/emoji/shortcodes.json`, `assets/lunar/font/emoji.json`, `assets/lunar/textures/font/emoji_0..7.png`, `assets/lunar/profanity/profanity_filter.json`, `assets/lunar/streamer/filter`; `%USERPROFILE%\.lunarclient\offline\multiver\{vanilla_capes.json, tier-tagger.json, kill-sound-chat-patterns.json}`; `%USERPROFILE%\.lunarclient\settings\game\waypoints.json`; `%USERPROFILE%\.lunarclient\textures\assets\lunar\{cosmetics.json, emotes\emotes.json, sprays.json, badges.json}`; the Reversal tree classes `KillSoundType`, `KillSoundSettings`, `KillSoundFilter`, `KillSounds`, `ChatEmojiTransformer`, `StickerStore`, `VanillaCapeManager`; `assets/lunar-metadata/reversal-2.22.35/*`; `research/29`, `61`, `65`, `68`, `78`.
