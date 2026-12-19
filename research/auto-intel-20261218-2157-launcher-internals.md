# Auto-intel 2026-12-18 21:57 - Lunar launcher/service internals (rotation #7)

Scope: launcher metadata contracts, profile store, verification caches, UI asset bundle.
Legit client artifacts only; no cheats, no anti-cheat evasion. Tags: [WEB] / [LOCAL] / [INFERRED].

## 1. What is new since our last docs

Prior coverage: `research/43` (launcher RE), `research/66` (network/auth), `research/85`
(launcher parity), `research/09` (metadata cache, same day). Deltas below.

| Item | Now | Previously recorded | Tag |
|---|---|---|---|
| Launcher version | `3.8.9-ow` (`misc.json`, `launcher.json` migration) | `3.8.9-ow` in 09 | [LOCAL] |
| Public launcher release | v3.8.8 published 2026-12-14; Homebrew cask pins `3.8.9` | 09 recorded the release feed only | [WEB] |
| `lunar-versions.json` | 10 version families, 37 subversions; family `26` has 8 subs incl. `26.4.1-rc-2` and `26.4.1`; default sub is `26.3` | 09 listed 7 subs for `26`, `26.4.1` as default | [LOCAL][WEB] |
| 1.8.9 entry | sub `1.8.9` default; modules `lunar` ("Lunar + OptiFine", default) and `forge`; loaders `["ichor"]` / `["ichor","forge"]`; Mojang assets id `1.8` | 15/09 same shape | [LOCAL][WEB] |
| Live `/metadata/versions/lunar` | 200, bare object `{launchResolution, branchReset, versions, recommendedLibraries}` - no wrapper, no `subversionAssets` | 09 flagged the wrapper drift | [WEB] verified 2026-12-18 |
| `/metadata/misc` | Requires `installation_id` (ZodError otherwise); returns `trustedSsoDomains, analytics, updater, terms, errorSolutions, ssoDomains` in addition to cached fields | 43/09 only saw the cached file | [WEB][LOCAL] |
| `/metadata/layout` | Requires `os` + `installation_id`; live keys `ads, alert, alerts, blogPosts, navItems, serversCta, shelfServers, topbarSocials, videoPromotion, carousel, announcements` | Cached layout in 09 had `servers` (18), `theme`, `navItems` | [WEB][LOCAL] |
| misc counts | 32 languages, 6 modpack project IDs, 13 GPU-fix driver versions, `contentGate {minDownloads:100000, minProjectAgeDays:14, enforceDelisted:true}` | 09: 7 modpacks, no contentGate detail | [LOCAL][WEB] |
| Online players | live `{game:46000, launcher:251200}`; cache `{51200, 272400}`; 09 saw `{56700, 300000}` | volatile counter, not a version signal | [WEB][LOCAL] |
| Feature flags | 20 on / 3 off; same identifiers as 09 (off: `ProfileModsExploreCTA, InstallVCRedistributable, TopbarOutplayedPromotion`) | unchanged | [LOCAL][WEB] |
| `profiles.db` | 6 tables: `schema_migrations` (12 rows), `schema_meta`, `profiles` (2 rows), `modpack_version`, `content_source`, `play_session` | 43 also listed `mod_placement` | [LOCAL] - 43 is stale on `mod_placement` |
| Profile rows | 1.8.9: `play_seconds=44768`, `launch_count=9`, `config_version=3`, `lunar_module=lunar`; 26.3: loaders `["ichor","fabric"]`, `lunar_module=fabric` | 43 had schema only | [LOCAL] |
| `launch-verify/` | `{version:1, keyDigest, verifiedAtLaunch, entries:[[absPath,"size:mtime:ctime:hash"]]}`; jre group 321 entries (Zulu `17.0.70.201-ca-jre17.0.21.1-win_x64`), artifacts 67 x3 groups, assets 722, natives 30, textures 719 x2 | 43 had one line "JSON per asset group" | [LOCAL] |
| `journal.json` | `{"version":1,"launchCount":12,"pendingLaunches":[]}` | 09 saw 11 | [LOCAL] |
| UI bundle | `uiIndex` 65 entries: 37 fonts (DMSans 18 weights, Panton, Minecraft Regular/Bold/Italic, MeltedMonster), 26 images, `index.css`, `transition.ogg`; `static/` has 76 JS files, 9,157,394 B (`index.js` 4,536,670; `data.js` 775,586) | 43/09 referenced bundles but no inventory | [LOCAL] |
| `installation-id` | plaintext UUID `670d0523-...` (36 B) | 09 documented it for game IPC | [LOCAL] |

## 2. Exact sources

