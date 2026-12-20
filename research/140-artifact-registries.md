# 140 - Artifact registries for Lunar/Apollo code

**Date:** 2026-12-19/20. **Scope:** public artifact registries only - Maven repositories, Modrinth/CurseForge/Hangar/SpigotMC distributions, BSR and JitPack. **Writes:** this file only. No `crates/`, `java/` or existing `research/*.md` was touched.
**Scratch:** `%TEMP%\swarm\sweep140\` (`C:\Users\jpzan\AppData\Local\Temp\swarm\sweep140`).
**Prior reading:** `research/54`, `88`, `89`, `92`, `105`, `138`, plus `03`, `09`, `18`, `63`, `93` for Maven/proto overlap.

Tags: **[WEB]** = fetched from the public URL/API in this sweep; **[LOCAL]** = saved in scratch and hashed; **[INFERRED]** = deduction from cited facts; **no-data** = searched, nothing found.

**Rules compliance:** only text/JSON/HTML/XML was downloaded. No jar, executable or game binary was fetched or executed. Jar *contents* are therefore not listed from jars; class inventories come from the public source trees at the matching tag, which are a superset of what the jars contain. Jar SHA-1 values were read from `.sha1` sidecar files (text) where the registry publishes them.

---

## 0. Headline

1. **Three hostnames serve the same Lunar Maven repository, byte for byte**: `repo.lunarclient.dev`, `repo.lunarclient.com`, and the Google Artifact Registry origin `us-central1-maven.pkg.dev/mw-lunarclient-maven-repo/public`. Every `maven-metadata.xml` I fetched from all three had identical SHA-256. `[WEB]` `[LOCAL]`
2. **Only 7 of the 11 coordinates documented on `lunarclient.dev/maven-repository` still resolve.** `apollo-api`, `apollo-common`, `apollo-protos`, `apollo-minestom`, `apollo-extra-adventure4`, `bukkitapi-nethandler` and the Lunar fork `org.cadixdev:mercury` are live. `BukkitImpl`, `bukkitapi`, `org.spongepowered:mixin`, `com.eliotlash:particleman` and `software.bernie.geckolib3:core` return 404 on every host. `[WEB]`
3. **Apollo's official Maven artifacts carry no license or dependency metadata of their own.** `apollo-api`, `apollo-common`, `apollo-minestom` POMs are empty shells; only `apollo-protos` names a dependency (`com.google.protobuf:protobuf-java:4.37.0`) and only `apollo-extra-adventure4` names its Adventure 4.24.0 set. License MIT comes from the GitHub repo, not the POM. `[WEB]`
4. **JitPack is a dead end for Apollo.** `jitpack.io/api/builds/com.github.LunarClient/Apollo` lists 44 versions, every one `"Error"` - no artifact was ever produced. `[WEB]`
5. **Maven Central hosts nothing from Moonsworth or Lunar.** `g:com.moonsworth` and `g:com.lunarclient` both return `numFound=0`; `repo1.maven.org/maven2/com/moonsworth/` and `/com/lunarclient/` are 404. Only upstream `org.cadixdev:mercury` exists there. `[WEB]`
6. **Modrinth's Maven repo is a usable mirror of Apollo and its consumers**: `maven.modrinth:ol8HLQDL` is Apollo (19 releases, 70 files), plus SkLunar, Teamshow, Armstrong, ApolloPlayerTransfer, Lunar Staff and Lunar Keystrokes under their project IDs. `[WEB]`
7. **Apollo's GitHub release line has 31 releases / 117 assets / 620.3 MiB / 27,995 downloads**, from `v1.0.0` (2023-10-14) to `v1.3.0` (2026-10-14). The largest asset, `apollo-bukkit-1.3.0.jar`, is 7,533,353 bytes. `[WEB]` `[LOCAL]`
8. **Distribution lag is real:** Apollo 1.3.0 was released on GitHub 2026-10-14, but Modrinth and SpigotMC only show it uploaded 2026-11-17. `[WEB]`

---

## 1. Registry inventory

| Registry | URL | Reachable | Auth | Lunar/Apollo content |
|---|---|---|---|---|
| Lunar Maven (`repo.lunarclient.dev`) | https://repo.lunarclient.dev | yes, but no directory index (group dirs 404; root redirects to the docs page) | none | 7 artifacts, 4 groups probed |
| Lunar Maven alias (`repo.lunarclient.com`) | https://repo.lunarclient.com | yes | none | identical metadata to `.dev` |
| Google Artifact Registry (origin) | https://us-central1-maven.pkg.dev/mw-lunarclient-maven-repo/public | yes for known paths; no public listing | none for reads | identical metadata; it is the `distributionManagement` target in Lunar POMs |
| Maven Central | https://repo1.maven.org/maven2 / https://search.maven.org | yes | none | **no** `com.moonsworth` or `com.lunarclient`; only upstream `org.cadixdev:mercury` |
| JitPack | https://jitpack.io | yes | none | Apollo builds all in `Error`; no artifacts |
| Modrinth | https://api.modrinth.com/v2 | yes | none | official Apollo mirror + Apollo consumers |
| Modrinth Maven | https://api.modrinth.com/maven | yes | none | `maven.modrinth:<project-id>` metadata for all checked projects |
| CurseForge | https://api.curseforge.com | **403 - API key required** | key | read via the public `api.curse.tools` proxy instead |
| CurseForge proxy | https://api.curse.tools/v1/cf | yes | none | Artemis, Lunar Armor Hud, HudBase, MAS Client, Doge Client |
| SpigotMC | https://www.spigotmc.org | page fetch works through the fetch tool; plain curl gets 403 | none | `[API] Apollo` resource + consumer plugins |
| Hangar (PaperMC) | https://hangar.papermc.io/api/v1 | yes | none | ToolKit (has `/lunar`), no Apollo-specific plugin found |
| Buf Schema Registry | https://buf.build/lunarclient/apollo | page is JS-only; no text | none | Apollo proto module (already covered by `research/63`) |
| GitHub Releases | https://api.github.com/repos/LunarClient/Apollo/releases | yes | none (rate-limited) | 31 releases, all platform jars |
| GitHub Packages | maven.pkg.github.com/LunarClient | not checked - needs credentials | token | unknown; no public path documented |

---

## 2. `repo.lunarclient.dev` - full sweep

### 2.1 How the artifact set was discovered

The repository has **no directory listing**: `/com/lunarclient/`, `/com/moonsworth/`, `/org/spongepowered/`, `/com/eliotlash/` and `/software/bernie/` all return `404 page not found` (19 B body). The root `/` redirects (`200`, 460,775 B HTML) to `https://lunarclient.dev/maven-repository?maven-redirect`. The candidate artifact list therefore came from the docs page plus the module names in the Apollo/Apollo-adjacent GitHub trees, and each coordinate was probed at `<group>/<artifact>/maven-metadata.xml`. `[WEB]`

