# 43 — Lunar launcher internals (Electron RE)

**Desk:** research subagent (local read-only + asar extraction). **Date:** 2026-12-18.
**Inputs:** `%LOCALAPPDATA%\Programs\Lunar Client\resources\app.asar` (extracted to
`%TEMP%\lunar-launcher-asar`, never written back), `app.asar.unpacked`, `%USERPROFILE%\.lunarclient\`
(settings, launcher-cache, logs, db, offline), `research/04-launcher-ux.md`,
`research/09-intel-sweep.md`, `research/15-web-intel-sweep.md`.
**Not probed live.** Nothing outside this file was modified.

**Evidence key.** `[LOCAL]` = read from this machine's files. Paths are shortened:
`main.js` = `dist-electron/electron/main.js`; `preload.js` = `dist-electron/preload/launcher/index.js`.
`@N` is the character offset in the minified `main.js` (reproducible with a substring search).
`[INFERRED]` = deduced, not directly stated by the code.

---

## 1. Process architecture

- **Electron 44.10.1**, one main-process bundle (`main.js`, 5.8 MB minified), Vite renderer
  chunks under `dist/assets/`, four preloads: `preload/launcher`, `preload/auth`,
  `preload/popup`, `preload/store`. `package.json`: `main: dist-electron/electron/main.js`,
  commit `40815c1c...`, branch `master`. `[LOCAL] app.asar package.json`
- **Main window** webPreferences: `sandbox:false`, `nodeIntegration:false`,
  `contextIsolation:true`, `preload: ../preload/launcher/index.js`, `webSecurity` = isPackaged,
  `webviewTag` configurable, `devTools` only when unpackaged; window background `#14151C`.
  `[LOCAL] main.js @3973742 (window factory)`
- **Separate windows/partitions:** auth window 510×600 (`partition: in-memory-auth`),
  embedded checkout (`in-memory-checkout`), popups (`in-memory-popup`), store
  (`persist:store`). Popups get `sandbox:true`; launcher windows `sandbox:false`.
  `[LOCAL] main.js @3270775, @3271559, @3670515; mO/pO/crt constants`
- **State bridge:** `electron-redux` in the preload. Channels: `electron-redux.INIT_STATE`
  (`ipcRenderer.sendSync`), `electron-redux.INIT_STATE_ASYNC` (`invoke`),
  `electron-redux.ACTION`, `electron-redux.REPLACE_STATE`.
  `[LOCAL] preload.js (Z/we/Te helpers)`
- **Preload exposes three globals** `[LOCAL] preload.js tail`:
  - `window.lunar` = `{analytics, auth, badge, badlion, cache, cosmetic, friends, installs,
    launch, misc, logs, notifications, servers, settings, socials, speedrunning, profiles,
    profileSync, profileShare, profileFiles, modrinth, windows, styngr, curseforge,
    externalImport, skin, promotions, worlds, screenshots, notes, conversation, store}`.
  - `window.electron` = `{ipcRenderer (restricted `on`), clipboard, isPackaged, isOverwolf,
    redux.getStoreState, webUtils.getPathForFile}`.
  - `window.__ElectronReduxBridge` = `{stateSyncEnhancer, composeWithStateSync}`.
- **IPC volume:** 462 distinct `invoke` channels across 37 namespaces (`profiles` 116,
  `modrinth` 33, `auth` 30, `profile-share` 30, `misc` 29, `conversation` 27, `curseforge` 22,
  `logs` 16, `windows` 15, `worlds` 15, `servers` 14, `cache` 13, `notes` 13,
  `friends` 10, `launch` 7, `metadata` 9, `styngr` 7, `notifications` 6, `promotions` 5,
  `profile-files` 5, `installs` 4, `settings` 4, `profile-sync` 4, `screenshots` 10,
  `store` 3, `badge` 2, `cmp` 2, `cosmetic` 2, `electron` 2, `socials` 2, `speedrunning` 2,
  `analytics` 1, `badlion` 1, `deeplink` 1). `[LOCAL] preload.js` (regex over `invoke` calls)
- **Push channels** (main → preload allowlist): `auth:endUsernameFlow`, `auth:startUsernameFlow`,
  `metadata:set-language`, `misc:crashRenderer`, `misc:switchRoute`,
  `notifications:dismissToast`, `notifications:showToast`; plus direct listeners
  `launch:onProgress`, `launch:onRepairProgress`, `logs:onLive`, `screenshots:onChanged`,
  `store:onSessionReset`, `windows:onDisplayStateChange`, `windows:onHistoryUpdate`,
  `misc:applyFixAllProgress`. `[LOCAL] preload.js (Set f, x, S, E, k)`
