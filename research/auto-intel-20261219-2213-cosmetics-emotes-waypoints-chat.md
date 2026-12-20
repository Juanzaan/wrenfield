# auto-intel 2026-12-19 22:13 - cosmetics, emotes, waypoints, chat data

Permanent intel sweep for Lunar One. Topic chosen as the least-covered bucket: no earlier `auto-intel-*` file exists for cosmetics/emotes/waypoints/chat (`research/` listing checked first, 2026-12-19). `docs/SWARM-STOP` absent, so the pass ran. Read-only outside this file: no `crates/`, `java/`, `assets/` or existing `research/*.md` was touched. Scratch and downloads went to `%TEMP%\swarm\auto`. No downloaded binary was executed.

Tags: `[WEB]` fetched over HTTP this pass, `[LOCAL]` read from this machine or this repo, `[INFERRED]` deduction from cited facts, `no-data` searched and found nothing public.

Sources touched this pass:

- `[WEB]` `https://textures.lunarclientcdn.com/index/8a23771c424b9d0ada1e6ba339d70dec72e75fd7` and `.../index/fd50b83af05c7cb6fc8cc886fed06f5e1ee16b1f` - the two public CDN root indexes, downloaded as text.
- `[WEB]` `https://textures.lunarclientcdn.com/file/<sha1>` for `cosmetics.json`, `emotes.json`, `sprays.json`, `badges.json` (sha1s below; all re-hashed locally after download).
- `[WEB]` `https://www.lunarclient.com/changelog` - game `v2.23.42-2651` (published 12/18/2026), launcher `v3.8.9` (12/17/2026), plus the Dec 14-18 entries quoted below.
- `[WEB]` `https://lunarclient.dev/apollo/developers/modules/waypoint`, `https://lunarclient.dev/apollo/developers/private-modules/cosmetic`, `https://buf.build/lunarclient/apollo/docs/main`.
- `[WEB]` `https://github.com/ddevlan/lunar-client-packets`, `https://gist.github.com/Beaness/1e85d34abdee51d0ceef7baf0a480c84`, `https://github.com/LunarClient/Apollo/releases/tag/v1.2.7`.
- `[WEB]` Lunar recaps: `.../news/lunar-client-monthly-recap-november-2026`, `.../news/lunar-client-monthly-recap-july-2026` (page titled June 2026), `.../news/lunar-client-monthly-recap-june-2026`, `.../news/lunar-client-monthly-recap-january-2026`.
- `[LOCAL]` this repo: `crates/ojbs-cosmetics/src/{catalog.rs,emotes.rs}`, `crates/ojbs-core/src/{waypoint/store.rs,chat_patterns.rs}`, `assets/lunar-metadata/reversal-2.22.35/*`, the parity matrices and gap register.
- `[LOCAL]` installed Lunar data: `%USERPROFILE%\.lunarclient\settings\game\waypoints.json`, `%USERPROFILE%\.lunarclient\offline\multiver\{waypoint-patterns,user-message-patterns,kill-sound-chat-patterns}.json`.

---

## 0. Numbers at a glance