Groups probed in full: `com.lunarclient`, `com.moonsworth`, `org.cadixdev`, `org.spongepowered`, `com.eliotlash`, `software.bernie`, plus `org.lunarclient`, `dev.lunarclient`.

### 2.2 Live artifacts

All values below are `[WEB]` from `maven-metadata.xml` and `[LOCAL]` in scratch. Metadata hashes are identical on `.dev`, `.com` and GAR.

| Coordinate | Versions | Release | Latest | `lastUpdated` (UTC) | POM deps | Jar SHA-1 (latest release) |
|---|---:|---|---|---|---|---|
| `com.lunarclient:apollo-api` | 16 | **1.3.0** | 1.3.1-SNAPSHOT | 2026-12-02 22:33:56 | none | `2ae847c2fae023fa2e6a5232d06a94a68937449d` |
| `com.lunarclient:apollo-common` | 16 | **1.3.0** | 1.3.1-SNAPSHOT | 2026-12-02 22:33:56 | none | `fc1e6659bc6b46d2f68eba41e0f7f2c7f0fecca9` |
| `com.lunarclient:apollo-minestom` | 16 | **1.3.0** | 1.3.1-SNAPSHOT | 2026-12-02 22:33:56 | none | `8c12504d9d940d46c798be8141aa85abd7df7056` |
| `com.lunarclient:apollo-extra-adventure4` | 16 | **1.3.0** | 1.3.1-SNAPSHOT | 2026-12-02 22:33:57 | `net.kyori:adventure-api`, `adventure-text-serializer-gson`, `adventure-text-serializer-gson-legacy-impl`, `adventure-text-serializer-legacy` all 4.24.0 | `9bf008aed4f7cb67e8a9572c39b4591aa22e8bcc` |
| `com.lunarclient:apollo-protos` | 26 | **0.2.10** | 0.2.10 | 2026-12-16 01:57:16 | `com.google.protobuf:protobuf-java:4.37.0` | `f2fbf8648b2691642b089d7eb15052ee9fd8f7af` |
| `com.lunarclient:bukkitapi-nethandler` | 1 | **1.0** | - | 2026-03-10 06:26:10 | `lombok 1.18.32`, `io.netty:netty-all:4.1.30.Final`, `gson 2.2.4`; Java 8 target | `52d25cf69772357305ea9245b5964e77993ceb57` |
| `org.cadixdev:mercury` | 1 | **0.1.2+lunar** | 0.1.2+lunar | 2026-03-09 16:05:31 | `org.cadixdev:at:0.1.0-rc1`, `org.cadixdev:lorenz:0.5.7` | `515df3dbcb07e94855887418b2c92a2ff1114f27` |

