---
name: serverdata-parsing
description: Parse Minecraft server surfaces (tab list, sidebar, chat, join address) into bounded typed data. Use when working on the ojbs-core serverdata framework, adding or fixing a gamemode extractor (HCF, Bedwars, SkyBlock, UHC, Duels, Practice, Prison), handling colour codes, or wiring Hypixel API data.
---

# Server-data parsing

Framework: `crates/ojbs-core/src/serverdata/` (`mod.rs`, `mode.rs`, `colour.rs`,
`sidebar.rs`, `tablist.rs`, `extract/`). Companion parsers: `hcf.rs`, `teamview.rs`,
`hypixel.rs`, `chat_patterns.rs`. Every gamemode exposes the same four surfaces - tab list,
sidebar, chat, join address - and only the vocabulary differs, so parse the surfaces once
and let a per-mode extractor read them.

## API

```rust
parse(&ServerText<'_>, &ServerDataConfig) -> ServerData

ServerText { address, sidebar_title, tab_header, chat, tab_lines, sidebar_lines }
ServerData { mode, detection, tab: Vec<TabEntry>, sidebar: Sidebar, extracted: Extracted }
```

`Extracted` has one slot per mode (`hcf`, `bedwars`, `skyblock`, `uhc`, `duels`,
`practice`, `prison`, `generic`); only the matching mode's slot is filled.

## Bounds - never lift them

`MAX_TAB_ENTRIES 80`, `MAX_TAB_TEXT_CHARS 256`, `MAX_SIDEBAR_LINES 32`,
`MAX_SIDEBAR_TEXT_CHARS 128`, `MAX_CHAT_LINES 64`, `MAX_TEXT_CHARS 256`,
`MAX_MODE_EVIDENCE 16`, `MAX_TIMERS 16`, `MAX_TEAMMATES 8`.
`ServerDataConfig::sanitized()` clamps hostile values; `enabled = false` returns
`ServerData::default()`; `force_mode` overrides detection (confidence 100).

## Colour and text

`§x` and `&x` legacy codes are stripped, control characters become spaces, and every string
is capped by `cap_chars` (chars, not bytes). Use `styled_runs` / `visible_width` for drawing;
never slice by byte index. `normalize_key` is the case/colour-insensitive key used for label
matching.

## Tab list (`tablist.rs`)

Two real shapes:

- **display string** - the whole row as styled text, e.g. `§7[§bMVP§7] §fNotch §7(§e42§7)`.
  The name is the first unbracketed, non-label token; a pipe row (`Frost | Alex | 1.5`) takes
  the second cell because the first is the faction/team.
- **explicit parts** - prefix/name/suffix already separated by scoreboard teams: use
  `TabEntry::from_parts(prefix, name, suffix, ping)`. No guessing.

Name heuristic: 3..=16 chars, alphanumeric/underscore, starts with a letter or `_`, contains
a letter, not in `LABEL_WORDS` (`kills`, `dtr`, `team`, `stats`, ...), not bracketed.
Ping: negative is Minecraft's "unknown" -> `None`, positive clamps to `MAX_PING 9999`.
Team colour: first explicit colour in prefix, else name, else row. Malformed rows return
`None` and are skipped by `parse_tab_lines`.

## Sidebar (`sidebar.rs`)

A line splits on the first `:`, `»`, `›`, `>`, `|`, `=` or spaced ` - `. A `:` only splits
when the label has a letter, so a bare clock (`12:34`) stays whole. Leading bullets
(`• * > » | -`) are stripped first. No separator -> label-only row, kept. A bare section
header (`KOTH`) pairs with the next plain line; an explicit empty value (`Label:`) ends the
section. Read with `find_line`, `find_prefixed`, `value_for`, `value_for_any`, `find_value`.

The same sidebar is what the SCOREBOARD HUD element renders: its typed content is
`ScoreboardData` / `ScoreRow` and it draws at most 15 rows (`> 15` is skipped,
`MAX_SCOREBOARD_ROWS` in `crates/ojbs-core/src/hud_content/format.rs`, commit `09e3426`).
The agent's packet-side twin (`state_writer::sidebar_summary`, b715bbc) reads display
slot 1 from the tracked scoreboard, keeps 15 rows sorted score desc then entry name,
and carries the objective id and display title separately - same cap, different source
(wire packets vs. rendered text).

## Mode detection (`mode.rs`)