- **Off-main-thread work:** a `worker_threads` `Worker` running `archive-worker.js` for archive
  reads/writes, plus utility workers for downloads. `[LOCAL] main.js @5192259 (startArchiveWorker)`

---

## 2. Launch path (what a real Lunar launch looks like)

Entry is the `launch:launchGame` IPC. The launcher asks the API for launch data, reconciles
files, then spawns one JVM.

**Launch-data request** `[LOCAL] main.js @4688805 (_nn.call), @5083205 (Mgn.call)`:

- `POST https://api.lunarclientprod.com/launcher/launch`
  body `{version, releaseId, branch, args, module, canary_preference, profile:{id,name,modrinth?}}`.
- `POST .../launch/standalone-mods` `{branch, version, loader, args, canary_preference...}` for
  standalone Lunar mods. `POST .../launch/vanilla` `{version, loaderVersion, loaders,
  use_combined_data:true}` for vanilla/loader launches.
- The response carries `assetsMeta` (asset index id + URL), `jre`, `textures`, `ui`,
  `licenses`, `launchTypeData {artifacts, mainClass}`, `libraries`, `javaVersion`,
  `arguments.game`, `arguments.jvm`, `minecraftArguments`, `data`.

**Java executable** `[LOCAL] main.js @4675402 (x1)`:
`<.lunarclient>\jre\<folderChecksum>\<executablePathInArchive>` → on Windows
`...\zulu17.70.201-ca-jre17.0.21.1-win_x64\bin\javaw.exe`.
Confirmed in `main.log`: `Java: ...\jre\c4515e20...\zulu17.70.201-ca-jre17.0.21.1-win_x64\bin\javaw.exe (17.0.21.1)`.
JRE download URL from the log: `https://cdn.azul.com/zulu/bin/zulu17.70.201-ca-jre17.0.21.1-win_x64.zip`,
fallback `https://jre-cache.lunarclientprod.com/...`. `[LOCAL] main.log`

**JVM argument vector** `[LOCAL] main.js @4695531 (Knn)`, order as built:

1. `metadataArguments` (from the JRE response `extraArguments`, patched by `Hnn`: GC flags and
   Java-version filtering; e.g. G1 flag set `Dnn`, map of removed `-XX` options `Mnn`,
   `Unn` drops options the running Java no longer supports).
2. `-Xmx<allocatedMemory>m`, optional `-Xms<min(minimumMemory, allocatedMemory)>m`.
3. `-Dlunar.dataDir=<.lunarclient>`.
4. `-Dichor.fabric.localModPath=<profile mods>` for Lunar profiles, else
   `-Dichor.fabric.profileModPath=<profile mods>`.
5. `-Djava.library.path=<natives dir>`.
6. `-Dichor.fabricLoaderVersion=<loader>` when a loader version is pinned.
7. `-Dlog4j.configurationFile=<profile logs>\config.xml`,
   `-Dichor.logsFile=<profile logs>\ichor-boot.log`.
8. `-Dichor.usingIsolatedProfiles=true`; `-Dichor.usingIsolatedModpack=true` when the profile is
   a provider modpack.
9. `-XX:+DisableAttachMechanism` unless the `enable-attach` setting is on (`CS` constant);
   the same flag is also exported via `_JAVA_OPTIONS` / `JAVA_TOOL_OPTIONS` / `JDK_JAVA_OPTIONS`
   when attach is disabled (`p0e`).
10. `-XX:+/-CreateCoredumpOnCrash`, `-XX:+/-CreateMinidumpOnCrash` (core-dump setting; the `-`
    form disables).
11. Profile/user JVM arguments (variable-substituted; `${classpath}` etc. resolved by `Jnn`:
    `${classpath}`, `${natives_directory}`, `${launcher_name}=LunarClient`,
    `${launcher_version}`, `${library_directory}=<shared>\libraries`,
    `${classpath_separator}=;`).
12. `-cp <classpath>`; classpath = `CLASS_PATH` artifact names joined with `;`, each prefixed
    with `fileCacheRoot` = `<.lunarclient>\offline\multiver` (`vnn`, `T1`).
13. `mainClass` from launch data, then all program arguments.

**Program arguments** `[LOCAL] main.js @4693544 (Gnn)`:

| arg | value |
|---|---|
| `--version` | `subVersion` (e.g. `1.8.9`) |
| `--launcherVersion` | Electron app version (`3.8.9-ow`) |
| `--launcherFeatureFlags` | JSON object |
| `--installationId`, `--overwolfMuid` | ids or `not specified` |
| `--sentryTraceId`, `--launchId`, `--canaryToken` | trace/launch/canary |
| `--username`, `--uuid`, `--xuid` | active account profile fields |
| `--accessToken` | MC access token (`0` when account-less, local dev) |
| `--userProperties` | `{}` |
| `--assetIndex`, `--gameDir`, `--assetsDir` | asset id; game dir; `<.lunarclient>\shared\assets` |
| `--texturesDir`, `--uiDir`, `--webosrDir` | `<.lunarclient>\textures`; `<.lunarclient>\ui\<sha>`; natives dir |
| `--workingDirectory` | `.` |
| `--classpathDir` | `<.lunarclient>\offline\multiver` |
| `--modrinthModpackProjectId/VersionId`, `--curseforgeModpackModId/FileId` | provider ids |
| `--width`, `--height`, `--fullscreen` | resolution; fullscreen only when true |
| `--server`, `--world` | quick-join target / world |
| `--ipcPort` | gameipc port, default `28190` |
| `--ichorClassPath` | `CLASS_PATH` artifact names, comma-joined |
| `--ichorExternalFiles` | `EXTERNAL_FILE` artifact names, comma-joined |
| custom game args | appended last |

Undefined entries are omitted (`Object.entries` + `!== undefined`).

**Spawn** `[LOCAL] main.js @5023680 and @5098106`:
`child_process.spawn(executable, args, {cwd: launchDirectory, detached: <detach-game-process>,
env: {...process.env, ...attachEnv, ...profile env, ...extra}})`; no `stdio` option → pipes.
Before that: pre-launch command via `execFile` with `shell-quote` quoting, optional wrapper
command (prepended executable), optional post-exit command. PID, start time and launch id are
registered in a running-instance JSON registry and a `play_session` DB row.
`[LOCAL] main.js @4703841 (Arn), @4705892 (Frn), @4436197 (registry)`

**Working directory** `[LOCAL] main.js @1136317 (gw)`:
profile `overrides.gameDirectory` if set, else `<.lunarclient>\profiles\<slug>` (`e4e = profiles`).
Observed launch used `C:\Users\jpzan\AppData\Roaming\.minecraft` (override), while mods came from
`<.lunarclient>\profiles\1.8\mods`. `[LOCAL] main.log`

**Observed 1.8.9 launch** `[LOCAL] main.log 2026-12-11 14:19`:
Version `1.8`, Subversion `1.8.9`, Module `lunar`, Directory `.minecraft`, 1280×720,
3072 MB, branch `master`, profile `8b7ce1d4-...`, IPC port `28190`, mods dir
`<.lunarclient>\profiles\1.8\mods`.
System properties logged: `-Dlog4j2.formatMsgNoLookups=true`,
`-Dichor.filteredGenesisSentries=...`, `-Dlunar.webosr.url=file:index.html`,
`-Dlunar.dataDir=...`, `-Dichor.fabric.localModPath=...`, `-Djava.library.path=...\offline\multiver\natives\0e4661c1c807b877`,
`-Dlog4j.configurationFile=...\profiles\1.8\logs\config.xml`,
`-Dichor.logsFile=...\profiles\1.8\logs\ichor-boot.log`, `-Dichor.usingIsolatedProfiles=true`.

**Natives directory name** `[LOCAL] main.js @4689366 (E1/ynn)`:
`<.lunarclient>\offline\multiver\natives\<sha1 hex of sorted "name:sha1" of NATIVES artifacts, first 16 chars>`.

**Vanilla/modern path** `[LOCAL] main.js @5096830 (qnn)`: same spawn shape but arguments come
from Mojang-style launch data (`arguments.jvm` with `${classpath}`, `${natives_directory}`,
`${launcher_name}`, `${launcher_version}`, `${library_directory}`, `${classpath_separator}`,
`${version_name}`), `-Xmx` inserted before them, main class and game args from the response.

---

## 3. Profiles and versions

- **Launcher profiles are SQLite, not JSON:** `<.lunarclient>\db\profiles.db`
  (better-sqlite3). Tables: `profiles`, `modpack_version`, `play_session`, `mod_placement`,
  `content_source`, `schema_meta`, `schema_migrations`. `[LOCAL] profiles.db schema`