`apollo-api`, `apollo-common`, `apollo-minestom` and `apollo-extra-adventure4` share one version history: `1.2.3`, then alternating `-SNAPSHOT`/release pairs through `1.3.1-SNAPSHOT`. `apollo-protos` runs `0.0.6` -> `0.2.10`, including the odd `0.2.2-feat-snapshot-publishing.1`. `[WEB]`

`bukkitapi-nethandler`'s POM names `artifactregistry://us-central1-maven.pkg.dev/mw-lunarclient-maven-repo/public` as its distribution target, which is why GAR mirrors this repository exactly. `[WEB]`

### 2.3 Documented but 404

`com.lunarclient:BukkitImpl`, `com.lunarclient:bukkitapi`, `org.spongepowered:mixin`, `com.eliotlash:particleman`, `software.bernie.geckolib3:core`, and the platform coordinates `apollo-bukkit` / `apollo-bungee` / `apollo-velocity` / `apollo-folia` (the platforms are GitHub release jars, not Maven artifacts). `[WEB]`

### 2.4 What the repository does not expose

- **No `Last-Modified` and no `Content-Length` on HEAD** for POM or jar URLs, on either host or on GAR. Version-level dates and jar sizes for `apollo-api`, `apollo-common`, `apollo-protos`, `apollo-minestom`, `apollo-extra-adventure4`, `bukkitapi-nethandler` and `mercury` are therefore **INERT** (not recoverable without downloading the jar, which the rules forbid).
- **No Gradle `.module` metadata**: `apollo-api-1.3.0.module` is 404 even though the POM says "published-with-gradle-metadata".
- **No `maven-metadata.xml` for the platform jars or for the legacy API artifacts** listed in 2.3.

---

## 3. Maven Central

| Query | Result |
|---|---|
| `g:com.moonsworth` | `numFound=0` `[WEB]` |
| `moonsworth` | timed out once; the group query is authoritative |
| `g:com.lunarclient` | `numFound=0` `[WEB]` |
| `lunarclient` | `numFound=0` `[WEB]` |
| `apollo lunar client` | `numFound=0` `[WEB]` |
| `g:org.cadixdev mercury` | 1 hit: `org.cadixdev:mercury`, timestamp 2021-06-02 `[WEB]` |
| directory `com/moonsworth`, `com/lunarclient`, `com/eliotlash`, `software/bernie` | 404 `[WEB]` |
| directory `org/cadixdev` | 200; `mercury/` present (upstream, not the `+lunar` fork) `[WEB]` |

Conclusion: Maven Central is **not** a source for Lunar/Apollo artifacts. The Lunar fork of Mercury (`0.1.2+lunar`) exists only on the Lunar repository.

---

## 4. JitPack

`https://jitpack.io/api/builds/com.github.LunarClient/Apollo` returned 44 version keys (`1.0.0` through `1.3.0`, plus `master-*` and `version~1.1.7-*`), **all with status `Error`**. `com.github.LunarClient/ReplayModMixins` and `com.github.CrystallicDev/Artemis` have empty build maps. No JitPack artifact exists for any Lunar repo checked. `[WEB]`

---

## 5. Modrinth

Searches (`/v2/search`) - `[WEB]` `[LOCAL]`:

| Query | Hits | Relevant projects |
|---|---:|---|
| `Apollo` | 76 | `lunar-client-apollo` (Apollo, 18,749 dl), `apolloplayertransfer` (ApolloPlayerTransfer), `forsakenborders-apollo` (modpack, unrelated), `db-apollo-*` (Dragon Block, unrelated) |
| `Lunar` | 235 | most are Lunar-Client modpacks; Apollo-relevant: `lunar-client-apollo`, `lunar-staff`, plus HUD mods `lunar-keystrokes`, `lunar-block-overlay` |
| `1.8.9 HUD` | 6 | `bedwar-mod`, `basichud`, `modern-cps`, `azura-pvp-essentials`, 2 resource packs |
| `staff mods` | 3 | `lunar-staff`, `onryo-anticheat`, `minr` |
| `Lunar Client` | 56 | `lunar-client-apollo`, `lunar-client-notifications`, plus modpacks |

Project facts - `[WEB]` (Modrinth API):

| Slug | Title | Type | License | Downloads | Updated | Source |
|---|---|---|---|---:|---|---|
| `lunar-client-apollo` | Apollo | mod | MIT | 18,750 | 2026-11-17 | github.com/LunarClient/Apollo |
| `apolloplayertransfer` | ApolloPlayerTransfer | mod | GPL-3.0-only | 55 | 2026-07-11 | github.com/Baba0bab/ApolloPlayerTransfer |
| `sklunar` | SkLunar | mod | GPL-3.0-only | 464 | 2024-12-13 | github.com/tarna/SkLunar |
| `teamshow` | Teamshow | mod | MIT | 139 | 2026-02-20 | - |
| `armstrong` | Armstrong | mod | GPL-3.0-only | 133 | 2025-09-25 | github.com/Vaption/Armstrong |
| `lunar-staff` | Lunar Staff | mod | All-Rights-Reserved | 172 | 2026-04-24 | - |
| `lunar-keystrokes` | Lunar Keystrokes | mod | Unlicense | 133,458 | 2026-11-09 | - |
| `lunar-client-notifications` | Lunar Client Notifications | mod | MIT | 5,559 | 2026-07-02 | github.com/Logixel/... |

Apollo's 70 Modrinth files cover 19 releases (`1.1.2` -> `1.3.0`) across `bukkit/paper/spigot`, `bungeecord`, `velocity` and `folia`; `1.3.0` was uploaded 2026-11-17 with `apollo-bukkit-1.3.0.jar` at 7,533,353 B, SHA-1 `e8d00ba30074bfd874e086d40fbe0882d6761846`. `[WEB]`

**Modrinth Maven** (`https://api.modrinth.com/maven/maven/modrinth/<id>/maven-metadata.xml`) - `[WEB]` `[LOCAL]`:

| Artifact ID | Project | Versions | lastUpdated |
|---|---|---|---|
| `ol8HLQDL` | Apollo | 19 releases + 51 file IDs (70) | 2026-11-17 19:20:06 |
| `z7ahTahF` | SkLunar | 0.1.0-0.4.0 | 2024-12-13 04:18:24 |
| `fb2ARN7F` | Teamshow | 1.0 | 2026-02-20 14:52:43 |
| `PvR9x4pq` | Armstrong | 1.0.0 | 2025-09-25 14:05:14 |
| `X71xxJZj` | ApolloPlayerTransfer | 1.0.0, 1.0.1 | 2026-07-11 01:35:19 |
| `7M3RDLx5` | Lunar Staff | 1.0 | 2026-04-24 21:55:49 |
| `cJ6JMWV6` | Lunar Keystrokes | 1, 2, 3, 3.1, 3.1.1 | 2026-11-09 12:52:13 |

Modrinth dependency metadata confirms the Apollo consumers: Teamshow and Lunar Staff require project `ol8HLQDL` (Apollo); Armstrong requires Apollo and optionally `lKEzGugV` (PlaceholderAPI). `[WEB]`

---

## 6. CurseForge

`api.curseforge.com` returned `403 Forbidden: API Key missing or invalid` for every search. I read the public catalogue through the third-party proxy `api.curse.tools/v1/cf` (same JSON shape; trust the proxy, not the numbers) - `[WEB]`:

| ID | Slug | Name | Downloads | Latest file | Size | Date | MC |
|---|---|---|---:|---|---:|---|---|
| 1618856 | `artemis-lunar-client-compat` | Artemis (Lunar Client Compat) | 422 | `artemis-0.1.0.jar` | 3,013,654 B | 2026-07-21 | Forge 1.8.9 |
| 1329014 | `lunar-armor-hud` | Lunar Armor Hud | 1,516 | `[1.8.9] Lunar Armor HUD-2.0.jar` | 10,175 B | 2025-09-08 | Forge 1.8.9 |
| 1682581 | `hud-base` | HudBase - Customizable HUD | 1,274 | `hudbase-1.0.0.jar` | 45,635 B | 2026-09-05 | Forge 1.20.1 |
| 1768710 | `mas-client` | MAS Client | 621 | `mas-client-1.21.11.jar` | 7,158,002 B | 2026-12-13 | Fabric 1.21.11 |
| 530065 | `doge-client` | Doge Client | 8,987 | `Doge Client V0.15` | 14,826,154 B | 2023-08-26 | Fabric 1.20.1 |

Search counts: `apollo` -> 13, `lunar` -> 203, `staff mods` -> 18, `1.8.9 hud` -> 2,046, `lunar client` -> 13. CurseForge's API does not expose a license for these entries. `lunar-ping-display` appeared in web search but not in the API results I fetched.

---

## 7. SpigotMC, Hangar and BSR

- **SpigotMC `[API] Apollo` (`api-apollo.116331`)**: Apollo 1.3.0, "Lunar Client's Official Server-Sided API", tested MC `1.7`-`1.21` and `26.1`-`26.3`, source `github.com/LunarClient/Apollo`, 18 updates, latest listed 1.3.0 on 2026-11-17 (1.2.9 on 2026-08-31, 1.2.8 on 2026-07-05). The page text is readable through the fetch tool; plain `curl` gets 403. `[WEB]`
- **Other SpigotMC resources that consume the Lunar/Apollo API** (from search snippets): Kothar (requires Apollo), LunarSkript, HCFCore (waypoints via Apollo plugin messages), Lunar Client API (2022 legacy), ClientChecker, LunarTools, ClientDetectorExtra. `[WEB: search snippet]`
- **Hangar**: `/api/v1/projects?query=apollo` and `?query=lunar` returned no Apollo-specific project; the only Lunar mention is `czQery/ToolKit` ("includes commands like `/crash`, `/lunar`, ..."). `[WEB]`
- **BSR**: `https://buf.build/lunarclient/apollo` renders as "Buf Schema Registry" only - the module content is behind JavaScript. The module is already harvested in `research/63-apollo-protos-public.md` and `research/93-lunar-protocol-proto-inventory.md`; no new data here. `[WEB]`

---

## 8. Ranked top 15

Ranked by extractive value for Lunar One: wire contract first, API surface second, client/server implementations third, HUD references last. Sizes are exact where a registry publishes them; `INERT` means the repository exposes no length and the jar was not downloaded.