Weighted keyword scoring: address 5, sidebar title 4, tab header 3, chat 2 (max 4 hits per
mode). Highest total wins; ties keep `Mode::ALL` order with `Unknown` last; confidence is
`best / total * 100`; no signal is `Unknown` with 0. Keywords of 3 chars or fewer match whole
alphanumeric tokens, longer ones match substrings of the normalised text.
`Mode::from_wire` accepts aliases (`bed_wars`, `bw`, `sky_wars`, `ffa`, `factions`, ...).

## Extractors (`extract/`)

- Read the sidebar by label; a missing value stays `None` - never 0, never a guess.
- Parse numbers only from the real shapes; a number that does not parse is `None`.
- Cap every returned collection (`MAX_TIMERS`, `MAX_TEAMMATES`).
- HCF reuses `crate::hcf` (DTR token/float/colour, roster from the tab list, sidebar money);
  generic covers playtime, session, server, player count and day.
- A new mode means: a `Mode` variant, a detector keyword set, an extractor module, a slot in
  `Extracted`, tests with real-shaped lines and garbage input.

## Real gamemode vocabulary (`research/103`)

Hypixel quickplay has 22 games / 115 modes; Lunar's server mappings have 32 `gameType`s over
1,502 servers; Lunar gives first-class mods to only five mode families (SkyBlock/SBA/NEU,
BedWars, UHC, Hypixel Stats, HCF/teamview). "Practice" means both practice servers and
Bedwars practice; "UHC" is a game, an overlay and a tier mode. Do not invent a module for a
mode that only has a mapping category. Internal names have up to four spellings
(`research/104`): lang id, Apollo module id, class/package, game-data key.

## Server-specific HUD requirements (`docs/reference/SERVER-FEATURES.md`)

These are parity targets, not extras: when a server exposes data in the tab
list, sidebar, chat or item lore, Lunar parses it and re-renders it.

- HCF/factions (AstralMC, Hydra, Velt): nametags show faction name and DTR;
  faction HUD shows own faction, DTR, lives, balance, focus, rally; team
  markers, KOTH timers, Citadel/Hell events, conquest. Max DTR scales with
  online members, with freeze/regenerate states and raidable-state colours.
  Sources: tab list, sidebar, chat (`/f show`), Apollo team data.
- SkyBlock (Hypixel): sidebar parser, dungeon timers, item lore, NEU/SBA-style
  overlays. 2.23.41 carries `SKYBLOCK_CHAT_WAYPOINTS`, `SKYBLOCK_DIANA_MOB_HUD`
  and `PROFIT_TRACKER` (`research/144`).
- Bed Wars / duels / practice: stats, win streaks, timers.
- Never invent data the server does not send. Coverage map: `research/103`;
  parser: `crates/ojbs-core/src/serverdata/`; HCF helpers: `crates/ojbs-core/src/hcf.rs`.

## Chat patterns and waypoint data (`research/auto-intel-20261219-2213-cosmetics-emotes-waypoints-chat`)

Lunar's shipped pattern files live under `%USERPROFILE%\.lunarclient\offline\multiver\`:

- `user-message-patterns.json` - six named regexes (`vanilla`, `vanillaWhisper`, `hypixel`,
  `hypixelWhisper`, `hypixelSkyBlock`, `hypixelPit`) with named groups `username`, `contents`,
  plus `tag/lvl/rank/guildRank/direction/emblem`.
- `waypoint-patterns.json` - two patterns, `coordinates` and `hcf`, both with named `x/y/z`
  groups; a leading `-` and decimals are allowed.
- `kill-sound-chat-patterns.json` - 2 filters, 5 patterns with `<target>`/`<username>`
  placeholders.

Our `ChatPattern` (`crates/ojbs-core/src/chat_patterns.rs:133-137`) keeps `regex, kind,
group_coords, group_label` but has no general named-group map, so `username`/`contents` from the
message patterns cannot be consumed yet. Add a named-group map instead of a special case per
pattern.

Waypoint store: `%USERPROFILE%\.lunarclient\settings\game\waypoints.json` is `version: 44`,
`coreVersion: 4`; `LunarWaypointStore` defaults match
(`crates/ojbs-core/src/waypoint/store.rs`). Keep those constants on save.

Parsing rules from Lunar's own bug fixes: tolerate decimals, negatives and optional labels in
coordinate text, and guard the Add Waypoint screen on a loaded world.

## Hypixel API and data layer (`research/113`)

