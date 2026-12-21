# 150 - lunar-client-qt ecosystem: latest fixes

Status: research note, 2026-12-20. Scope: what has changed since
`137-lunar-client-qt-re.md` (written 2026-12-19) across `lunar-client-qt`, `lcqt2`, the
offline-launch family, the Weave loader, and the newer FOSS launchers, plus what we can adopt
in `crates/ojbs-launch`.

Tagging: `[LOCAL]` = read directly from a cloned/downloaded artifact in this session (path
cited), `[WEB]` = GitHub/Codeberg API or web-search metadata, `[INFERRED]` = reasoned from
evidence, not directly executed.

Sources and scratch (`%TEMP%\swarm\qtfix\`, nothing executed):

- GitHub API metadata and commit diffs for every repo in §1.
- Full source archives read: `IKyp0159/lunar-offline` (v2.0.0), `Youded-byte/lunar-client-qt`
  (v1.5.7), `davivida661-collab/lunar-patcher`, `ooTruffle/solar-tweaks-reborn`,
  `Weave-MC/Weave-Loader` (v1.4.1), `earthsworth/celestial` (Codeberg), `phyroosh/LunarClient-off`,
  `horezmania/Lunar-Client-Offline-Account`.
- Web: GitHub pages, Codeberg, Reddit, Hypixel forums, Gaming StackExchange, Lunar forums,
  Lutris, gists, DeepWiki, the GitHub DMCA repository.

---

## 0. Executive summary

- **`IKyp0159/lunar-offline` was rewritten and released as v2.0.0 on 2026-11-23** `[WEB]`
  (`122da7da`). Same author, new history (orphan commit), now a Spanish-language Rust workspace
  with a Tauri/Svelte UI. It is no longer the minimal reference 137 read: it has a full
  supervisor, account-swap state machine, JVM presets and a health checker. `[LOCAL]`
- **The single most useful new number: `Loaded 19039 baked classes` is a healthy Lunar
  boot; `4389` means Genesis fell back to the vanilla classpath.** v2.0.0 encodes both
  (`EXPECTED_BAKED_CLASSES`, `VANILLA_BAKED_CLASSES`) and warns when the count is low. `[LOCAL]`
  (`crates/lo-launch/src/lib.rs:54-56`, `crates/lo-launch/src/supervisor.rs:353-365`)
- **The official launcher blocks attach, and current forks strip it.** `-XX:+DisableAttachMechanism`
  plus `_JAVA_OPTIONS`/`JAVA_TOOL_OPTIONS`/`JDK_JAVA_OPTIONS` are set by Lunar; the maintained
  lcqt2 fork filters the flag out of the game argv and deletes the env vars before injecting
  `-javaagent`. `[LOCAL]` (`lunar-patcher/gui/inject/main-inject.cjs:140-145`)
- **Weave hides its agent from `RuntimeMXBean.getInputArguments()`** by retransforming
  `sun/management/RuntimeImpl` and filtering any argument containing `javaagent`. That is the
  "java agent detection bypass" in the v1.5.7 release note. `[LOCAL]`
  (`Weave-Loader/loader/.../bootstrap/transformer/ArgumentSanitizer.kt:10-60`)
- **Weave sets `ichor.prebakeClasses=false` on Lunar** so the agent sees classes before Ichor's
  bake cache freezes them. `[LOCAL]` (`Weave-Loader/loader/.../bootstrap/Agent.kt:51-58`)
- **Lunar's own launch API is usable without an account.** Celestial POSTs
  `/launcher/launch` with `"launch_type": "OFFLINE"` and gets the full artifact manifest
  (classpath, external files, natives, UI, textures, JRE extra args). `os` must be Node-style
  `win32`; `windows` is rejected with `NO_JRE_FOUND`. `[LOCAL]` (`Celestial.kt`,
  `LunarApiClient.kt:72-90`) + `[WEB]` (`erren282/hmcl-lunar-offline` README)
- **Solar Tweaks Reborn reproduces launcher 3.8.7's argv from the launch API**, including the
  natives hash (`sha1(sorted "name:sha1")[:16]`), `ui/<sourceSha1>`, JRE path
  (`jre/<folderChecksum>/<executablePath>`), `${INST_*}` substitution, and the env-var attach
  block. `[LOCAL]` (`launcher/src/{GameLauncher,Lunar}.cs`)
- **Celestial (Codeberg) is the launcher the Reddit ecosystem currently recommends** after
  `lunar-client-qt` went stale. Its GitHub mirror was DMCA'd by Moonsworth on 2025-04-28 and
  returns HTTP 451; the Codeberg source is alive. `[WEB]`
- **The offline-account model has a hard expiry rule**: the launcher requires
  `now < accessTokenExpiresAt`, while in-game `lunar.jar` deletes the entry when
  `accessTokenExpiresAt > now + 14 days`. Seven days satisfies both. `[LOCAL]`
  (`LunarClient-off/lunar_offline_manager.py:98-108`)
- **`--ichorClassPath` / `--ichorExternalFiles` entries must be bare file names**, because
  Genesis compares them with `Path.getFileName()`; absolute paths defeat the external-file
  whitelist. `-cp` stays absolute. `[WEB]` (`hmcl-lunar-offline` README) + `[LOCAL]`
  (`genesis.rs:797-909` already does this)
- Nothing in X or Discord is retrievable without a login from this bench; those channels are
  recorded as unreachable rather than guessed. `[INFERRED]` coverage limit.

---

## 1. Repository inventory, latest state

| Repo | Latest activity | Latest release | What it is | Applies to us |
|---|---|---|---|---|
| `Nilsen84/lunar-client-qt` | archived, last push 2023-08-01 `[WEB]` | v2.0.0 (2023-08-01) | Original Qt5 launcher, 228 stars, 91 forks | Historical only |
| `Youded-byte/lunar-client-qt` | last push 2024-02-27 `[WEB]` | v1.5.7 (2024-02-27) | Maintained Qt fork, Weave bundled | Launch recipe, classpath filters |
| `Nilsen84/lcqt2` | archived, last push 2023-08-23 `[WEB]` | v2.5.0 (2023-08-13) | CDP injector + agent | Technique only |
| `davivida661-collab/lunar-patcher` | 2026-09-07 `[WEB]` | none | lcqt2 fork with 2026 hardening | **Injector fixes** |
| `br0k3V/lcqt2` | 2025-02-01 `[WEB]` | none | lcqt2 fork | Install-path fix |
| `L1ght045/lcqt2` | 2026-04-28 `[WEB]` | none | README only | None |
| `Nilsen84/lunar-client-agents` | archived, 2022-07-20 `[WEB]` | - | Agent sources | Historical |
| `Youded-byte/youded-lunar-client-agents` | 2022-05-18 `[WEB]` | - | Compiled agents | Historical |
| `hazeytk/lcqt-agents` | 2022-03-08 `[WEB]` | - | Compiled agents | Historical |
| `MythicalLTD/LunarPlusPlus` | push 2026-07-22 `[WEB]` | v1.0.2 (2026-04-30) | app.asar patcher (ads/analytics/devtools) | Launcher patching shape |
| `IKyp0159/lunar-offline` | **v2.0.0, 2026-11-23** `[WEB]` | v2.0.0 | Full offline launcher, rewritten | **Highest-value recipe** |
| `ooTruffle/solar-tweaks-reborn` | 2026-12-15 `[WEB]` | v1.1.x | Agent + standalone launcher for current Lunar 1.8.9 | **Launch API recipe, agent** |
| `earthsworth/celestial` | Codeberg, current `[WEB]` | - | FOSS Lunar launcher (Kotlin, GPLv3) | **API-driven manifest, IPC** |
| `Weave-MC/Weave-Loader` | 2026-10-04, v1.4.1 `[WEB]` | v1.4.1 | Universal client mod loader, Lunar supported | **Agent bypass, prebake** |
| `phyroosh/LunarClient-off` | 2026-09-17 `[WEB]` | - | Offline account manager + app.asar patch | **Expiry rule, asar patch** |
| `horezmania/Lunar-Client-Offline-Account` | 2025-10-18 `[WEB]` | - | Minimal accounts.json writer | Counter-example |
| `erren282/hmcl-lunar-offline` | date not returned `[WEB]` | - | HMCL plugin that downloads Lunar via public API | **Exact API/classpath gotchas** |
| `prometheusreengineering/prometheus-minecraft` | 2026-12-20, v2.1.1 `[WEB]` | v2.1.1 | Mod loader with a Lunar patch | Mods-folder path, mixin hook |
| `koxx12-dev/LunarAntiAntiAgent` | 2024-01-02 `[WEB]` | - | Patches Lunar's agent check | Historical anti-agent |

---

## 2. Per-repo findings

### 2.1 Youded-byte/lunar-client-qt v1.5.7 (2024-02-27)

Four commits after 137's read:

- `df3b60ab` "Fix classpath and external files": filters the multiver jar list per mod loader;
  excludes the version-mapping fat jar itself (`v1_8-0.1.0-SNAPSHOT-all.jar`) from the classpath;
  excludes `argon*`; excludes `modern*` for versions below 1.16 (the `v1_2` prefix check covers
  1.20-1.25); adds `FerriteCore` to the external-file exclusion; adds `ReplayMod` to Fabric's
  external files. `[LOCAL]` (`src/util/utils.cpp`)
- `6b5d21fc` "Fix mixin jars": mixin jars are now kept for Forge/Fabric but dropped for
  OptiFine; Forge drops Sodium/Indium/Iris/Phosphor/FerriteCore mixin jars; Fabric drops
  NEU/LunatriusCore/SBA/DSM/Schematica mixin jars. `[LOCAL]`
- `4c5dabff` "Update offlinelauncher.cpp": adds `-XX:+UseStringDeduplication`. `[LOCAL]`
- `cab04d14` "Update Weave-Loader to v0.2.6": release note says Weave "now has a java agent
  detection bypass". `[WEB]`

Other recipe details in v1.5.7 `[LOCAL]` (`src/launch/offlinelauncher.cpp`):

- JVM prelude: `--add-modules jdk.naming.dns`, `--add-exports jdk.naming.dns/com.sun.jndi.dns=java.naming`,
  `-Djna.boot.library.path=<natives>`, `-Dlog4j2.formatMsgNoLookups=true`,
  `--add-opens java.base/java.io=ALL-UNNAMED`, `-Xms/-Xmx`, `-Djava.library.path=<natives>`, `-cp`.
- The child environment deliberately removes `windir` ("preventing lunar from reading your hosts
  file and executing tasklist on windows") and every `JAVA_OPTS`/`JAVA_TOOL_OPTIONS` variant.
- `--launcherVersion 3.1.3`, `--classpathDir .`, `--workingDirectory .`, working dir = multiver.
- stdout/stderr go to `~/.lunarclient/logs/launcher/renderer.log` and `main.log`.

### 2.2 lcqt2 and its forks - CDP injection fixes

Upstream is archived at `4f29af00` (2023-08-23). `br0k3V/lcqt2` (2025-02-01) fixes the launcher
path to the current per-user install:

```
- %localappdata%\Programs\launcher\Lunar Client.exe
+ %localappdata%\Programs\Lunar Client\Lunar Client.exe
```

`[LOCAL]` (`injector/src/main.rs`, commit `acd6dc8c`)

`davivida661-collab/lunar-patcher` (2026-09-07) is the only fork with real modernisation
`[LOCAL]`:

- `gui/inject/main-inject.cjs:140` filters `-XX:+DisableAttachMechanism` from the game argv.
- `:143-145` deletes `_JAVA_OPTIONS`, `JAVA_TOOL_OPTIONS`, `JDK_JAVA_OPTIONS` from the child env.
- `:147-153` splices `-javaagent:` entries before `-cp`.
- Config writes are now awaited and error-guarded; agent removal no longer mutates in place.
- `agent/.../Transformer.kt`: a failed patch logs and returns `null` instead of `exitProcess(1)`.
- The injector creates the config dir recursively and reports CDP errors with code/message.

### 2.3 IKyp0159/lunar-offline v2.0.0 (2026-11-23, full rewrite)

Launch line `[LOCAL]` (`crates/lo-launch/src/lib.rs:1-30`): heap, `JAVA_FLAGS` (the same ten
G1 flags 137 recorded), `-Dlog4j2.formatMsgNoLookups=true`, `-Dlunar.webosr.url=file:index.html`,
`-Djava.library.path=<natives>`, `-Dichor.usingIsolatedProfiles=true`,
`-Dichor.fabric.localModPath=<profiles/1.8/mods>`, `-XX:+DisableAttachMechanism`,
optional `-Dlog4j.configurationFile`, `-Dichor.logsFile`, `-cp <absolute jars>`,
`com.moonsworth.lunar.genesis.Genesis`, then `--workingDirectory .`, `--classpathDir <multiver>`,
`--ichorExternalFiles <OptiFine>`, `--ichorClassPath <names,>`, `--webosrDir`, `--texturesDir`,
`--jitDir`, `--uiDir`, `--version`, `--gameDir`, `--assetsDir`, `--assetIndex`, `--uuid`,
`--xuid "not specified"`, `--accessToken 0`, `--userProperties {}`, `--username`, `--userType legacy`,
`--versionType release`, `--installationId "not specified"`, `--width`, `--height`, `--ipcPort 0`,
optional `--fullscreen`, `--server host:port`.

Contract details `[LOCAL]`:

- `COMMON_JARS` is exactly eight: `lunar-platform-mappings-v26_2.jar`,
  `optifine-0.1.0-SNAPSHOT-all.jar`, `common-...-nomappings.jar`, `legacy-...-nomappings.jar`,
  `modern-...-nomappings.jar`, `lunar-lang.jar`, `genesis-...-all.jar`, `lunar.jar`; the
  per-version mapping jar goes first (`lo-detect/src/lib.rs:38-67,326-332`).
- JRE preference is `jre17 > jre21 > jre25 > other`, then `JAVA_HOME`; it accepts `java.exe` only
  if no `javaw.exe` exists (`lo-detect/src/lib.rs:106-224`).
- Natives: first directory with `lwjgl64.dll` **and** `resources/`, else first with the DLL
  (`lo-detect/src/lib.rs:258-282`).
- UI: newest `<ui>/<sha1>` with `index.html` and `static/index.js`; the `ui/` parent never
  qualifies (`lo-detect/src/lib.rs:290-320`).
- Accounts (`crates/lo-accounts/src/lib.rs`): additive swap; `swap.pending` written before
  `accounts.json`; original backed up once; restore merges and keeps a newer real login; several
  concurrent game sessions are tracked; every write is temp + `sync_all` + rename with retries
  for Windows locks (`lo-paths/src/lib.rs:322-377`).
- Supervisor (`lo-launch/src/supervisor.rs`): tails the log from byte 0, parses
  `Loaded N baked classes`, `[LC] Setting user:`, `Invalid session`, missing artifact
  exceptions; warns once after 45 s without a window; `CREATE_NO_WINDOW`.
- JVM validation (`crates/lo-jvm/src/lib.rs`): blocks `-Djava.library.path`, `-Dlunar.*`,
  `-Dichor.*`, `-Dwebosr*`, `-Xbootclasspath*`; asks confirmation for `-cp`, `-jar`,
  `-javaagent`; `java <flags> -version` probe with timeout.

### 2.4 ooTruffle/solar-tweaks-reborn (2026-12-15)

The launcher reproduces Lunar launcher 3.8.7 `K6e()/HQe()/VQe()`, verified against the launch
API rather than a hardcoded argv `[LOCAL]` (`launcher/src/{GameLauncher,Lunar}.cs`):

- `POST https://api.lunarclientprod.com/launcher/launch` with `installation_id`, `os`,
  `os_release`, `arch`, `launcher_version`, `version`, `branch`, `args`, `module`, `profile`.
- Manifest fields: `launchTypeData.{mainClass,artifacts[]}`, `jre.{extraArguments,folderChecksum,
  executablePathInArchive,download.url/fallbackUrl}`, `ui.{sourceSha1,sourceUrl,assets}`,
  `textures.{indexUrl,indexSha1,baseUrl}`, `canaryToken`.
- Natives dir name is `sha1(sorted "name:sha1" over NATIVES artifacts)[:16]`.
- UI dir is `ui/<ui.sourceSha1>` with a `.sha1` marker file.
- Artifacts are verified by SHA-1 against the manifest and re-downloaded from the CDN; textures
  and UI assets use the indexed downloader (`path sha1 size mtime` lines).
- Program args include `--launcherVersion`, `--launcherFeatureFlags {"enabled":[],"disabled":[]}`,
  `--installationId`, `--overwolfMuid`, `--sentryTraceId`, `--launchId`, `--canaryToken`,
  `--texturesDir`, `--uiDir`, `--webosrDir`, `--ipcPort <real port>` and
  `--fullscreen true` (key/value pair, unlike lunar-offline's bare flag - a discrepancy to test).
- JVM args include manifest `jre.extraArguments`, `-Dlunar.dataDir`, `-Dichor.fabric.localModPath`,
  `-Dlog4j.configurationFile`, `-Dichor.logsFile`, `-Dichor.usingIsolatedProfiles=true`,
  `-XX:-CreateCoredumpOnCrash`, `-XX:-CreateMinidumpOnCrash`; when attach is disabled it adds
  `-XX:+DisableAttachMechanism` **and** sets the three env vars to it.
- `INST_*` env vars are exported and `${INST_...}` is substituted in JVM args.
- The game IPC server tries 28190..28219, validates the `lc-handshake` protobuf
  (`launchId=1, processId=2, installationId=3`) and closes with 4401 on mismatch. `[LOCAL]`
  (`launcher/src/IpcServer.cs:1-120`)

### 2.5 earthsworth/celestial (Codeberg, current)

A complete Kotlin/Swing launcher. Relevant pieces `[LOCAL]`
(`src/main/kotlin/org/cubewhy/celestial/...`):

- `LunarApiClient.launchVersion` posts to `/launcher/launch` with
  `"launch_type": "OFFLINE"`, `canary_preference: OPT_IN`, fake installation/overwolf ids,
  `os` = platform js name, `arch`, spoofed `launcher_version`.
- `LunarApiClient.getDefaultJvmArgs` takes `jre.extraArguments` from the response and rewrites
  `-Dichor.filteredGenesisSentries=...` to `.*` (blocks Sentry), then appends
  `-Djava.library.path=natives`.
- `LaunchCommand.generateCommand` passes `--canaryToken control`, `--launchId <uuid>`,
  `--launcherVersion <spoof>`, `--hwid PUBLIC-HWID`, `--installationId INSTALLATION-ID`,
  `--uiDir <installation>/ui`, `--texturesDir textures`, `--workingDirectory <installation>`,
  `--classpathDir <installation>`, `--ipcPort`.
- `GameWebsocketServer` on 28190 implements `lunarclient.gameipc.auth.v1.AuthService`
  (including `RefreshAccount`) and answers `OpenMicrosoftPopup`, `OpenUrl`,
  `CheckPendingPromotion`.
- The legacy auth server on **28189** is deprecated: "Moonsworth changed its auth method since
  2024/4" (`game/AuthServer.kt:32-33`).

### 2.6 Weave-MC/Weave-Loader v1.4.1

Lunar is a first-class supported client `[WEB]` (README) and the loader handles it specially
`[LOCAL]`:

- `Agent.kt:51-58` - `MinecraftClient.LUNAR -> System.setProperty("ichor.prebakeClasses", "false")`
  ("Prevent ichor prebake").
- `ArgumentSanitizer.kt` - retransforms `sun/management/RuntimeImpl`, rewrites
  `getInputArguments()` to drop every string containing `javaagent`, then removes the
  transformer. Its own JVM args are hidden from Lunar's check.
- Mods load from `~/.weave/mods` (`weave.mods.directory`, `weave.mods.override`).

### 2.7 LunarClient-off (2026-09-17) and horezmania (2025-10-18)

`LunarClient-off` patches Lunar's Electron `main.js` inside `app.asar` so the launcher itself
accepts an offline account `[LOCAL]` (`lunar_offline_manager.py:418-444`):

```
invalid:!e.refreshToken
  -> invalid:!e.refreshToken&&!e.accessToken?.startsWith(`offline`)
...
if(r.accessToken?.startsWith(`offline`)){ ... Ea(`account.guest`,!1); ... return; }
try{ nV.info(`Validating account ${r.minecraftProfile.name} owns Minecraft...`);
...
XV=async(e,t)=>{ ... if(e.accessToken?.startsWith(`offline`))return`offline-jwt`; ...
...
async refreshAccountInternal(e){ if(e.accessToken?.startsWith(`offline`)){ ... refreshed locally ... } ...
```

Its account entry is `localId = "offline_"+sha256(username)[:12]`, `accessToken = "offline_token_<id>"`,
`refreshToken = "offline_refresh_<id>"`, `type: "Xbox"`, `legacy: false`, `persistent: true`, with a
Mojang-fetched skin UUID when available. The expiry comment is the important part `[LOCAL]`
(`:98-108`): the launcher needs `now < expiresAt`; `lunar.jar` needs `expiresAt <= now + 14 days`
or it marks the account invalid and deletes it; seven days is chosen.

`horezmania` writes a single legacy entry with `accessTokenExpiresAt: 2050-...` `[LOCAL]`
(`offline_mode.py:10-31`). By the rule above that should be rejected by current `lunar.jar`
`[INFERRED]` - useful only as a "what not to do" data point.

### 2.8 erren282/hmcl-lunar-offline

The README is the most precise list of Genesis argument gotchas found anywhere `[WEB]`:

- Version metadata: `GET /launcher/metadata/versions/lunar`; artifacts:
  `POST /launcher/launch`. Both are public and need no account.
- `os` must be `win32`; `windows` gets `NO_JRE_FOUND`.
- `--ichorClassPath` / `--ichorExternalFiles` entries must be file **names**; Genesis compares
  with `Path.getFileName()`. Absolute paths silently defeat the external-file whitelist.
- Do not merge vanilla `libraries` into the classpath: gson 2.2.4 / guava 17 shadow Lunar's
  shaded versions and the client thread throws `NoSuchMethodError`.
- Lunar's own jars must precede `libraries/` on the classpath (commons-io 2.5 vs shaded
  `BoundedInputStream.getCount()`).
- `versions.conf` declares Lunar's runtime libs (fastutil 8.5.6, netty 4.1.16, log4j 2.22.1).
- `javaVersion` must be declared (Java 21 for modern versions) or `--add-modules` crashes.
- Remove Lunar's manifest GC flags when the launcher adds its own ("Multiple garbage collectors
  selected").
- `-cp ${classpath}` is mandatory or `ClassNotFoundException: ...genesis.Genesis`.

### 2.9 Prometheus and the mods folder

`prometheus-minecraft` v2.1.1 (2026-12-20) installs its loader jar into Lunar's per-version mods
folder, e.g. `~/.lunarclient/profiles/1.21/mods/fabric-1.21.11/`, and the `minecraft-lunar`
patch supports every Forge/Fabric version Lunar ships `[WEB]`. It hooks Fabric's language
adapter/`preLaunch` and Forge/ModLauncher. Not a launch-recipe change for us, but it confirms
the per-profile mods path and that Lunar's Fabric versions run a real Fabric loader under Ichor.

### 2.10 Anti-agent and attach notes

- `Youded-byte/lunar-client-qt` issue #24 (2024-01-17): Lunar v2.12.5+ kills the game with
  "We have detected you are using a third party modification" when it detects patching. `[WEB]`
- `TheDarkSword/DarkClient` issue #1 (2025-06-18, closed 2026-05-20): "lunar client adds the flag
  `-XX:+DisableAttachMechanism`, this completely blocks the client from injecting to it". The
  workaround is launching without the flag; `cubewhy` points at Celestial Launcher. `[WEB]`
- Lutris' Lunar page instructs adding `LunarAntiAgent.jar` under the agents tab, from
  `BrandowLucas/lcqt2-Arch` release `fix` (`LunarAntiAntiAgent.jar`). `[WEB]`
- `koxx12-dev/LunarAntiAntiAgent` last changed 2024-01-02; it patched Lunar's agent check, and
  its issue tracker is full of "agent doesn't work after update" reports. `[WEB]`
- `SlxrddTV/UmbraWeave-loader` README describes killing the running Lunar JVM and relaunching it
  with `-javaagent` while "stripping DisableAttachMechanism automatically". `[WEB]`

---

## 3. Wider web sweep, what is new vs 137

- **Reddit r/minecraftclients** (2025+): "LCQT has been outdated for quite a while. I recommend
  using Celestial or Weave in order to use agents or as a 3rd party Lunar Launcher." A 2026-09-17
  post advertises `phyroosh/LunarClient-off` for playing without an official account. `[WEB]`
- **Hypixel forums**: JVM args are commonly injected through `JAVA_TOOL_OPTIONS`; one thread
  lists GraalVM args including `-XX:+DisableAttachMechanism`. `[WEB]`
- **Gaming StackExchange** (2024-02-09): the launcher needs internet but the game runs offline
  once logged in; no working bypass in the answers. `[WEB]`
- **Lunar forums**: Lunar calls third-party "offline" clients pirated code and untrustworthy;
  Lunar's support article for interference tells users to delete `accounts.json` and re-login.
  `[WEB]`
- **Lutris**: Lunar QT 1.5.7 instructions include manually editing `accounts.json` in the Wine
  prefix and the `LunarAntiAgent.jar` workaround. `[WEB]`
- **Gists**: `Scherso`'s `lunar.sh` (2024-12) is an old-style hand-built command
  (`lunar-lang.jar:lunar-emote.jar:lunar.jar:optifine...`, `--ichorClassPath` with full jar
  names, agent via `-javaagent`); `AnotherPillow`'s "How to open multiple lunars at once"
  documents lli (`Nilsen84/lunar-launcher-inject`) plus DevTools breakpoints to clone the launch
  state; `SalemSanctuary`'s gist is a Genesis log showing per-profile mod path resolution. `[WEB]`
- **Codeberg**: Celestial and its bootstrap live there; GitHub's copy was DMCA'd. `[WEB]`
- **DMCA**: `github/dmca/2025/04/2025-04-28-moonsworth.md` claims the entire `earthsworth/celestial`
  repository infringes Lunar's copyright. `[WEB]`
- **Lunar changelog**: launcher v3.8.7 (2026-12-11) adds profile sharing, playtime/sorting, GPU
  and process-priority controls, and - directly relevant - `${INST_DIR}`/`${INST_MC_VERSION}`
  variables in JVM arguments. `[WEB]`

---

## 4. Top-10 fixes we can adopt, ranked

Paths are in this repo. Each entry names the exact change and what it does to 137.

### 1. Baked-class count health check

- Source: `IKyp0159/lunar-offline` v2.0.0 `[LOCAL]` (`crates/lo-launch/src/lib.rs:54-56`,
  `supervisor.rs:326-365`).
- Our file: `crates/ojbs-launch/src/genesis.rs` (log/supervisor section).
- Change: add
  ```rust
  pub const EXPECTED_BAKED_CLASSES: u32 = 19_039;
  pub const VANILLA_BAKED_CLASSES: u32 = 4_389;
  ```
  and in the Genesis output watcher, parse `baked classes` (word before the phrase is the
  number), warn once when `classes < EXPECTED_BAKED_CLASSES`, with the two known values named.
- Why: it is an exact, cheap discriminator between "Lunar classpath" and "Genesis silently
  booted vanilla". It catches the most common multiver mis-assembly instantly.
- 137 relation: new; 137 documented the classpath order but had no runtime check.

### 2. Conditional attach disable and environment strip

- Source: `davivida661-collab/lunar-patcher` `[LOCAL]` (`main-inject.cjs:140-145`), Weave/DarkClient
  issue notes `[WEB]`.
- Our file: `crates/ojbs-launch/src/genesis.rs:876` (the hardcoded
  `-XX:+DisableAttachMechanism`) and the spawn site (`TrackedChild`).
- Change: only push the flag when no agent/debug path is requested (e.g.
  `if req.agent_path.is_none() && !req.allow_attach { ... }`), and on the child command call
  `.env_remove("_JAVA_OPTIONS").env_remove("JAVA_TOOL_OPTIONS").env_remove("JDK_JAVA_OPTIONS")`
  (optionally `windir`, as lunar-client-qt does, if we want Lunar's process/hosts probes to fail).
- Why: the attach mechanism is what blocks jcmd/JVMTI attach and many agent workflows; stale
  `JAVA_TOOL_OPTIONS` can also inject flags we did not plan.
- 137 relation: updates 137's "official recipe includes `-XX:+DisableAttachMechanism`" - it is
  still the official default, but the maintained forks deliberately remove it for injection.

### 3. Hide agent arguments from `RuntimeMXBean.getInputArguments()`

- Source: `Weave-MC/Weave-Loader` `[LOCAL]` (`ArgumentSanitizer.kt:10-60`).
- Our file: `crates/ojbs-agent/src/transformer.rs` (a built-in transform) or a Java-side rule in
  `java/ojbs-helper`.
- Change: retransform `sun/management/RuntimeImpl` (`canRetransform=true`), rewrite
  `getInputArguments()` to return a `new ArrayList<String>` containing every original element
  except strings containing `javaagent` (extend to `agentpath` for our JVMTI case), then remove
  the transformer.
- Why: Lunar's agent check reads the JVM input arguments; this is the documented bypass and it
  is small enough to verify with the existing dry-run harness.
- 137 relation: new; 137 only recorded that lcqt2's agent patches Lunar internals.

### 4. Disable Ichor prebake while an agent is active

- Source: `Weave-MC/Weave-Loader` `[LOCAL]` (`Agent.kt:51-58`).
- Our file: `crates/ojbs-launch/src/genesis.rs` (argument block, near line 871).
- Change: when `req.agent_path.is_some()` or weave mods are enabled, push
  `-Dichor.prebakeClasses=false`.
- Why: Ichor prebakes classes into bake caches before the agent can transform them; without
  this the agent silently patches nothing.
- 137 relation: new; 137 did not mention prebake.

### 5. Build the classpath and JVM args from Lunar's launch manifest

- Source: `earthsworth/celestial` `[LOCAL]` (`LunarApiClient.kt:72-90,129-141`) and
  `ooTruffle/solar-tweaks-reborn` `[LOCAL]` (`Lunar.cs:250-285`).
- Our files: `crates/ojbs-launch/src/version.rs` (manifest/version discovery) and
  `crates/ojbs-launch/src/download.rs`; `genesis.rs::discover_for` consumes the result.
- Change: POST `https://api.lunarclientprod.com/launcher/launch` with
  `{"installation_id": "<uuid>", "os": "win32", "os_release": "<ver>", "arch": "x64",
  "launcher_version": "<spoof>", "version": "1.8.9", "branch": "master", "module": "<module>",
  "launch_type": "OFFLINE", "canary_preference": "OPT_IN", "args": []}`, then read
  `launchTypeData.artifacts[]` (`CLASS_PATH`/`EXTERNAL_FILE`/`NATIVES`/`JAVAAGENT`),
  `jre.extraArguments`, `ui.sourceSha1`, `textures.*`. Keep the current filename table as a
  fallback when the API is unreachable.
- Why: it removes the hand-maintained jar list, gets the real natives hash and UI dir, and
  surfaces new artifacts (e.g. `JAVAAGENT`) automatically. `os` must be `win32`.
- 137 relation: **contradicts** 137's summary "Nothing in the ecosystem downloads or repairs
  Lunar; every project assumes the official launcher ran once" - current projects do exactly
  that through the public API.

### 6. Use manifest JVM args and neutralise the Sentry filter

- Source: `earthsworth/celestial` `[LOCAL]` (`LunarApiClient.kt:129-141`).
- Our file: `crates/ojbs-launch/src/genesis.rs:84-95` (`GENESIS_JAVA_FLAGS`) and `:855-903`.
- Change: append the manifest's `jre.extraArguments` after our fixed flags, but rewrite any
  `-Dichor.filteredGenesisSentries=...` to `-Dichor.filteredGenesisSentries=.*`.
- Why: Lunar's own JRE args are version-specific (GC flags, module opens); hardcoding them drifts.
  The Sentry rewrite blocks crash-report upload in the same move.
- 137 relation: extends 137's fixed G1 flag set; the ten flags remain the fallback.

### 7. Harden the accounts swap: expiry window, merge, multi-session

- Source: `IKyp0159/lunar-offline` v2.0.0 `[LOCAL]` (`crates/lo-accounts/src/lib.rs`,
  `crates/lo-paths/src/lib.rs:322-377`) and `phyroosh/LunarClient-off` `[LOCAL]`
  (`lunar_offline_manager.py:98-108`).
- Our files: `crates/ojbs-launch/src/genesis.rs` (`AccountsSwap`, `OFFLINE_EXPIRES_AT`) and
  `crates/ojbs-launch/src/accounts_flow.rs`.
- Change:
  - write `accessTokenExpiresAt` = now + 7 days (never 1970, never > 14 days);
  - write `swap.pending` before touching `accounts.json`, keep the original backup once,
    restore by merging (newest real session wins, drop only the temporary offline id);
  - write atomically (temp + `sync_all` + rename with retries);
  - track several live sessions in the marker so closing one game does not restore while
    another runs.
- Why: `lunar.jar` deletes entries whose expiry is more than 14 days out, and the launcher
  rejects expired ones; a crash mid-swap currently risks the user's real accounts.
- 137 relation: updates 137's single `legacy` entry model (`accessToken: "0"`, expiry epoch).

### 8. Launcher-level offline bypass in `app.asar` (alternative path)

- Source: `phyroosh/LunarClient-off` `[LOCAL]` (`lunar_offline_manager.py:418-444,606-650`).
- Our file: `crates/ojbs-launch/src/packaging.rs` (launcher patch/package step), or a new
  module beside it.
- Change: patch `dist-electron/electron/main.js` inside `app.asar` with the four replacements
  quoted in §2.7 (invalid-flag check, `initAuthInternal` short-circuit,
  `offline-jwt` token, local refresh), preserving the ASAR pickle header and unpacked entries
  (the script's `update_asar_file` is a working reference), with an `app.asar.bak`.
- Why: it lets Lunar's own launcher accept an offline account, instead of racing it over
  `accounts.json`; combined with the 7-day expiry it is stable across restarts.
- 137 relation: new; 137 only described offline auth as an accounts.json swap.

### 9. Validate user-supplied JVM args by ownership

- Source: `IKyp0159/lunar-offline` v2.0.0 `[LOCAL]` (`crates/lo-jvm/src/lib.rs:413-486`).
- Our files: `crates/ojbs-launch/src/genesis.rs:903` (`extra_jvm_args`) and
  `crates/ojbs-launch/src/launch.rs:1386` (`merge_jvm_args`).
- Change: before extending the argv, reject `-Djava.library.path=*`, `-Dlunar.*`, `-Dichor.*`,
  `-Dwebosr*`, `-Xbootclasspath*`; require explicit confirmation for `-cp`, `-jar`,
  `-javaagent:*`; reject bare tokens that look like a main class; cap length and reject control
  characters.
- Why: one bad `-Dichor.*` or `-cp` silently changes what runs; this keeps a user flag from
  breaking a working Genesis launch.
- 137 relation: new.

### 10. Session health beyond the class count

- Source: `IKyp0159/lunar-offline` v2.0.0 `[LOCAL]` (`supervisor.rs:298-351`,
  `lo-launch/src/lib.rs:417-498`).
- Our file: `crates/ojbs-launch/src/genesis.rs` (watcher/health state).
- Change: parse `[LC] Setting user: <name>` and compare against the requested nick (warn
  `WrongUser`), detect `Invalid session` (premium server), warn once after 45 s without a
  window, and refuse to start while `Lunar Client.exe` is running (it rewrites
  `accounts.json`).
- Why: these are the four failure modes that look like "launcher worked" but end in a wrong
  account or a lost session; each has an exact log signature.
- 137 relation: new.

Runner-up: `--ipcPort` in the 28190..28219 range with the installation-id check and close code
4401 (already partly in `crates/ojbs-launch/src/game_ipc`), and `--fullscreen` as a bare flag vs
`--fullscreen true` (our `genesis.rs:832` sends bare; solar sends the pair - verify against the
current Genesis before changing).

---

## 5. Contradictions and updates to 137

1. **"Nothing in the ecosystem downloads or repairs Lunar"** - no longer true.
   `solar-tweaks-reborn`, Celestial and the HMCL plugin all call Lunar's public launch API to
   fetch manifests and download artifacts from the CDN. `[LOCAL]`/`[WEB]`
2. **Inventory** - 137 missed Celestial, Solar Tweaks Reborn, Weave-Loader as a Lunar-capable
   loader, `LunarClient-off`, `hmcl-lunar-offline` and the `davivida661` lcqt2 fork.
3. **Accounts** - 137's `legacy`/`accessToken: "0"` entry still boots the game, but the expiry
   window (7 days, hard cap 14) and the merge/backup protocol are new and matter for not losing
   a user's real accounts.
4. **Classpath** - 137's order is confirmed again by v2.0.0: per-version mapping first, eight
   common jars, `lunar.jar` last. Entries in `--ichorClassPath` must be bare names.
5. **Natives** - confirmed `natives/<hash>` must contain `lwjgl64.dll` and `resources/`.
6. **UI dir** - confirmed the requirement is `index.html` at the root of `--uiDir`;
   `ui/<sha1>` is the official layout, but a launcher that unzips into `ui/` also works
   (Celestial). Our `select_ui_dir` already prefers `<ui>/<sha1>`.
7. **lcqt2** - the CDP technique is unchanged, but the current install path is
   `%localappdata%\Programs\Lunar Client\Lunar Client.exe` and the fork strips the attach flag.
8. **JRE** - 137's `jre17` preference is confirmed by v2.0.0's ranking; HMCL notes modern Lunar
   versions need Java 21 for `--add-modules`, which is why the ranking includes jre21/jre25.

---

## 6. Negative findings and coverage limits

- `Nilsen84/lcqt2`, `Nilsen84/lunar-client-agents` and `Nilsen84/lunar-client-qt` are archived;
  no fixes after 2023 `[WEB]`.
- `hazeytk/lcqt-agents` and `Youded-byte/youded-lunar-client-agents` have no commits after
  2022/2022 `[WEB]`.
- `ayhamn2023-sketch/lunar-client-qt`'s 2026-12-01 push is a README-only commit `[WEB]`.
- `L1ght045/lcqt2`'s 2026-04-28 push is a README-only commit `[WEB]`.
- `LunarPlusPlus` has no new code since 2026-04-30; its 2026-07-22 push is repository metadata
  `[WEB]` (no commits after v1.0.2 were returned).
- X/Twitter and Discord were not readable without authentication; nothing from them is
  claimed here. `[INFERRED]` coverage limit.
- GitHub's unauthenticated API rate limit was hit mid-sweep (HTTP 403 on a few repo lookups);
  those entries were completed from web search instead. `[WEB]`
- `earthsworth/celestial-launcher` on GitHub returns HTTP 451 (DMCA); only Codeberg has the
  source. Treat GitHub-only mirrors of Lunar launchers as unstable. `[WEB]`