| # | Artifact | Coordinates / source | Version | Date | Size | License | What classes it contains | What we can extract |
|---|---|---|---|---|---:|---|---|---|
| 1 | **Apollo protos** | `com.lunarclient:apollo-protos` | 0.2.10 | 2026-12-16 | INERT (jar SHA-1 `f2fbf864...`) | MIT `[INFERRED]` from Apollo repo | generated Java for every Apollo message/enum | canonical protobuf wire schema: message names, field numbers, enums; cross-check `research/63`, `93` |
| 2 | **Apollo API** | `com.lunarclient:apollo-api` | 1.3.0 | 2026-10-14 (release) | INERT (jar SHA-1 `2ae847c2...`) | MIT `[INFERRED]` | 295 `.java` at v1.3.0: 102 `Mod*` impls, 36 module subdirs (+4 top-level), events, button/icon/location helpers | module IDs, option keys, event classes, enums, `ApolloModule`/`ModuleDefinition` contract |
| 3 | **Apollo common** | `com.lunarclient:apollo-common` | 1.3.0 | 2026-10-14 | INERT (jar SHA-1 `fc1e6659...`) | MIT `[INFERRED]` | 74 `.java`: 33 module impl dirs, `ApolloNetworkManager`, request/response, button network types, config types | how the plugin encodes each module, network framing, option registration |
| 4 | **Apollo Bukkit platform** | GitHub release `apollo-bukkit-1.3.0.jar` / Modrinth | 1.3.0 | 2026-10-14 (GH), 2026-11-17 (Modrinth/Spigot) | **7,533,353 B** | MIT `[INFERRED]` | shaded api+common+13 Bukkit classes (`ApolloBukkitPlatform`, commands, listeners, metadata, `BukkitApolloPlayer/World/Stats`) | runnable reference implementation: plugin.yml, config defaults, module registry, version support 1.7-26.3 |
| 5 | **Artemis (Lunar Client Compat)** | CurseForge 1618856 / `CrystallicDev/Artemis` | 0.1.0 | 2026-07-21 | **3,013,654 B** (CF jar) | none declared | 169 `.java`: 39 module, 14 render, 13 mixin, 4 net | the only public **client-side** Apollo implementation for 1.8.9: per-module render/state code and message handling |
| 6 | **Legacy nethandler** | `com.lunarclient:bukkitapi-nethandler` | 1.0 | 2026-03-10 | INERT (jar SHA-1 `52d25cf6...`) | none declared | unknown - no public source repo | legacy Lunar plugin-message handler: Netty 4.1.30, Gson 2.2.4, Java 8; pairs with the 2021 `lunar.js` protodef in `research/138` |
| 7 | **SkLunar** | Modrinth `sklunar` / `tarna/SkLunar` | 0.4.0 | 2024-12-13 | **1,958,096 B** | GPL-3.0-only | 53 `.kt`: Apollo event wrappers (`BukkitApollo*Event`), `EnumWrapper`, Skript effects/expressions for beam, chat, cooldown, limb, nametag, waypoint, ... | user-facing Apollo option names and enum values, per-module effect coverage, event surface |
| 8 | **Apollo Modrinth mirror** | `maven.modrinth:ol8HLQDL` | 1.3.0 | 2026-11-17 | 7,344,485-7,533,353 B per platform | MIT | same jars as #4 mirrored | redundant but stable mirror + SHA-1 for all 70 files; useful when GitHub is rate-limited |
| 9 | **Lunar Mercury fork** | `org.cadixdev:mercury` | 0.1.2+lunar | 2026-03-09 | INERT (jar SHA-1 `515df3db...`) | **EPL-2.0** | Lunar's fork of the Java source-remapping framework (`at`, `lorenz`) | mapping/remap pipeline used by Lunar's build; pairs with `research/19`, `130` |
| 10 | **Armstrong** | Modrinth `armstrong` / `Vaption/Armstrong` | 1.0.0 | 2025-09-25 | **394,234 B** | GPL-3.0 | 8 `.java`: `Armstrong`, `LunarCommand`, `LunarStaffCommand`, `LunarListener`, `NametagTask`, `PlaceholderAPIHook`, `Utils`, `Locale` | commands, config.yml, staff/nametag flows, Apollo event use on Paper/Spigot 1.8.9-1.21 |
| 11 | **Teamshow** | Modrinth `teamshow` | 1.0 | 2026-02-20 | **9,954 B** | MIT | one small plugin using Apollo's team module | minimal team-module usage example |
| 12 | **Lunar Staff** | Modrinth `lunar-staff` | 1.0 | 2026-04-24 | **5,632 B** (Bukkit), **9,524 B** (Velocity) | All-Rights-Reserved | one small plugin toggling staff mods | how the staff-mod grant/revoke flow is called; read-only reference |
| 13 | **ApolloPlayerTransfer** | Modrinth `apolloplayertransfer` | 1.0.1 | 2026-07-11 | **7,219 B** | GPL-3.0 | one Velocity plugin | transfer-module use for legacy (<1.20.5) players |
| 14 | **Lunar Armor HUD** | CurseForge 1329014 | 2.0 | 2025-09-08 | **10,175 B** | not exposed | Forge 1.8.9 HUD mod | pixel/layout reference for the armor HUD element |
| 15 | **Lunar Keystrokes** | Modrinth `lunar-keystrokes` | 3.1.1 | 2026-11-09 | **44,135 B** (1.8.9 Forge) | Unlicense | Forge 1.8.9 HUD mod | keystroke HUD layout; Unlicense means it can be read freely |