Base `https://api.hypixel.net` (`HYPIXEL_API_BASE_URL`). Keys go in the `API-Key` header
(legacy `?key=` still works); the env var is `HYPIXEL_API_KEY` (`API_KEY_ENV`).
Default limit 300 requests / 5 minutes; read `RateLimit-Remaining` / `RateLimit-Reset`,
cache per UUID, stop at 0. Never ship a key in a public mod; keyless resource endpoints exist
(`/v2/resources/games`, `/resources/skyblock/items`, ...). SkyBlock inventory payloads are
`item_bytes` = base64 -> gzip -> NBT compound
`{i:[{id, Count, tag:{display, ExtraAttributes, ...}}]}`. GameType ids map to database names
(`58 BEDWARS` -> `Bedwars`, `63 SKYBLOCK` -> `SkyBlock`); stats live under
`player.stats.<DatabaseName>`.

The Rust side is `crates/ojbs-core/src/hypixel.rs`: the HTTP surface is bounded
(`MAX_RESPONSE_BYTES` 8 MiB), `RateLimit::from_headers` + `Backoff` handle the 429 shape,
and `MockHttpTransport` (push a response or error, then inspect `requests()` /
`request_count()`) keeps tests off the network. Lunar's bundled Hypixel datasets are
parsed and capped: `autocomplete.json`, `bedwars_levels_format.json`,
`quickplay.json` and `skyblock/**` through `HypixelData::load_from` - 16 MiB input,
512 quickplay games, 512 SkyBlock entries at 64 KiB each and depth 16, 256 prestiges,
256 autocomplete values at depth 8. SkyBlock weight maths: `senither_skill_weight`,
`senither_slayer_weight`, `catacombs_weight`, `dungeon_class_weight`, combined by
`senither_weight(...)` with overflow past `max_level` (exponent 0.968). The NBT reader
caps depth 16, 512 entries, 32 KiB strings and 65,536 tags.

### Response shapes (`research/113`)

- `/v2/player?uuid=` -> `{success, player}`; `player` has `displayname`, rank fields,
  `firstLogin/lastLogin/lastLogout` (epoch ms), `stats.<DatabaseName>`, `achievements`.
  Stats keys live under the database name: `Bedwars`, `SkyBlock`, `SkyWars`, `Duels`, `Pit`.
- `/v2/status` -> `{success, uuid, online, session{online, gameType, mode, map}}`;
  `/v2/recentgames` -> `games[]{date, gameType, mode, map, ended}`; `/v2/guild` ->
  `guild{_id, name, members[], coins, created}` (inner guild keys partly inferred).
- Keyless: `/v2/resources/games`, `/v2/resources/achievements`, `/v2/resources/challenges`,
  `/v2/resources/quests`, `/v2/boosters`, `/v2/counts`, `/v2/leaderboards`, and
  `/resources/skyblock/{collections,skills,items,election,bingo}`.
- `/skyblock/bazaar` -> `products{}` with `quick_status{sellPrice,sellVolume,buyPrice,buyVolume}`;
  `/skyblock/auctions` is paginated and carries `item_bytes`; `/skyblock/profiles?uuid=` ->
  `profiles[]{profile_id, cute_name, game_mode, selected, members{uuid:{player_data,
  inventory, skills, collection, slayer, dungeons, currencies, pets_data, jacobs_contest}}}`.
- Bedwars stats under `player.stats.Bedwars`: `Experience` (level is derived, not stored),
  `winstreak`, `*_bedwars` counters, prefixed per mode (`eight_one_`, `eight_two_`,
  `four_three_`, `four_four_`, `castle_`, dream/tourney). `achievements.bedwars_level`
  is Hypixel's computed level; the exact level comes from `Experience` (Plancke formula).
- Item join key is `ExtraAttributes.id` (in NEU-REPO `items/<INTERNAL_NAME>.json` and
  `/resources/skyblock/items`); never parse numbers out of lore when the NBT id plus the
  item catalogue can answer.


Local Lunar data to cross-check against:
`%USERPROFILE%\.lunarclient\offline\multiver\{hypixel,waypoint-patterns.json,user-message-patterns.json,teamview.json}`
and `research/17/lunar-harvest/`.

## Tests

```powershell
cargo test -p ojbs-core --offline serverdata
```

Always include hostile input: control characters, giant lines, missing sections, colour code
at the end, malformed numbers, 10x the caps. The parser must never panic, never exceed a cap,
never invent a value. A parser change without a garbage-input test is half a change.