| Quantity | Value | Evidence |
|---|---:|---|
| CDN root index lines | 12,321 + 463 | `[WEB]` two root indexes |
| Unique CDN paths after de-dup | **12,322** (462 of the 463 second-index paths duplicate the first) | `[WEB]` index parse |
| `assets/lunar/cosmetics.json` | 3,367,634 B, sha1 `ff9cfb73715e4a9f624616b4fb5224aeac4925ea`, **5,494 entries**, mtime 2026-08-24 | `[WEB]` |
| Cosmetic asset paths on CDN | **11,862** - models 7,044, cloaks 4,357, wings 453, `indexes` 4, plus `index`, `compat.json`, `functions.molang`, `constants.molang` | `[WEB]` unique paths |
| `assets/lunar/emotes/emotes.json` | 33,255 B, sha1 `0cf2a6363f01b99c0394dda7b1046296b6e39f5a`, **182 emotes**, 12 props, 9 actions, 54 mesh-table entries, mtime 2026-07-22 | `[WEB]` |
| Emote icons on CDN | **172 unique icon ids** (all referenced by `emotes.json`; 10 emotes have no icon) | `[WEB]` |
| Emote model files | **33** - 9 action `.bobj`, 14 prop `.bobj`, 10 entity model/json | `[WEB]` |
| Emote texture files | **44** | `[WEB]` |
| `assets/lunar/sprays.json` | 1,903 B, sha1 `09586ddb5b28c768f21406a280787642ea333249`, **5 entries** | `[WEB]` |
| `assets/lunar/badges.json` | 9,068 B, sha1 `72bbe8531e8def1bba1b27b687fcbb09ba5b85df`, **42 entries** | `[WEB]` |
| Badge asset paths | **44** (42 webp + `trophy.gif` + one `.mcmeta`) | `[WEB]` |
| Local Lunar waypoint store | `version: 44`, `coreVersion: 4`, 1 group, 1 world | `[LOCAL]` `%USERPROFILE%\.lunarclient\settings\game\waypoints.json` |
| Local vendored metadata snapshot | cosmetics **5,582**, emotes 182, badges 42, sprays 5 | `[LOCAL]` `assets/lunar-metadata/reversal-2.22.35/` |
| Local multiver chat data | waypoint patterns **2** (191 B), user-message patterns **6** (709 B), kill-sound filters **2** / patterns **5** (963 B) | `[LOCAL]` `%USERPROFILE%\.lunarclient\offline\multiver\` |
| Emoji data (prior local pass) | 1,912 shortcodes, 8 bitmap sheets, glyph height 8 / ascent 7, `unicodeAll` 1,377 | `[LOCAL]` `research/92-intel-cosmetics-chat.md` §0 |

The four metadata sha1s are byte-identical to the ones already recorded in `research/92-intel-cosmetics-chat.md` §0/§1.1. No new metadata revision landed since that sweep; the fresh value of this pass is the asset-level inventory, the per-field analysis, and the matrix comparison below.

---

## 1. Cosmetic catalogue - exact schema and distribution

`[WEB]` `cosmetics.json` is a JSON array of 5,494 objects. Every entry carries exactly these keys:

```
id, name, resource, category, indexType, morph, morphDuration,
geckolibCosmetic, special, animated, hideOnProfileExternal,
colors, tags, releasedAt, scalable
```

Sample entry (first row):

```json
{"id":9605,"name":"Anime Beach","resource":"lunar:cosmetics/cloaks/anime_beach.webp",
 "category":"cloak","indexType":"NONE","morph":"","morphDuration":null,
 "geckolibCosmetic":false,"special":false,"animated":false,
 "hideOnProfileExternal":false,"colors":["BLUE","YELLOW"],"tags":["AESTHETIC","SUMMER"],
 "releasedAt":"2026-08-24T19:27:50.000Z","scalable":false}