Near misses: `hud-base` (45,635 B, Forge 1.20.1 - not 1.8.9), `MAS Client` (7.1 MB Fabric 1.21.11 - a whole client, heavy), `Doge Client` (14.8 MB, 1.19/1.20), `lunar-block-overlay`, `bedwar-mod` (LGPL-3.0), `basichud` (MIT), `apollo-extra-adventure4` (only Adventure adapters), `apollo-minestom` (13 Minestom classes).

---

## 9. Extract map per artifact family

- **`apollo-protos`** - the wire contract. Every message/enum the client understands. Already used by `research/03`, `63`, `93`; this registry entry only fixes the version (`0.2.10`), date (2026-12-16) and SHA-1.
- **`apollo-api` / `apollo-common`** - the server API surface: module IDs, option keys, event classes, request/response shapes. Compare against Lunar Client's client-side `Apollo*` classes to find missing modules.
- **Platform jars (`apollo-bukkit` etc.)** - the complete shaded implementation. 7.3-7.5 MB each, MIT-derived, downloadable from GitHub. Best single oracle for runtime behaviour, config defaults and supported MC versions.
- **`bukkitapi-nethandler`** - legacy (`lunarclient:pm`) protocol handler. Pairs with the anonymous `lunar.js` protodef (message IDs) from `research/138`.
- **`mercury (0.1.2+lunar)`** - Lunar's remapping framework fork; relevant to mapping application (`research/130`, `133`), not to the Apollo wire.
- **Artemis** - client-side rendering/state for 19 Apollo modules on 1.8.9; the best checklist of what a client must draw.
- **SkLunar / Armstrong / Teamshow / Lunar Staff / ApolloPlayerTransfer** - real-world call sites for the module API; useful for option names and expected server behaviour.
- **HUD mods** - layout/visual references only, no protocol value.

---

## 10. Negative findings

- Maven Central: no `com.moonsworth`, no `com.lunarclient`, no Lunar-fork Mercury. `[WEB]`
- JitPack: Apollo's 44 builds all failed; no artifact. `[WEB]`
- `repo.lunarclient.dev`: no directory index, no Gradle `.module`, no `Last-Modified`/`Content-Length`, and 404 for `BukkitImpl`, `bukkitapi`, `org.spongepowered:mixin`, `com.eliotlash:particleman`, `software.bernie.geckolib3:core`, all `apollo-bukkit/bungee/velocity/folia` Maven coordinates. `[WEB]`
- CurseForge API: 403 without a key; `api.cfwidget.com` returned 522. `[WEB]`
- SpigotMC: plain HTTP clients get 403; only the fetch tool can read pages. `[WEB]`
- BSR: no text content without JavaScript. `[WEB]`
- `maven.lunarclient.dev`, `repo.moonsworth.com`, `maven.moonsworth.com`, `maven.lunarclient.com`: no DNS/connection (`curl` code 000). `repo.lunarclient.com` resolves and mirrors `.dev`. `[WEB]`

## 11. Suspicious or untrusted links

- `api.curse.tools` is a third-party proxy for the CurseForge API. Its JSON matches the CurseForge shape but it is not CurseForge; treat download counts and file sizes as *reported*, not authoritative.
- `api.cfwidget.com` (522) is a separate third-party widget service - do not depend on it.
- `lunarclientarchive.vercel.app` / launcher reuploads (from `research/138`) serve **executables**. Not opened in this sweep. Verify hashes before running anything from there.
- No Telegram/MediaFire "cracked" Lunar content was followed; `research/138` already marks it as malware bait.

## 12. Downloaded evidence (scratch, hashed)