- `profiles` key columns: `id, name, description, icon_path, featured_image_path, path UNIQUE,
  type CHECK IN ('lunar','modrinth','user-modpack','vanilla','curseforge','badlion'),
  major_game_version, game_version, loaders JSON, use_lunar_features, is_badlion,
  provider, modrinth/curseforge/user_modpack JSON, allocated_memory, game_resolution JSON,
  loader_version, game_directory, mods_directory, jvm_arguments, pre_launch_command,
  wrapper_command, post_exit_command, environment_variables, lunar_module, created_at,
  config_version, update_channel, garbage_collector, pack_state, temporary_of,
  compress_pack_folders, minimum_memory, game_arguments, quick_play, account_uuid,
  linux_launch_options, quit_launcher_on_game_exit, focus_launcher_on_game_exit,
  play_seconds, last_played_at, launch_count, share_link, process_priority,
  gpu_preference, pinned_content, auto_update_content`.
- Row→profile mapping `[LOCAL] main.js @4033468`: `e.lunar_module && (o.lunar={module:e.lunar_module})`;
  profile type enum `US` = Lunar/Vanilla/Badlion/Modrinth/CurseForge/UserModpack.
- **Game directory:** `<.lunarclient>\profiles\<slug>` unless `game_directory`/override.
  `[LOCAL] main.js @1136317`
- **Version metadata cache** `[LOCAL] launcher-cache\metadata\`:
  `lunar-versions.json` (from `/metadata/versions/lunar?branch=master`), `vanilla-versions.json`,
  `badlion-versions.json`, `layout.json`, `misc.json`.
- **Game artifacts:** `<.lunarclient>\offline\multiver\` holds `lunar.jar` (~69 MB),
  `genesis-...jar`, `legacy-...jar`, `common-...jar`, `lunar-platform-mappings-v1_8.jar`,
  `OptiFine_v1_8.jar`, `optifine-...jar`, `lunar-lang.jar`, `client-natives-win-x86-v1_8.zip`,
  `ul-natives-x86-win.zip`, `webosr-natives-x86-win.zip`, `ul-resources.zip`.
  `[LOCAL] directory listing`
- **`profile_manager.json` is game-side, not launcher-side.** The launcher JS contains no
  `profile_manager` string (searched the whole asar and all UI bundles). The file lives at
  `<.lunarclient>\settings\game\profile_manager.json` and is documented in
  `research/04-launcher-ux.md` §3.3. Our `gui/profiles.rs` reads it; that is an ojbs-side
  convenience, not something Lunar's launcher does. `[LOCAL negative] + [INFERRED] writer is the game`

---

## 4. Auth

**Storage** `[LOCAL] main.js @3214150, @3215839 (DPt); FM()`:
`<.lunarclient>\settings\game\accounts.json`:
`{activeAccountLocalId, accounts: {<localId>: {accessToken, accessTokenExpiresAt, localId,
refreshToken, minecraftProfile:{id,name}, remoteId (xuid), type:"Xbox"|"Mojang", username,
eligibleForMigration, hasMultipleProfiles, legacy, persistent, userProperties}}}`.
Tokens are stored in clear text. `cache.json` keeps `owaeh` hashes (sha1/sha256/md5) per account
UUID, not tokens. Never print token values; our `LunarStore` already handles this file.

**Login flows** `[LOCAL] main.js @3245056, @3288532`: a flow enum `oauth | sisu | device-code`
(`ux`), selected by the stored client id.

- **oauth:** browser window opens
  `https://login.microsoftonline.com/consumers/oauth2/v2.0/authorize?client_id=4358653d-21f6-4697-96bb-7963ff974196&response_type=code&redirect_uri=https%3A%2F%2Flogin.microsoftonline.com%2Fcommon%2Foauth2%2Fnativeclient&scope=XboxLive.signin+offline_access&code_challenge=...&code_challenge_method=S256&state=...&prompt=select_account`;
  token exchange at `/consumers/oauth2/v2.0/token`. This is what the local `auth.log` shows.
  `[LOCAL] auth.log`
- **device-code:** `POST https://login.live.com/oauth20_connect.srf` with
  `client_id=00000000402b5328`, `scope=service::user.auth.xboxlive.com::MBI_SSL`,
  `response_type=device_code`; poll `https://login.live.com/oauth20_token.srf` with
  `grant_type=urn:ietf:params:oauth:grant-type:device_code`; UI shows user code and opens the
  verification URL. `[LOCAL] main.js @3246082 (RFt), @3246555 (zFt)`