```

Category distribution `[WEB]` (sums to 5,494):

| category | n | category | n | category | n |
|---|---:|---|---:|---|---:|
| cloak | 2,623 | hat | 480 | bandanna | 448 |
| pet | 440 | dragon_wings | 412 | mask | 255 |
| suits | 204 | backpack | 157 | bodywear | 101 |
| shoes | 91 | auras | 66 | neckwear | 61 |
| shields | 43 | belts | 39 | glasses | 39 |
| companion | 19 | wristwear | 10 | shovel | 3 |
| sword | 2 | hand | 1 | | |

Other field facts `[WEB]`:

- `animated: true` - **3,372** entries (61%); `geckolibCosmetic: true` - **1,292** (24%); `special: true` - **302**; `scalable: true` - **34**; `hideOnProfileExternal: true` - **20**; non-empty `morph` - **5**.
- `indexType` is `NONE` for **4,121** entries. The rest are per-model keys, e.g. `bandanna` 407, `mask` 224, `bowtie` 49, `tie` 46, `facebandanna` 41, `lunar_bucket_hat_v2` 31, `halloween_mask` 31, `buckethat` 29. `[INFERRED]` it names the anchor/model variant, not a category.
- 44 distinct `tags` values and 14 distinct `colors` values across the catalogue.
- `releasedAt` spans 2020-09-12T16:44:27Z to 2026-08-24T16:27:50Z; the max matches the file mtime, so the CDN snapshot is internally consistent.

Our side `[LOCAL]`: `CatalogRow` in `crates/ojbs-cosmetics/src/catalog.rs:151-158` holds only `id, name, category, slots, resource_kind, asset_ok`. `CatalogQuery` (`:115-126`) filters on category, geckolib, name and asset presence but not tags/colors/animated/special/releasedAt/scalable.

Count discrepancy worth pinning `[LOCAL]`:

| source | entries |
|---|---:|
| current CDN `cosmetics.json` | 5,494 |
| local `assets/lunar-metadata/reversal-2.22.35/cosmetics.json` | 5,582 |
| `research/84-superiority-register.md:49` (via research 08) | 5,866 |

`[INFERRED]` these are three different snapshots, not a parser bug. The local file is 3,549,942 B and the CDN file 3,367,634 B. Recommendation: pin one snapshot by sha1 and state it in the catalogue header instead of quoting a bare count.

---

## 2. Emotes - metadata, ids and assets

`[WEB]` `emotes.json` is an object with four keys: `props` (array of 12 paths), `actions` (array of 9 paths), `meshes` (object, 54 entries), `emotes` (array, 182 entries).

`props` references only `props-2.bobj` through `props-13.bobj`; the CDN also carries `props.bobj` (832,151 B) and `props_simple.bobj` (474,617 B) that the array does not reference `[WEB, INFERRED]`. `actions` is `actions.bobj` plus `actions-1..8.bobj`.

Per-emote keys, union across all 182: `id, name, duration, looping, author, meshes, morph, particleEffect, renderCloak, stopOnMove`. Counts `[WEB]`:

| field | entries with it |
|---|---:|
| `meshes` | 39 |
| `morph` | 40 |
| `stopOnMove` | 24 |
| `looping: true` | 88 |
| `particleEffect` | 1 (`id 68 make_it_rain`) |
| `renderCloak` | 0 |

- `id` is sparse: min 7, max 640, only 182 entries. `duration` ranges 11..1195; the unit is not documented in the JSON `[INFERRED: do not assume seconds]`.
- Authors are `Acacia`, `LostHer`, `McHorse`.
- 172 of 182 emotes have an icon on the CDN; the 10 without are ids `441, 442, 475, 508, 541, 574, 575, 607, 608, 640` `[WEB]`.
- Mesh-table entries look like `"broom": {"visible": false, "normals": true, "texture": "lunar:emotes/textures/broom.webp"}`; some carry `modern_texture` or `animated_texture: true` (e.g. `mm_fire_breath`) `[WEB]`.

Our side `[LOCAL]`: `EmoteSpec` (`crates/ojbs-cosmetics/src/emotes.rs:63-69`) keeps only `id, name, duration, looping, author`. The catalogue-level `EmoteCatalog` (`:83-87`) does keep `props`, `actions` and a `meshes` map, but the per-emote `meshes/morph/particleEffect/renderCloak/stopOnMove` fields are dropped. `MeshSpec` (`:74-78`) keeps `visible/normals/texture` but not `modern_texture` or `animated_texture`.

`[WEB]` Apollo's private cosmetic module exposes emote variants through `Emote.metadata(int)`: coin flip `1=heads, 2=tails`, rock-paper-scissors `1=rock, 2=paper, 3=scissors`; metadata defaults to 0 and is ignored when unsupported. Our legacy `emote_broadcast` payload is a 21-byte `id + UUID + i32` with the emote id at 17..20 (`research/46-lunar-gap-register.md:374`), so metadata needs a new field or a separate channel.

Gap register `[LOCAL]`: `research/46` rows 116-127 (wheel wired to playback, playback animator, Bezier sampling, per-channel tracks, skeleton/vw weights, full metadata, clip index, pose+prop, render hook, badges, sync, legacy codec). Matrix `84:50` still says "no playback or render hook".

---

## 3. Waypoints - store, patterns and Apollo text style

`[LOCAL]` the installed store is still `version: 44`, `coreVersion: 4` with 1 group and 1 world. Our `LunarWaypointStore` uses the same constants (`crates/ojbs-core/src/waypoint/store.rs:7` documents the envelope, `:40` imports `CORE_VERSION/FORMAT_VERSION`, `:185-186` default to them), so the on-disk format is aligned.

`[LOCAL]` current `waypoint-patterns.json` on this machine is only 191 B and contains two patterns:

```json
"coordinates": "(?:X: ?)?(?<x>(?:-|)[0-9.]+),? (?:Y: ?)?(?<y>(?:-|)[0-9.]+),? (?:Z: ?)?(?<z>(?:-|)[0-9.]+)",
"hcf": "\\[(?<x>(?:-|)[0-9.]*), (?<y>(?:-|)[0-9.]*), (?<z>(?:-|)[0-9.]*)]"
```

Both use named groups and allow a leading `-` and decimals. `[LOCAL]` `crates/ojbs-core/src/chat_patterns.rs:133-137` models `regex, kind, group_coords, group_label` - it has coordinate and label groups but no general named-group map, so username/contents groups from message patterns cannot be consumed yet.

`[WEB]` Apollo waypoint module (public docs, checked this pass) exposes per-message overrides beyond what our `RenderConfig` mirrors: `showBeam`, `highlightBlock`, `highlightBlockLineWidth` (accepted 1.5-7.5, 0 falls back to the player's own setting), `preventRemoval`, `hidden`, plus a `WaypointTextStyle` with `showText`, `onlyShowTextWhenLookingNear`, `showIcons`, `textIconScale` (0.1-3.0) and `labelScale` (0.1-2.0). Module options `SERVER_HANDLES_WAYPOINTS` (default false) and `DEFAULT_WAYPOINTS` (list). The JSON envelope is `@type: type.googleapis.com/lunarclient.apollo.waypoint.v1.DisplayWaypointMessage` with `name`, `location{world,x,y,z}`, `color{color}`, `prevent_removal`, `hidden`, optional `style`.

`[WEB]` legacy plugin-channel shapes (ddevlan README, packet ids):

```
23 - LCPacketWaypointAdd(String name, UUID world, int color, int x, int y, int z, boolean forced, boolean visible)
24 - LCPacketWaypointRemove(String name, UUID world)
26 - LCPacketEmoteBroadcast(UUID uuid, int emoteId)
```

The Beaness gist agrees on `waypoint_add` field order (name, world, color, x, y, z, forced, visible) but gives `waypoint_remove.world` the type `"name"`; `[INFERRED]` that is a gist typo for `string`, since the Java packet takes a UUID.

`[WEB]` changelog, waypoint-relevant recent behaviour:
- Dec 16 2026: fixed waypoints not being added from some server chat messages on 1.21.9+.
- Dec 16 2026: fixed SkyBlock Temporary Chat Waypoints not appearing for all waypoint messages.
- Dec 14 2026: fixed an error when opening Add Waypoint while still loading into a world.

`[INFERRED]` for us: guard the Add Waypoint screen on a loaded world, and keep coordinate parsing tolerant (decimals, negatives, optional labels) because server chat formats vary.

Matrix `[LOCAL]`: `81:160` waypoints `ROW-ONLY` (18 options); `84:52` partial - "full model, groups, server-shared, Apollo, minimap, importers, manager UI" vs ours "chat add, store, beam/box/label render"; `84:184` gap 10 `P2`; `86:203` `PARTIAL`; `46:219` waypoint manager screen missing.

---

## 4. Chat - data surfaces and what Lunar ships

`[WEB]` Lunar Chat Mod features visible in recaps and the changelog:

- **Emoji picker** with search, favorites and most-used, opened from either end of the chat input (`monthly-recap-november-2026`).
- **Chat emojis**: Unicode emoji rendered Twemoji-style by default, with a vanilla pixel-style option (`monthly-recap-july-2026`, page titled June 2026).
- **Chat heads**: a small player-head render next to each message (`same recap`).
- **Chat peek**: hold a keybind to preview the full chat box without pausing or opening chat (`same recap`).
- Chat tabs, popup and filters remain in the parity matrices as Lunar surfaces (`research/82:84`, `research/84:47`).

`[LOCAL]` chat pattern data on this machine:

- `user-message-patterns.json` (709 B) has six named regexes: `vanilla`, `vanillaWhisper`, `hypixel`, `hypixelWhisper`, `hypixelSkyBlock`, `hypixelPit`. They expose named groups `username`, `contents`, plus `tag/lvl/rank/guildRank/direction/emblem`.
- `kill-sound-chat-patterns.json` (963 B) has 2 filters and 5 patterns: `MINECRAFT_DEFAULTS` (4 patterns, type `ALL`) and `HYPIXEL_GAMEMODES` (1 pattern, type `HYPIXEL`, game types BEDWARS/SKYWARS/DUELS). Both use `<target>`/`<username>` placeholders.
- Prior local pass (`research/92` §0): 1,912 emoji shortcodes, 8 emoji sheets, glyph height 8, ascent 7, `unicodeAll`/`unicodeModern` 1,377, `unicode` 56, `characters` 1,328.

`[WEB]` no emoji, chat or waypoint assets appear on the public CDN indexes - those live only in the client jar `[INFERRED from the negative index grep]`.

Matrix `[LOCAL]`: `81:72` chat `ROW-ONLY` (43 options); `82:84` CHAT element `PARTIAL` - Java overlay has shadow/unlimited/smooth/opacity/tabs/popups/emoji, Rust side `MISSING` for draw/options/anchor; `82:168` catalog row only; `82:389` D24 "editor chat box is inert"; `84:47` "no tab strip, popup or emoji provider"; `86:172` `PARTIAL`; gap `46:78` chat emoji provider + shortcode map missing (`M`).

---

## 5. Parity matrix comparison

| Area | Matrix / register evidence | Current status there | Fresh evidence this pass | Delta to act on |
|---|---|---|---|---|
| Chat | `81:72`, `82:84`, `82:168`, `84:47`, `86:172`, `46:78` | ROW-ONLY / PARTIAL; no emoji, tabs or popup in Rust | Lunar ships picker, Twemoji/pixel toggle, heads, peek `[WEB]`; 1,912 shortcodes + 8 sheets exist in the jar `[LOCAL research/92]`; our `ChatPattern` has no named-group map `[LOCAL]` | Build the emoji provider first; then heads/peek; tabs last |
| Cosmetics | `84:49`, `86:279` (rank 1, `L`), `85:150` (launcher store dropped), `85:242` (rank 17 `P3`), `46:93-104` | Catalogue parser only; no preview/equip/outfits | 5,494 CDN entries, 15 fields; our `CatalogRow` exposes 7 `[LOCAL]`; 3,372 animated, 1,292 GeckoLib `[WEB]` | Enrich `CatalogRow`, then locker filters and outfits |
| Emotes | `84:50`, `86:280` (rank 2, `L`), `46:116-127`, `84:179` (gap 5 `P1`) | Parser/catalogue/wheel draw, no playback | 182 emotes with 10 optional fields; our `EmoteSpec` keeps 5 `[LOCAL]`; `emote_playback.rs` now exists but matrix says no playback `[LOCAL]` | Add missing metadata, wire wheel selection into playback |
| Waypoints | `81:160`, `84:52`, `84:184` (gap 10 `P2`), `86:203`, `46:219` | Chat add + store + render; no manager | Store v44/core 4 matches Lunar `[LOCAL]`; only 2 chat patterns locally `[LOCAL]`; Apollo text style has 8 override fields `[WEB]` | Manager UI, groups/importers, text-style overrides |
| Badges/sprays | `46:125` badge system `S`, `46:96` WebP reuse | Badges none; spray decode partial | 42 badge entries with `id,name,description,resource,releasedAt,animated`; 5 sprays with 13 fields `[WEB]` | Badge map + icon atlas; spray field coverage |

---

## 6. What to steal / implement next

- **Emote metadata completion.** Extend `EmoteSpec` with `meshes, morph, particleEffect, renderCloak, stopOnMove` and `MeshSpec` with `modern_texture, animated_texture`; keep ids sparse (`BTreeMap<i32, Emote>` not a `Vec` index) because ids run 7..640 for 182 entries.
- **Chat emoji provider.** Ship a shortcode table + 8-sheet atlas + a shortcode regex, with a Twemoji/pixel style switch. Then feed `username`/`contents` named groups into chat heads and tab filters.
- **Cosmetic row enrichment.** Add `tags, colors, releasedAt, animated, geckolib, special, scalable, morph, morphDuration, indexType` to `CatalogRow` and expose tag/color/animated filters; then outfits (Lunar "Fits", `[WEB] monthly-recap-january-2026`) as a `Vec<CosmeticId>` snapshot.
- **Waypoint manager + text style.** Build the grouped manager (server/world/group), importers and Apollo `style` overrides; keep `version 44/coreVersion 4` on save.
- **Badge surfaces.** Parse `badges.json` into `{id, name, description, resource, releasedAt, animated}`, resolve resources by name (not id), and draw in tab/nametag.
- **Snapshot pinning (cheap, do first).** Record the CDN sha1 next to every catalogue count so 5,494 / 5,582 / 5,866 stops being ambiguous.

Ranked top-5 with effort (scale from `research/85-launcher-parity-matrix.md:222`: **S** ~2 days, **M** 3-5 days, **L** 1-2 weeks):

| # | Item | Effort | Why | Where |
|---|---|---|---|---|
| 1 | Emote metadata + wheel activation -> playback | **M** | 10 optional fields exist, we keep 5; wheel already draws; highest feature payoff per line | `crates/ojbs-cosmetics/src/{emotes.rs,wheel.rs,emote_playback.rs}` |
| 2 | Chat emoji provider + heads + peek | **M** | Largest visible social gap; data already in the jar; matrices rank chat `L` but the provider slice is `M` | `ojbs-hud` chat overlay + `ojbs-core/chat_patterns.rs` |
| 3 | Cosmetic catalogue enrichment + locker filters | **M** | 15-field CDN row vs our 7-field row; filters and outfits sit on top | `ojbs-cosmetics/src/catalog.rs` + `OjbsScreen` cosmetics tab |
| 4 | Waypoint manager + Apollo text-style overrides | **M** | Store format is already correct; missing UI/manager is the whole gap | `ojbs-core/waypoint/*` + `OjbsScreen` |
| 5 | Badge map and icon atlas | **S** | 42 entries, one parser, one draw call; closes a named `S` row | `ojbs-cosmetics` + HUD tab |

---

## 7. Negative findings and uncertainties

- `no-data` for public documentation of the `duration` unit in `emotes.json`; do not treat 11..1195 as seconds.
- No public `[WEB]` asset for emoji sheets, chat fonts or waypoint UI art on the CDN indexes; only the jar carries them.
- `meshes` is an object (54 named meshes), not an array; tools that expect an array will silently read zero.
- `props.bobj` / `props_simple.bobj` exist on the CDN but are absent from the `props` array `[INFERRED: loaded separately]`.
- 10 of 182 emote ids have no icon; the wheel must fall back to a placeholder rather than index into the icon atlas by position.
- Badge ids do not match file names (e.g. id 289 -> `medal.webp`), so lookups must use the `resource` field.
- The Beaness gist's `waypoint_remove.world: "name"` conflicts with the ddevlan UUID signature; `[INFERRED]` gist typo.
- Local `waypoints.json` sample is tiny (1 group, 1 world), so it proves the envelope, not the full group shape.
- Our `emote_playback.rs` exists (34,659 B) while `research/84:50` says playback is missing; `[INFERRED]` the matrix predates the file or the file is not wired. Verify before claiming parity.

---

## 8. Ten-line summary

1. Topic: cosmetics/emotes/waypoints/chat; no SWARM-STOP; no prior auto-intel in this bucket.
2. CDN metadata unchanged: cosmetics sha1 `ff9cfb73...` 5,494 entries; emotes 182; sprays 5; badges 42.
3. Asset inventory is new: 11,862 cosmetic paths (7,044 models, 4,357 cloaks, 453 wings), 172 emote icons, 33 emote models, 44 textures.
4. Cosmetics schema has 15 fields; we expose 7 in `CatalogRow`; 3,372 animated and 1,292 GeckoLib entries.
5. Emote records carry up to 10 fields; we keep 5 in `EmoteSpec`; ids are sparse 7..640.
6. Waypoint store on disk is v44/core 4, matching our constants; local chat-coordinate patterns are just 2.
7. Chat is the biggest visible gap: Lunar now ships emoji picker, Twemoji/pixel styles, chat heads and peek.
8. Matrix deltas: `81`/`82` chat and waypoints ROW-ONLY/PARTIAL; `84` ranks cosmetics/emotes/chat as P1; `86` ranks cosmetics 1, emotes 2, chat 3, waypoints 7.
9. Top-5: emote metadata+playback (M), chat emoji/heads/peek (M), catalogue filters (M), waypoint manager+style (M), badges (S).
10. Pin one catalogue snapshot by sha1 first; three counts (5,494/5,582/5,866) are currently quoted without provenance.