Local, read-only [LOCAL]:
- `%USERPROFILE%\.lunarclient\launcher-cache\metadata\{misc,layout,lunar-versions,vanilla-versions,badlion-versions}.json`
- `%USERPROFILE%\.lunarclient\launcher-cache\{uiIndex-*.txt,texturesIndex.txt,installation-id}`
- `%USERPROFILE%\.lunarclient\launcher-cache\launch-verify\*.json` + `journal.json`
- `%USERPROFILE%\.lunarclient\db\profiles.db` (opened read-only, `mode=ro&immutable=1`)
- `%USERPROFILE%\.lunarclient\ui\3e187ab1...\` (`index.html`, `.sha1`, `static/*.js`)
- `%USERPROFILE%\.lunarclient\settings\{launcher.json,cache.json}`

Web [WEB]:
- `https://api.lunarclientprod.com/launcher/metadata/versions/lunar?branch=master` (200, 2026-12-18)
- `https://api.lunarclientprod.com/launcher/metadata/misc?scope=latest-ow&installation_id=<local id>` (200)
- `https://api.lunarclientprod.com/launcher/metadata/layout?scope=latest-ow&installation_id=<local id>&os=windows` (200)
- `https://www.lunarclient.com/changelog` - launcher v3.8.8 notes (2026-12-14): favorite profiles, Pin Version / Update All / automatic mod updates, profile sharing fixes, `--world` launch option, Mission Control content tab, 2 GB+ modpack import fix
- `https://formulae.brew.sh/cask/lunar-client` - cask 3.8.9, sha256 arm64 `8893637...`, x64 `2f93d69...`, linux `eaf33e1...`
- `https://launcher-releases.lunarclientprod.com/master/6e18b5a4f4ebbd4c7ecff572f1700cedce1f248bcb157adce5ec49be9e081a23/` - generic update feed root used by the cask

## 3. What to steal / implement next

- Metadata client, shape-tolerant: parse `data ?? root`, accept the wrapper (cached) and bare (live) forms, always send `installation_id` and `os`. Cache TTLs come from `refreshIntervals` (metadata 21,600,000 ms; servers 30,000; heartbeat 60,000).
- Version picker modelled as family -> subversion -> module, with `default` flags and loader list. 1.8.9 must surface both `lunar` (OptiFine) and `forge` modules.
- Home layout as data: `alerts[]` stack, `videoPromotion`, `topbarSocials`, `shelfServers`, `blogPosts`, `ads`, `announcements`. The live schema already differs from the cached one, so every field must be optional with a fallback.
- Server status/tiles: `serverpinger.mcstats.com` plus ServerMappings logos/backgrounds fills the `servers.status` and `servers.tiles` gaps in 85.
- Profile parity: read `profiles.db` read-only into our profile view - `gpu_preference`, `process_priority`, `quick_play`, `pinned_content`, `auto_update_content`, `play_seconds`, `launch_count`, `last_played_at`. Show playtime/launch count on profile cards (Lunar shipped exactly that in launcher 3.8.7/3.8.8).
- Verification manifests: format is simple enough to reuse if we ever verify the game tree ourselves - `keyDigest` per group plus `[path, "size:mtime:ctime:hash"]`. Do not trust the numbers as a source of truth; they are a cache.
- UI inventory: font roles are clear (DMSans for chrome, Minecraft TTF for in-game-like labels, Panton for caps headings). Our GDI renderer can only use installed fonts, so treat this as a design reference, not an asset to copy.

## 4. Ranked top-5

| # | Item | Why | Effort |
|---|---|---|---|
| 1 | Shape-tolerant metadata client with `installation_id`/`os` and refresh-interval TTLs | Every other launcher feature reads from it; live contract already proved different from cache | S |
| 2 | Family/subversion/module version picker (`26` -> `26.3` -> `fabric`; `1.8` -> `1.8.9` -> `lunar`/`forge`) | Replaces flat version list; exposes OptiFine vs Forge choice for 1.8.9 | M |
| 3 | Home layout schema: alert stack, video promotion, news shelf, socials, ads | `home.news_ads` and `shell.theming` are `missing` in 85; data shapes are now known | M |
| 4 | Server status + ServerMappings tiles | `servers.status` `missing`, `servers.tiles` `partial` in 85; endpoint and ping host documented | M |
| 5 | Profile store parity from `profiles.db` (read-only) + playtime stats | 46 lists "Profile store parity" as partial; column set and row semantics confirmed | M-L |

Not recommended now: launcher UI font/asset cloning (assets are Lunar's; GDI cannot use them anyway), and `mod_placement` support (table no longer exists in the current DB).

## 5. Summary

1. Lunar launcher is `3.8.9-ow`; public changelog shows v3.8.8 (2026-12-14); Homebrew pins 3.8.9.
2. Live version metadata is a bare object; cached metadata is wrapped - parsers must accept both.
3. `/metadata/misc` needs `installation_id`; `/metadata/layout` needs `os` + `installation_id`.
4. Version model is 10 families / 37 subversions; `26` family has 8 subs and defaults to `26.3`.
5. 1.8.9 ships modules `lunar` (OptiFine, default) and `forge`, both on `ichor`.
6. `misc`: 32 languages, 6 modpacks, contentGate 100k downloads / 14 days, 13 GPU-fix versions.
7. `layout` live keys now include `alerts`, `videoPromotion`, `topbarSocials`, `shelfServers`; cached had `servers` and `theme`.
8. `profiles.db`: 6 tables, 12 migrations, 2 profiles; `mod_placement` is gone (43 stale).
9. `launch-verify`: per-group `keyDigest` + `[path, "size:mtime:ctime:hash"]`; jre is Zulu 17.0.21.1 (321 entries).
10. UI inventory: 37 fonts, 26 images, 76 JS files (9.16 MB); next best launcher work is metadata/version/home/server/profile parity, not asset cloning.