- **sisu:** device token at `device.auth.xboxlive.com/device/authenticate`, then
  `sisu.xboxlive.com/authenticate` → `sisu.xboxlive.com/authorize`; signed JWK proofs with a
  correlation vector; browser completes the MSA part.
  `[LOCAL] main.js @3282119, @3284599, @3286389`
- **Common chain:** MS token → `user.auth.xboxlive.com/user/authenticate` (XBL) →
  `xsts.auth.xboxlive.com/xsts/authorize` (XSTS) → SISU authorize when used →
  `POST api.minecraftservices.com/authentication/login_with_xbox` → entitlements
  (`/entitlements/license`) → profile (`/minecraft/profile`). Skin/cape calls go to
  `api.minecraftservices.com`; session join to `sessionserver.mojang.com/session/minecraft/join`.
  `[LOCAL] main.js @3287907, @3277463, QPt`
- **Refresh:** `refreshToken` (MS) → new MS access token → new MC access token + expiry; the
  accounts file is rewritten atomically. At launch the account is refreshed if it expires within
  **12 hours**; a failed refresh with a still-valid token continues with a warning, an invalid
  session marks the account invalid. `[LOCAL] main.js @5080925 (Agn)`
- **Lunar's own launcher session:** websocket `wss://authenticator.lunarclientprod.com/launcher-v3`
  (`dev` host in dev builds) issues the launcher/asset-server session (protobuf over WS,
  `X-Initiator` header). Store keys `lunar_launcher_account`, `ssoToken` exist in the checkout
  window code. `[LOCAL] main.js @3214150, @3242316; @2956669` `[INFERRED] exact JWT purpose`

---

## 5. Update path

- **Feed:** `resources/app-update.yml`: `provider: generic`,
  `url: https://launcher-releases.lunarclientprod.com/master/6e18b5a4f4ebbd4c7ecff572f1700cedce1f248bcb157adce5ec49be9e081a23`,
  `publishAutoUpdate: true`, `useMultipleRangeRequest: false`, `channel: latest`,
  `updaterCacheDirName: lunarclient-updater`, publisher `CN="Moonsworth, LLC"`. `[LOCAL] app-update.yml`
- **Library:** `electron-updater ~6.8.9` (bundled in `main.js`). `autoDownload=false`;
  `autoInstallOnAppQuit` only on macOS; `autoRunAppAfterInstall=true`; feed URL set with
  `provider:generic`; request headers include `User-Agent`, `Installation-Id`, `Overwolf-Muid`.
  `[LOCAL] main.js @6045056 (setupEnv)`
- **Host allowlist:** updater requests are cancelled unless the URL host is in the known Lunar
  domains (`Y9`), e.g. `launcher-releases.lunarclientprod.com`; dev hosts only in dev builds.
  `[LOCAL] main.js @6044834 (setupHostFilter)`
- **Differential:** electron-updater's `GenericDifferentialDownloader` over `.blockmap`
  (gzip JSON of block checksums/sizes, range requests). Falls back to a full download on any
  parse/patch error. `[LOCAL] main.js @5957743, @6002560, @6004220`
- **Game-file differential (separate from app updates):** each launch file entry may carry
  `differential.url` with a `PREVIOUS_HASH` placeholder; the launcher replaces it with the
  current file hash, downloads a `.patch`, applies it with `@lunarclient/bsdiff-node`
  (`Ce.default.patch`), verifies the resulting hash, then renames into place; otherwise full
  download. Hash algorithms seen: sha1 default, sha512 for Modrinth/CF content; retries 5,
  configurable concurrency, timeout, per-file size caps. `[LOCAL] main.js @1899057, @3398521,
  @3400005 (cBt)`
- **Verification caches:** `<.lunarclient>\launcher-cache\launch-verify\` JSON per asset group
  (artifacts, assets, jre, natives, textures) + `journal.json`. `[LOCAL] directory listing`

---

## 6. Servers, news, radio, store data sources

API root `[LOCAL] main.js @1197426 (ZT/$T/QT)`:
`https://api.lunarclientprod.com` (dev: `api.lunarclientdev.com`); launcher paths are under
`/launcher`; third-party cache `https://thirdpartycache.lunarclientprod.com`.