All under `%TEMP%\swarm\sweep140\`. Text/JSON/XML only.

| File | Bytes | SHA-256 |
|---|---:|---|
| `maven/repo-lunar/com_lunarclient_apollo-api.xml` (also `repo.lunarclient.com`, GAR) | 878 | `369a1c000c320bfffd3d12aa5c8dec539c9692ab3529718772c76aa8a8f6118d` |
| `maven/repo-lunar/com_lunarclient_apollo-common.xml` | 881 | `2729a85af70405d935029a256b546d4f1dd9f4dae57aacca8d58bbf7b6f84754` |
| `maven/repo-lunar/com_lunarclient_apollo-protos.xml` | 1,140 | `bc6214127b3b20b39cee687cabdb09dd2b6722b993318338ea8f8fed93a6fb34` |
| `maven/repo-lunar/com_lunarclient_apollo-minestom.xml` | 883 | `1b20d7c15f6874cf8fcc98871b1570c80ff7e5ab2af2db54ae1436b360758819` |
| `maven/repo-lunar/com_lunarclient_apollo-extra-adventure4.xml` | 891 | `c5c03db6c36cd70972545294e74fbf10191029d43d1ea37c47e77e19dcbbba5a` |
| `maven/repo-lunar/com_lunarclient_bukkitapi-nethandler.xml` | 311 | `02777615b96fe1e94c07f466498d8b9eaa155954efe4209a8a4238bd2e9f4fdb` |
| `maven/repo-lunar/org_cadixdev_mercury.xml` | 344 | `96d429074894c87178348064715ede63543dbbc26da5772ffed9358591393140` |
| `maven/poms/apollo-protos-0.2.10.pom` | 981 | `1cdce36e61b978518b544cefdf37eeecadcc14b54020edb4a9771170de2cef74` |
| `maven/poms/mercury-0.1.2+lunar.pom` | 2,129 | `b5f06c5962c5e68994e7f0e41ee043803325b3253a8d581f48ad3752e2205169` |
| `maven/poms/bukkitapi-nethandler-1.0.pom` | 2,472 | `1fd94aa20a8eb18eb42ab65f6abca86a87487af3e7a355e2d6a93ac9bc9e62b7` |
| `gh/apollo-releases.json` | 271,984 | `34da9bca00efd5ce6511162b544794402c42962a0123868e1b9c6e4c71fbd90b` |
| `gh/org-repos.json` | 110,112 | `378d7d5394576a29c2ec01589a250a190b8b1bd8dc125b18e31ba74fe4928520` |
| `gh/trees/LunarClient_Apollo_v1.3.0.json` | 358,023 | `cf51f954a4b73208da063ee4484936c6382b5397e0b513fc11d70a90bf276bc7` |
| `gh/trees/CrystallicDev_Artemis.json` | 72,563 | `871b5e3278e88fb068ec1fd21b14ac087a3007b7c88cb2ee47ca04bbf2195ccf` |
| `gh/trees/tarna_SkLunar.json` | 30,070 | `6623326438ba6a83b1ad7e4dd3ae1b37688f44bd8ce6e4287bee0de2d270ef07` |
| `modrinth/versions/lunar-client-apollo.json` | 84,282 | `e6e8102c560ae39abe129bca07f9390c79ac31ebf7f87632de3223a82bc5e496` |
| `modrinth/maven/lunar-client-apollo.xml` | 2,097 | `e66db1566dc0c6c592205c41fbe2a1fd1d5feb0055d392fae4a24a710c4df39a` |
| `modrinth/search-1.json` (Apollo) | 28,734 | `0b974b522f49a4c2488b902d5e350800ce31df885bb77dce7566bc6bd1201999` |
| `modrinth/search-4.json` (staff mods) | 4,100 | `716e0acdedfca41be16a6abf4d1fcff8fdea097e39213a7fa0f905c15410b862` |
| `curseforge/curse-tools-apollo.json` | 82,348 | `4609e7af73bbba30fcdd2264409c7f78979cca5b529b2011b0f2ff9a01b4ce13` |
| `curseforge/mod-1618856.json` (Artemis) | 5,555 | `7b3719ba322d633e5b3dc83df9fb4cfb759e4e79c12a6b308c2a9b71ce5e1358` |
| `central/search-1.json` (`g:com.moonsworth`) | 529 | `a855e6fda7b1f1883a50bea12974125d06e962c5776f015d6992df56371887cf` |
| `central/search-3.json` (`g:com.lunarclient`) | 541 | `e75068865287a90aad5599afd207c69a910651e95f9235ee1079a2ebc9c6bdc0` |
| `jitpack/com.github.LunarClient_Apollo.json` | 864 | `a81f7e75c83968a3dc6491b74c6c44e34989aac0d847f139440e959b1e820380` |
| `hangar/search-apollo.json` | 59,431 | `00a4161edb79f955b3f84c988442f5cf5d9161e9d5da756b96138216b718e95d` |
