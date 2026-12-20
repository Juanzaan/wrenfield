# 138 - Community and unofficial sources for Lunar Client material

Tags: `[WEB]` found on the web, `[LOCAL]` artifact saved in scratch, `[INFERRED]` my own judgement (trust, date, relation).
Scratch: `%TEMP%\swarm\unofficial\` (`C:\Users\jpzan\AppData\Local\Temp\swarm\unofficial`).
Nothing in `crates/`, `java/` or an existing `research/*.md` was touched. Only this file was created.

## Why this file

The existing corpus already covers Lunar's own artifacts, GitHub ecosystems and mappings. This pass looks for
Lunar material on **non-GitHub** surfaces: X/Twitter, Telegram, Reddit, Discord invites, 4chan archives, paste
sites, gists, rentry, forums (Hypixel, SpigotMC, UnknownCheats, MinecraftForum), YouTube descriptions and
reupload sites. The bar is the same as everywhere else: evidence or it did not happen.

Headline result: the best new material is on **personal blogs and paste/gist hosting**, not social media.
Three sources are genuinely additive:

- `bikini.github.io` launcher security writeup - launcher `app.asar` layout, game IPC on port 28190, `settings.json` keys, Ultralight/WebOSR facts.
- `julie.moe` (uku3lig) - Lunar's jar layout in `.lunarclient/offline/multiver`, ProGuard-only obfuscation, Ichor, mixin handling.
- `jsthope.xyz` xray writeup - proof that Lunar 1.8.9 carries `handler$zgg000$lunar$...` mixin methods, plus a working JVMTI redefine/DefineClass recipe.

Telegram, Reddit, YouTube and 4chan produced almost nothing technical. 4chan archives produced **nothing at all**
for Lunar Client. The Telegram/YouTube/MediaFire "cracked" material is the usual malware bait and is listed as such.

---

## Ranked table - 15 best sources

Ranked by (a) how much it adds to what we lack, (b) how verifiably Lunar it is, (c) trust.
"Verifiable" means the page itself contains Lunar names, class names, proto names or Lunar-owned URLs.

| # | Source | Type / date | What it adds | Verifiably Lunar | Trust |
|---|--------|-------------|--------------|------------------|-------|
| 1 | https://bikini.github.io/blog/2026-05-02-lunar-client | personal blog, security research, 2026-05-02 | Launcher `app.asar` internals: deeplink router, `SetSettingRoute`, `settings.json` keys (`pre-launch-command`, `jvm-args`, `game-directory`), GameIPC WebSocket `127.0.0.1:28190`, `lc-handshake` protobuf (`launchId`,`processId`,`installationId`), 236 IPC channels, `window.lunar` preload surface, Ultralight 1.4.0/WebOSR, `.lcpack` extraction, textures JIT layout (`jit/assets/lunar-jit/cosmetics/cloaks`) | Yes - `lunarclient://`, `.lunarclient\...`, `com.moonsworth`, port 28190 | High. Detailed, versioned (`v3.6.7-ow` build 10034), PoCs described. One author's engagement; treat single-source claims as claims |
| 2 | https://julie.moe/posts/2024-08-20-lunar-compat (mirror https://uku3lig.net/posts/2024-08-20-lunar-compat/) | personal blog, 2024-08-20 | Jar layout in `.lunarclient/offline/multiver` (`lunar.jar`, `common`, `modern`, `genesis`); Lunar is **ProGuard-obfuscated only**; Minecraft classes already carry Mojang names; versioned names like `renderNameTag$v1_20_5`; Ichor mixin logs; names re-randomised per update | Yes - `com.moonsworth.lunar`, Ichor mixin warnings | High. Practitioner writeup with reproductions |
| 3 | https://jsthope.xyz/posts/xray/writeup | personal blog, 2025-12-04 | Lunar 1.8.9 `Block` class is MCP-named and carries Lunar mixin handlers `handler$zgg000$lunar$xrayDontRenderBlockSides`, `handler$zgg000$lunar$setXrayLightLevel`; JVMTI `RedefineClasses` + `DefineClass` into Lunar's loader; `glOrtho` detour for render-thread chunk reload | Yes - Lunar 1.8.9, `$lunar$` handler names | High. Code and method dumps shown; credits an UnknownCheats JNI thread |
| 4 | https://gist.github.com/Beaness/1e85d34abdee51d0ceef7baf0a480c84 (`lunar.js`, 2021-07-10) | gist, 2021-07-10 `[LOCAL]` | Legacy Lunar plugin-message protodef scheme: message id map (`cooldown` 3, `hologram` 4/5/6, `nametags_override` 7, `nametags_update` 8, `notification` 9, `server_rule` 10, `staff_mods` 12, `teammates` 13, `title` 14, `update_world` 15, `voice*` 16-19, `world_border*` 20/21/22/29/30, `waypoint_add/remove` 23/24, `ghost` 25, `emote_broadcast` 26, `boss_bar` 28, `mod_settings` 31) plus per-message field layouts | Yes - names match Apollo module names | Medium-high. Anonymous gist, but the content is structural and checkable against Apollo docs. Saved: 21,267 bytes, sha256 `dc43cf66b4b13ecd851d2ef4a221990baf02ab7930a244f9a6e27e29c0e947c2` |
| 5 | https://pastes.io/mjemxaqily (raw https://pastes.io/raw/mjemxaqily) | paste site, log from 2022-05-29 `[LOCAL]` | A full 2022 launcher log: launcher metadata JSON (versions, modules, server list, blog posts, theme), launch response with `offline.lunarclientcdn.com` artifact URLs + sha1s, `mainClass com.moonsworth.lunar.patcher.LunarMain`, textures index hash and cosmetics indexes (`hats.json`, `bodywear.json`, `geckolib_definition.schema.json`), JRE/Javaw CDN hashes | Yes - `lunarclientcdn.com` URLs, `com.moonsworth.lunar.*` | Medium. Third-party paste; content is authentic-looking launcher output. Contains another person's launcher ID and Windows username - do not republish. Saved: 609,203 bytes, sha256 `90842118bcbcbd2e4c07ef9a6eae65a5f0fe8178d1e39406671076b42dc25b8f` |
| 6 | https://gist.github.com/AnotherPillow/85964e2a5e58aeed434cde5656c951cb | gist, n.d. (launcher 2.15.1 / JRE 17.0.3 => 2022) `[LOCAL]` | Full 1.8.9 launch command line: classpath order `genesis, optifine, common, v1_8, lunar-lang, lunar-emote, lunar.jar`; main class `com.moonsworth.lunar.genesis.Genesis`; `--ichorClassPath`, `--ichorExternalFiles OptiFine_v1_8.jar`, `--webosrDir`, `--hwid`, `--installationId`, `-XX:+DisableAttachMechanism`; DevTools breakpoint trick on `renderer.js` lines 11541/11550 to spawn a second instance | Yes - `com.moonsworth.lunar.genesis.Genesis`, lunar jars | Medium-high for launch shape, medium for the hack. Values are from someone else's machine. Saved: 2,539 bytes, sha256 `d02fa103ca7f97c9568d938ac990076afa875db004332e0cdda0a591bd7af6ac` |
| 7 | https://lunarclient.dev (official docs; non-GitHub pages: `/client-brand`, `/http-api/users/get-user-appearance`, `/apollo/developers/private-modules/cosmetic`, `/apollo/internals/protocol-buffers`, `/server-mappings/using-servermappings`, Deep Links) | official documentation site | Client brand format (`lunarclient:<VERSION>` single string since 2025-12-01, previously comma list with `fabric`); `GET https://api.lunarclientprod.com/v1/user/{uuid}/appearance`; private cosmetic module message names (`EquipNpcCosmeticsMessage`, `StartNpcEmoteMessage`, `DisplaySprayMessage`, ...), cosmetic id examples; `apollo-protos` on Maven + `.proto` on Buf Schema Registry (`buf.build/lunarclient/apollo`); `servermappings.lunarclientcdn.com` JSON dump; `lunarclient://play` deeplink | Yes - Lunar's own site | High for documented surface. "Private module" means the client-side detail is still gated |
| 8 | https://www.spigotmc.org/resources/api-apollo.116331/ | forum resource, Apollo 1.3.0 (2026-11-17) | The complete Apollo module list with descriptions, `/apollo`, `/lunarclient` commands, `config.yml` + `mods.yml`, and a long `mods.yml` example (zoom, chat, nametag, bossbar, freelook, lighting, damage-tint keys) | Yes - "Lunar Client's Official Server-Sided API" | High. Vendor-published forum page |
| 9 | https://unknowncheats.me/forum/minecraft/485794-lunar-client-reversal-jni-issues.html and siblings | forum threads, various dates | 485794 Lunar Reversal/JNI; 509234 Auto-mapping on Lunar Client; 586022 Fusion 1.8.9 ghost internal (source released); 412308 AlphaAntiLeak usermode bypass; 728218 simple DLL xray via class patching; 766159 Lunar Client Unlocker; 738128 "lunar client mapping" (posted in the Half-Life section, likely mis-filed) | Yes by thread title and code snippets | Medium. Bot-check blocks reading full threads from here; content only seen via search snippets. Treat as leads, not evidence |
| 10 | https://modrinth.com/plugin/lunar-client-apollo + https://modrinth.com/plugin/sklunar + https://modrinth.com/plugin/teamshow + https://modrinth.com/project/PvR9x4pq (Armstrong) | plugin hosting, 2024-2026 | Official Apollo mirror (18.8K downloads, MIT, updated 4 weeks ago) plus independently written Apollo consumers: SkLunar (script module access), Teamshow (team locations), Armstrong (migrated from Bukkit API to Apollo) | Yes - all explicitly target Lunar Apollo | Medium-high. Modrinth is a known host; third-party plugins are third-party code |
| 11 | https://gist.github.com/4qeu/a6848f7b4e41adc47dd7b265f761f511 | gist, 2026-11-12 | A 10,837-line `Game` reflection class from the "Insist 3.0" cheat: resolves Minecraft members by Mojang, Yarn **and Fabric intermediary** names "as used by Lunar Client", finds the game class loader from the render-thread stack, works inside Lunar | Yes - says Lunar Client explicitly, intermediary names, loader probes | Medium. Cheat source; technique is sound and readable. Read for the loader/reflection pattern, not for Lunar internals |
| 12 | https://lunarclientarchive.vercel.app | reupload site (also GitHub `leeteral/LunarClientArchive`) | Archived Lunar launcher installers from 2.0.2 to 3.4.9, with the note that old versions auto-update unless `launcherupdates.lunarclientcdn.com` is blocked in hosts | Likely - Lunar launcher versions, "Not affiliated with Moonsworth" | Medium. Useful index of launcher versions for asar extraction; the downloads are executables, so treat as untrusted binaries and verify hashes before running |
| 13 | https://aur.archlinux.org/packages/lunar-client (PKGBUILD `lunar-client`, pkgver 3.7.17) | package repo, 2026-08 | Linux packaging of the Lunar launcher; PKGBUILD names the upstream source and install layout | Yes - `pkgdesc='PvP modpack for all modern versions of Minecraft'`, `_pkgname=lunarclient` | Medium-high. Distro packaging, but the page refused to serve me (Anubis bot check) - only search snippets were readable |
| 14 | Discord invite `discord.gg/wbQv3sRenF` (Lunar Mapping Project, from their README) and `discord.gg/lunarclient` (official) | Discord invites, n.d. | LMP is the community mappings hub (release notes say mappings for `93d4dd4/master`, dirty 1.8.9 `a397868`, Genesis 2.22.25-2632); official server announces Apollo/dev content | Yes - LMP mappings target Lunar; official invite is Lunar's | Medium for LMP, high for official. Discord content is not indexable or archivable here; invite pages could not be read |
| 15 | https://t.me/LunarClient (preview `https://t.me/s/lunarclient`) | Telegram channel, 2020-2024 | Official Lunar announcements only: 1.7.10/1.8.9 beta and release, Halloween/comic/Kanji cosmetics, Vault Sales, 100k concurrent players. No code, mappings or protocol | Yes - "Official Telegram channel for Lunar Client" | High as a channel, low as a source: marketing only |

### Near misses (worth knowing, not in the top 15)

- https://hypixel.net/threads/guide-how-to-install-modify-lunar-client-mod-profiles-works-with-new-update.3480413 - Hypixel forum, 2021. Names the real config layout: `.lunarclient/settings/game/Profile<digits>`, `accounts` JSON. Useful for config schema, but old.
- https://hypixel.net/threads/lunar-client-lite-a-lightweight-launcher-for-lunar-client.4459307 - Hypixel forum, 2021-08-09. Launcher in AutoHotkey plus JVM argument support; source is on GitHub.
- https://gist.github.com/Dyingcow/2589f9142926658455299e0e1d2e9a59 - launcher log showing `lunar` and `lunar-jit` resource packs; confirms the JIT asset packs are loaded as resource packs.
- https://www.reddit.com/r/minecraftlunarclient/comments/1kcq5lb/... and https://www.reddit.com/r/minecraftlunarclient/comments/1j6q1sa/... - game logs with classpath checksums and `[Bridge] Found webosr dir` lines; useful confirmation of runtime layout only.
- https://www.reddit.com/r/minecraftclients/... - several threads on injecting hack clients into Lunar (LiquidBounce Legacy, Meteor via Fabric, Drip Lite). Anecdotal.
- https://codeberg.org/pillow/privacy-tweaks - launcher patcher that removes telemetry, updates and ads. Non-GitHub host, relevant to launcher asar work. The page could not be fetched from here; only the search snippet.
- https://codeberg.org/mobjakdebug/celestial - "FOSS launcher for a browser based game" with `lunarclient` language tag; likely a Lunar launcher reimplementation. Unverified.
- https://codeberg.org/openclient/OpenLunar - "integration and release automation for authentic Lunar Client instances". Unverified.
- https://codeberg.org/SkidSolutions/OpenPrestige - injector that lists Lunar support in its changelog.
- https://www.youtube.com/watch?v=IKfwvEVY4Rk (and similar "Lunar Profile Release" videos) - descriptions link Lunar profile/settings ZIPs, usually MediaFire. Config dumps only, of unknown provenance.
- https://www.modrinth.com/project/8BkfSIZp (ClientBrand) - documents that Lunar's brand carries the build number, e.g. `lunarclient:8cccced/version/1.21.6`.
- https://pastebin.com/36p0v2ym and https://pastebin.com/svnvjv7N - crash logs; show `Client brand changed to 'lunarclient:192adba'` and `lunarclient:2fad...`. Build hash in the brand is a useful detection string.
- https://rentry.co/wrw6a - a Discord server ID list that includes "Lunar Client | 555932873798975568". Handy if we ever need the server ID.
- https://brand.lunarclient.com/assets/brand/LC-Brand-Guidelines-V1.pdf - official brand guidelines, useful for UI parity.
- https://support.lunarclient.com/solutions/... - official KB pages naming `%USERPROFILE%\.lunarclient` paths.
- https://lunarclient.com/changelog and https://lunarclient.com/changelog/rss.xml - official changelog; current game version `v2.23.42-2651` (2026-12-18). Changelog is the authoritative version timeline.
- https://store.lunarclient.com - official cosmetics catalogue with 3D previews; the public shop is the cleanest list of cosmetic names/categories.
- https://github.com/leeteral/LunarClientArchive - GitHub but the data behind the Vercel site in row 12.

---

## Inventory by source type

### X / Twitter

- https://x.com/LunarClient - official account. Only marketing and Lunar for Roblox announcements found. `[WEB]` No technical threads, no mapping dumps. Low value.
- No third-party X posts with Lunar code or mappings surfaced. Dead end for this pass.

### Telegram

- https://t.me/LunarClient (1460 subscribers) - official, marketing only. Verified. `[WEB]`
- https://t.me/s/lunarnetwork - old Lunar Network server channel; cosmetics/sale announcements from 2020. Verified Lunar-adjacent. Low value.
- https://t.me/s/ProtocolCheatBreaker - CheatBreaker update posts mentioning "Lunar Client Support" for servers. Not Lunar's channel. Low value.
- https://t.me/earthsworth ("|ZH/EN|SFW| Lunar Client X", 779 members, site `lunarclient.top`) - **unrelated** to Minecraft Lunar Client: a browser-reverse/UI project with a joke "based in North Korea" line and "We have no official Discord servers". Treat as unrelated, do not trust. `[INFERRED]`
- https://t.me/+NmOsD_h7N7JjYWY9 and https://t.me/+Mu9RzzeOxKphMmE1 - "LUNAR CLIENT OFC" invite groups with a boilerplate "doesn't promote illegal activities" disclaimer. Not official. Suspicious.

### Reddit

- r/minecraftclients - injection into Lunar, hack-client compatibility, "is it ratted" threads. Anecdotal, but a good map of what the community actually does. `[WEB]`
- r/minecraftlunarclient - launch logs (classpath checksums, WebOSR dirs). Logs only.
- r/LunarClientHelp - support issues, `.lunarclient/offline` deletion advice.
- r/TLAUNCHER - "Lunar Client Cracked (Updated)" / "Lunar Patched" - cracked builds distributed by strangers. **Do not download.**
- r/Minecraft - MultiMC guide linking `https://www.mediafire.com/file/tyt26p0h2u0gom9/lunar_client.zip/file` - untrusted reupload.
- r/fabricmc - mods failing on Lunar; logs show `LC WebOSR` natives.
- r/ReverseEngineering, r/feedthebeast etc. - generic, no Lunar content.

### Discord invites / public docs

- https://discord.com/invite/lunarclient - official server, 1,161,083 members `[WEB]`. Public channel content is not archivable here; treat as a live reference only.
- `discord.gg/wbQv3sRenF` - Lunar Mapping Project. The mappings README points here for news and contributions. This is the most likely place to hear about newer mappings (2.23.x), but the invite page gives no public docs.
- Lunar Client Developers Discord - referenced by `lunarclient.dev` and the SpigotMC page; no invite slug captured.

### 4chan archives

- **Dead end.** desuarchive (`/g/`), archive.4plebs (`/g/`) and warosu searches returned nothing about Lunar Client - only the Sega CD "Lunar" games and unrelated threads. Two archive search endpoints could not be fetched at all (desuarchive, 4plebs).
- No Lunar Client jar, mapping or source thread was found archived on any imageboard.

### Pastebin / gist / rentry / hastebin

- Gists: Beaness protodef scheme (2021), AnotherPillow multi-instance recipe, 4qeu `Game` reflection class (2026), Dyingcow launcher log. `[WEB]`
- https://pastes.io/mjemxaqily - launcher log from 2022 (see table row 5). `[LOCAL]`
- https://pastebin.com/tugFTREK - Lunar waypoints JSON referenced from a Hypixel thread. Config data only.
- Pastebin crash logs - client brand strings only.
- Rentry: https://rentry.co/thenovsetup is an opinion/rant with zero technical content (dead end); https://rentry.co/skyblockres repeats the claim that Lunar collects a lot of personal data; https://rentry.co/wrw6a has the Lunar Discord server ID. No rentry with code, mappings or configs was found.
- Hastebin: no hits at all. Dead end.

### Forums

- Hypixel: mod-profile guide, Lunar Client Lite, reskin thread (contains a `rekonise.com` "cracked old lunar" link - suspicious), many crash threads with `vpatcher-prod.jar` stack traces.
- SpigotMC: Apollo resource page (row 8), AntiMiniMap, ClientDetectorPlus, Kothar, SG Reborn - all Apollo consumers.
- UnknownCheats: see row 9.
- MinecraftForum: crash threads with `com.moonsworth.lunar.ichor` and `lunarclient/ui` paths; 1.21.x logs.
- Manjaro forum: launch log with `--webosrDir`, `--ichorExternalFiles`, `lunar.jar` arguments.
- Pika Network thread: someone claiming false bans posted a screenshot of the lunar jar, no link.
- MPGH: only a passing "can this autoclicker be used with lunar client?" thread. No Lunar-specific thread found.

### YouTube descriptions with download links

- "Lunar Profile Release" style videos (e.g. `IKfwvEVY4Rk`, `OCk3GGI5kTU`, `ROWTLtDYzfA`, `hJ3qeR7ANc8`) - description links to profile/settings ZIPs on MediaFire. Configs only, unknown provenance. `[INFERRED]`
- "How to ADD PROFILE on Lunar Client 1.8.9" (`-4c5arcWWDc`) - MediaFire profile ZIP.
- "LUNAR CLIENT* Cosmetics Unlocker" (`w10yQmqLaxE`, 29K views) and "Lunar Client Cracker Working in 2026" (`skSe37F1NBw`) - **suspicious**: "join my Discord, plugin files". The usual rat-bait shape.
- Official trailer `EmcjUXCgiOQ` linked from the Lunar Telegram - marketing.

### Reupload sites

- https://lunarclientarchive.vercel.app - launcher installer archive (row 12). Best reupload source found.
- MediaFire links (`lunar_client.zip`, profile ZIPs, `Lunar Client Pack.mcpack`) - untrusted, no hashes published.
- https://minecraftsketchbros.eu/cracked-lunar-client and `/lunar-client-1-20/` - SEO crack-bait pages with MediaFire downloads. Suspicious.
- `rekonise.com/lunar-client-old-version-cracked-5pm0v` - shortener bait in a Hypixel thread. Suspicious.
- TikTok `Krypton Client 1.21.11 Cracked.jar` MediaFire link - different client, cracked, likely malware.
- https://github.com/... mirrors of jars (ClientPlayground/Lunar-Client release "Full jar with Lunar's obfuscated code", 2021-03-14) - GitHub, out of this lane, but note it exists.
- https://github.com/.../lunar-for-roblox-decompiled - Lunar's Roblox launcher, not the Minecraft client. Do not confuse.

---

## Downloaded into scratch

All small text only. No jars, no executables, no installers were downloaded.

| File | Origin | Size | sha256 |
|------|--------|------|--------|
| `beaness-lunar-protodef-2021-07-10.js` | https://gist.githubusercontent.com/Beaness/1e85d34abdee51d0ceef7baf0a480c84/raw/lunar.js | 21,267 B | `dc43cf66b4b13ecd851d2ef4a221990baf02ab7930a244f9a6e27e29c0e947c2` |
| `anotherpillow-multiple-lunars.gist.txt` | https://gist.githubusercontent.com/AnotherPillow/85964e2a5e58aeed434cde5656c951cb/raw | 2,539 B | `d02fa103ca7f97c9568d938ac990076afa875db004332e0cdda0a591bd7af6ac` |
| `pastesio-launcher-log-2022-05-29.txt` | https://pastes.io/raw/mjemxaqily | 609,203 B | `90842118bcbcbd2e4c07ef9a6eae65a5f0fe8178d1e39406671076b42dc25b8f` |

`[LOCAL]` Verified with `Get-FileHash -Algorithm SHA256` after download.

---

## Dead ends (recorded so they are not retried)

- **4chan archives** - nothing about Lunar Client on desuarchive, 4plebs or warosu; two search endpoints unfetchable.
- **Hastebin** - no Lunar dumps found.
- **Rentry** - no technical Lunar pages; `thenovsetup` is a client rant.
- **Greasyfork "Lunar Client" script** (https://greasyfork.org/en/scripts/491014-lunar-client/code) - it is a UI skin for the browser game `bloxd.io`, not Minecraft Lunar Client. Misleading name.
- **Twitter/X** - no technical posts found.
- **Telegram** - official channel is marketing only; other "Lunar" channels are unrelated or bait.
- **UnknownCheats / AUR / Codeberg / ithub** - pages exist but refused or failed to fetch (bot checks, Anubis, network). Content captured only from search snippets.
- **ithub mirror** (`https://ithub.global.ssl.fastly.net/LunarClient`, a read-only GitHub mirror on Fastly) - fetch failed. Search snippet says it hosts a Lunar Client fork of `ultralight-ux/WebCore`, which would matter for WebOSR, but this is unverified. `[INFERRED]`
- **MPGH** - no Lunar-specific thread.
- **Pastebin** - only crash logs and a waypoints JSON.

## Suspicious / do not touch

- Any "cracked Lunar", "Lunar Patched", "Lunar Unlocker" download from YouTube/TikTok/MediaFire/`rekonise`/`minecraftsketchbros.eu`/Telegram. These are the standard shape of Minecraft rat distribution. If a jar is ever needed for study, get it from Lunar's own CDN, not from a crack video.
- "LUNAR CLIENT OFC" Telegram invite groups - not Lunar, disclaimed as "doesn't promote illegal activities".
- `t.me/earthsworth` / `lunarclient.top` - unrelated browser project using the Lunar name.
- Telegram leak-channel adverts (`t.me/lunarcloudx`, `@LUNARACCESS`) - generic leak spam, unrelated.
- Old launcher installers from the archive: executables. If ever used, run only in a disposable VM and block `launcherupdates.lunarclientcdn.com` to stop the auto-update (per the archive's own note).

## Notes on privacy and handling

- The pastes.io log and the AnotherPillow gist contain other people's identifiers (launcher ID, Windows username, hwid/installationId placeholders). They stay in scratch and should not be copied into repo docs verbatim.
- Gists and pastes can be deleted at any time. Anything we decide to rely on should be re-derived from Lunar's own artifacts, with the paste cited only as a lead.
- Everything here is `[WEB]` evidence except the three `[LOCAL]` files. Nothing was executed.