| Domain | Endpoint | Data |
|---|---|---|
| servers | `GET /launcher/servers` | server list, language-aware, `community` flag (`$T()/servers`) |
| servers | `https://serverpinger.mcstats.com` | ping + player history (`/server/<id>/history/`) |
| news/home | `GET /launcher/metadata/layout` | nav items, blog posts, server shelf, ads, carousel, announcements, theme |
| news/misc | `GET /launcher/metadata/misc` | refresh intervals, feature flags, languages, modpacks |
| versions | `GET /launcher/metadata/versions/lunar?branch=` | Lunar versions + `subversionAssets` |
| versions | `GET /launcher/metadata/versions/vanilla[/<ver>]?include_snapshots=` | vanilla versions |
| versions | `GET /launcher/metadata/versions/badlion` | Badlion versions |
| radio | `GET /launcher/metadata/radio` | stations + premium packages |
| radio | `https://api.styngr.com/api` | Styngr SDK (JWT from asset server; `${ZT()}/styngr` for its API root) |
| store | `https://store.lunarclient.com` | embedded Tebex/paynow checkout (`/checkout`, `persist:store`) |
| translations | `https://translations.lunarclientcdn.com/launcher/<lang>` | i18n bundle |
| skins/textures | `https://textures.minecraft.net/texture/`, `https://skins.mcstats.com/face/<id>` | skin textures/avatars |
| websockets | `wss://websocket.lunarclientprod.com` (asset server realtime), `wss://authenticator.lunarclientprod.com/launcher-v3` (auth) | protobuf push / session |
| crash/log | `GET /launcher/metadata/crash-classifications`, `${$T()}/log-upload/start`, `/complete` | crash classes, log upload |

`[LOCAL] main.js @4578257-@4581649 (metadata fetchers), @5740345 (/servers), @5739315 (mcstats)`

---

## 7. Match-it list for `ojbs-launch`

| # | Lunar behaviour | Where in ojbs |
|---|---|---|
| 1 | Java comes from a launcher-managed runtime dir, per-component hash folder, `javaw.exe` on Windows, full path logged | `jre.rs`, `runtime.rs` |
| 2 | Arg order: metadata/JVM flags → `-Xmx`/`-Xms` → `-D` property block → user JVM args → `-cp` → main class → program args | `launch.rs` (`plan.args`) |
| 3 | Property block carries data dir, mods path, `java.library.path`, log4j config/log file, isolation flags; attach disabled via `-XX:+DisableAttachMechanism` and `JAVA_TOOL_OPTIONS` | `launch.rs`, `gui/worker.rs` |
| 4 | Natives dir is content-addressed: `natives/<sha1-16 of sorted name:sha1>` under the artifact cache | `natives.rs` |
| 5 | Spawn is `spawn(exe,args,{cwd,detached,env})` with piped stdio, PID/start-time tracking, optional pre/post commands | `launch.rs`, `gui/worker.rs` |
| 6 | Profiles are a real store (SQLite) with type, loaders JSON, `lunar_module`, memory, resolution, game dir, per-profile JVM/env/commands; `profile_manager.json` is game-side only | `gui/profiles.rs`, `profile.rs` |
| 7 | Accounts: browser OAuth PKCE or device code, XBL→XSTS→MC chain, plaintext `accounts.json` with `activeAccountLocalId`, 12 h pre-launch refresh margin | `gui/accounts.rs`, `accounts_flow.rs`, `refresh.rs` |
| 8 | Updates: generic HTTPS feed from config, host allowlist, sha512/size verify, differential blockmap with full-download fallback, per-file patch + hash before rename | `updater.rs`, `packaging.rs` |
| 9 | Install tree: binaries, embedded helper classes, launcher-owned assets, config, logs; separate mutable caches (`launcher-cache`, `jre`, `offline/multiver`) | `packaging.rs` |
| 10 | GUI shell: dark `#14151C` chrome, left rail, separate auth window, log streaming with caps, quickplay `--server/--port`, `lunarclient://play` deeplink equivalent | `gui/*` (`app.rs`, `servers.rs`, `deeplink.rs`) |

`[LOCAL]` for Lunar rows; `[LOCAL]` file names for the ojbs side (read from `crates/ojbs-launch/src`).

---

## 8. Notes and limits

- The asar was extracted read-only into `%TEMP%`; the install tree was not touched.
- `main.js` is a single minified bundle; symbol names (`Gnn`, `Knn`, `T1`) are the bundle's own
  and stable for this build (`3.8.9-ow`, commit `40815c1c...`).
- Launch data (main class, exact artifact list, JRE component) is server-provided, so the exact
  main class is `[INFERRED]` at runtime; the local log confirms `javaw.exe` and the property set.
- `profile_manager.json` handling was confirmed negative in the launcher bundle; the game is the
  only writer we know of (`[INFERRED]`).
- Token values were never printed; only field names and flows are documented.
