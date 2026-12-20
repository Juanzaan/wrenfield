# 137 - lunar-client-qt and the Lunar offline-launch ecosystem

Status: research note, 2026-12-19. Scope: the `lunar-client-qt` project family, its launch
recipe for Lunar Client, related offline-launch and agent projects, and what their startup
sequence does (and does not) solve for our `Boot.java` Lunar-host path.

Tagging: `[LOCAL]` = read directly from a cloned artifact in this session (path cited),
`[WEB]` = GitHub search/API metadata, `[INFERRED]` = reasoned from evidence, not directly read.

Sources used (all cloned read-only into `%TEMP%\swarm\lcqt\`, nothing executed):

- `Nilsen84/lunar-client-qt` (archived, GPL-3.0) and `Youded-byte/lunar-client-qt` (fork, GPL-3.0)
- `Nilsen84/lcqt2` (rewrite, ALL RIGHTS RESERVED)
- `IKyp0159/lunar-offline` (MIT) - the most complete Genesis launch recipe
- `Nilsen84/lunar-client-agents` (GPL-3.0), `Youded-byte/youded-lunar-client-agents` (GPL-2.0),
  `hazeytk/lcqt-agents` (no license)
- `curxxed-mc/lunar-agent` (no license; moved to `curxxed-mc/mod-agent`)
- `MythicalLTD/LunarPlusPlus` (MIT)

---

## 0. Executive summary

- The canonical project is `Nilsen84/lunar-client-qt`, a Qt/C++ launcher for Lunar Client,
  GPL-3.0, archived after Lunar's C&D; the maintained fork is `Youded-byte/lunar-client-qt`,
  and the rewrite is `Nilsen84/lcqt2`. `[WEB]`
- None of them reimplement Lunar's boot: they run the Lunar runtime the official launcher
  installed, entering at `com.moonsworth.lunar.genesis.Genesis` with `--ichorClassPath` /
  `--ichorExternalFiles`. `[LOCAL]` (`lunar-client-qt/src/launch/offlinelauncher.cpp:96-110`)
- The most precise recipe is `lunar-offline`: it reproduces the current official launcher's
  argv argument by argument, including classpath order, JVM flags, natives, WebOSR dirs and
  the `accounts.json` offline-account swap. `[LOCAL]` (`lunar-offline/crates/lo-launch/src/lib.rs`)
- Classpath contract: the version mapping jar first, eight common jars in fixed order, and
  `lunar.jar` last. `--ichorClassPath` carries bare jar names; `-cp` carries absolute paths.
  `[LOCAL]` (`lo-detect/src/lib.rs:56-67`, `lo-launch/src/lib.rs:279-286`)
- The official launcher runs 1.8.9 on `jre17`; 1.7.10/1.8.9 share `profiles/1.8`. `[LOCAL]`
  (`lo-detect/src/lib.rs:106-117`, `:86-92`)
- WebOSR resources are `natives/<hash>/resources/` (needs `icudt67l.dat`), the UI bundle is
  `~/.lunarclient/ui/<sha1>/index.html`, and entry is `-Dlunar.webosr.url=file:index.html`. `[LOCAL]`
- Offline auth is a `legacy` entry with `accessToken: "0"` in
  `~/.lunarclient/settings/game/accounts.json`, plus `--accessToken 0`. `[LOCAL]`
- `lcqt2` does not launch the game: it injects a patch into Lunar's Electron launcher through
  the Node inspector, and its Java agent patches the game at runtime. `[LOCAL]`
- Its `ClassloaderPatch` confirms Lunar's game classloader is a `ClassLoader` /
  `URLClassLoader` subtype. `[LOCAL]` (`lcqt2/agent/.../ClassloaderPatch.kt:18-20`)
- For our three blockers: the Ultralight Resource Directory is directly addressed by the
  recipe; the GuiScreen adapter is the Ichor remapping problem, still not solved for us; the
  Managers map is not solved, because the recipe avoids it by running the real Genesis
  pipeline instead of hosting Lunar inside a foreign game. `[INFERRED]`
- Nothing in the ecosystem downloads or repairs Lunar; every project assumes the official
  launcher ran at least once. `[LOCAL]` (code reads `~/.lunarclient` only)

---

## 1. Repository inventory

| Repo | License | Language | State | What it is | Usefulness here |
|---|---|---|---|---|---|
| `Nilsen84/lunar-client-qt` | GPL-3.0 | C++ / Qt5 | archived | Launches Lunar's installed runtime, manages agents, cosmetics unlock, memory, server join | High - historical launch recipe |
| `Youded-byte/lunar-client-qt` | GPL-3.0 | C++ / Qt5-Qt6 | active | Fork: Weave mods, helper programs, log capture, per-version artifact filtering | High - current recipe |
| `Nilsen84/lcqt2` | ALL RIGHTS RESERVED | Rust + Kotlin + Svelte | active-ish | Launcher injection (CDP) + Java agent patches | Medium - technique only |
| `IKyp0159/lunar-offline` | MIT | Rust / Tauri | active | Offline launcher; exact official Genesis argv | Very high - the reference command |
| `Nilsen84/lunar-client-agents` | GPL-3.0 | Java | active | Sources of LunarEnable, StaffEnable, CrackedAccount, HitDelayFix, etc. | Medium - Lunar internals |
| `Youded-byte/youded-lunar-client-agents` | GPL-2.0 | Java (jars) | active | Compiled agent jars | Low - binary only |
| `hazeytk/lcqt-agents` | none found | Java (jars) | - | Compiled agent jars only | Low - binary only, no license |
| `curxxed-mc/lunar-agent` | none found | Java | moved | Runtime mod injection into Lunar 1.8.9, mapping remap, Ichor registrar | Medium - Ichor classloading |
| `MythicalLTD/LunarPlusPlus` | MIT | Tauri + Svelte | active | Patches Lunar's `app.asar` (ads, analytics, devtools) | Low - launcher patching |
| `BrandowLucas/lcqt2-Arch` | none found | packaging | archived | Arch package for LCQT2 | None |

`LunarQoL` returned no GitHub repositories. `lunar-plus` search hits are unrelated except
`prometheusreengineering/minecraft-lunar` (AGPL-3.0, cosmetic unlock patch) and
`Zyhloh/NoMoreLunarPlus` (MIT, launcher ad removal). `[WEB]`

---

## 2. Architecture of lunar-client-qt

Qt5 desktop launcher, no downloader, no auth server, no classloading of its own. It is a
process builder around Lunar's own installed files.

- Entry: `QApplication` + `MainWindow` (`lunar-client-qt/src/main.cpp:5-11`).
- UI: version combo, three launch buttons (with cosmetics, without, default), agents page,
  configuration page, Minecraft dir page (`src/gui/mainwindow.cpp:56-79`).
- Paths: Lunar root is hard-coded to `~/.lunarclient` (`src/util/fs.cpp:26-28`); the game dir
  is `%APPDATA%/.minecraft` on Windows (`:30-42`).
- Version discovery: file names in `~/.lunarclient/offline/multiver` containing `v1_` are
  parsed back to dotted versions (`src/util/utils.cpp:42-68`).
- Config: JSON at `%APPDATA%/lunar-client-qt/settings.json`; version, memory, custom JRE,
  JVM args, agents, window size (`src/config/config.cpp:13-140`).
- Launch: `OfflineLauncher::launch` (section 3.1). The name "offline" is about the Lunar
  launcher's auth, not about the game: it starts the same Genesis runtime.

The Youded fork keeps the shape and adds Weave mod loader support, helper-program launching,
stdout/stderr capture into `~/.lunarclient/logs/launcher/{renderer,main}.log`, per-version and
per-modloader artifact filtering, and a `--nogui` CLI. `[LOCAL]`
(`lunar-client-qt-yd/README.md:20-45`, `src/launch/offlinelauncher.cpp:117-129`)

---

## 3. The launch recipe

### 3.1 lunar-client-qt v1 (historical)

`lunar-client-qt/src/launch/offlinelauncher.cpp:49-133`:

```cpp
QString workingDir = FS::combinePaths(FS::lunarDirectory(), "offline", "multiver");
process.setWorkingDirectory(workingDir);
QString natives = FS::combinePaths(workingDir, "natives");
FS::clearDirectory(natives);
auto [cp, externalFiles, nativesZip] = gatherLaunchFiles(workingDir);
QuaZip zip(nativesZip);
JlCompress::extractDir(zip, natives);
...
"-Djna.boot.library.path=natives",
"-Dlog4j2.formatMsgNoLookups=true",
"--add-modules", "jdk.naming.dns",
"--add-exports", "jdk.naming.dns/com.sun.jndi.dns=java.naming",
"--add-opens", "java.base/java.io=ALL-UNNAMED",
"-Djava.library.path=natives",
"-cp", cp.join(QDir::listSeparator())
...
"com.moonsworth.lunar.genesis.Genesis",
"--version", config.gameVersion,
"--accessToken", "0",
"--assetIndex", Utils::getAssetsIndex(config.gameVersion),
"--userProperties", "{}",
"--gameDir", ...,
"--launcherVersion", "2.12.7",
"--width", ..., "--height", ...,
"--workingDirectory", ".", "--classpathDir", ".",
"--ichorClassPath", cp.join(','),
"--ichorExternalFiles", externalFiles.join(',')
```

Details that matter:

- Classpath = every file in `multiver` except `OptiFine*` and the natives zip
  (`:23-47`). `OptiFine_v1_8.jar` is handed to `--ichorExternalFiles` instead.
- Natives zip = the `*natives*.zip` in `multiver`; extracted into `multiver/natives`.
- JVM selection: newest JRE under `~/.lunarclient/jre/*/*/bin/javaw.exe`, but 1.7/1.8/1.12
  prefer major version 16 when present (`:180-195`).
- `windir` is removed from the environment "preventing lunar from reading your hosts file and
  executing tasklist on windows" (`:120-125`). This is Lunar-side behaviour worth knowing.
- `--launcherVersion 2.12.7` is hard-coded; cosmetics textures come from
  `~/.lunarclient/textures` when cosmetics are not OFF (`:112-113`).

### 3.2 lunar-offline (current official launcher replica)

`lunar-offline/crates/lo-launch/src/lib.rs:4-26` documents the full command; `:258-382`
builds it. This is the most complete public recipe, and its shape agrees with 3.1 on the
entry class, Ichor arguments, natives and textures dir, which is independent corroboration.

JVM prelude (in order):

```text
-Xms<MB>M -Xmx<MB>M <JAVA_FLAGS>
-Dlog4j2.formatMsgNoLookups=true
-Dlunar.webosr.url=file:index.html
-Djava.library.path=<multiver>/natives/<hash>
-Dichor.usingIsolatedProfiles=true
-Dichor.fabric.localModPath=<~/.lunarclient/profiles/1.8/mods>
-XX:+DisableAttachMechanism
[-Dlog4j.configurationFile=<profiles/1.8/logs/config.xml>]
-Dichor.logsFile=<profiles/1.8/logs/ichor-boot.log>
-cp <absolute jars joined by ';'>
com.moonsworth.lunar.genesis.Genesis
```

`JAVA_FLAGS` (`lo-detect/src/lib.rs:70-81`): `-XX:+UnlockExperimentalVMOptions -XX:+UseG1GC
-XX:G1NewSizePercent=20 -XX:G1ReservePercent=20 -XX:MaxGCPauseMillis=50
-XX:G1HeapRegionSize=32M -XX:+DisableExplicitGC -XX:+ParallelRefProcEnabled
-XX:+UseStringDeduplication -XX:+OptimizeStringConcat`.

Classpath (`lo-detect/src/lib.rs:39-67`, `:326-332`), version jar first and `lunar.jar` last:

```text
lunar-platform-mappings-v1_8.jar      (version-specific, first)
optifine-0.1.0-SNAPSHOT-all.jar
common-0.1.0-SNAPSHOT-all-nomappings.jar
legacy-0.1.0-SNAPSHOT-all-nomappings.jar
modern-0.1.0-SNAPSHOT-all-nomappings.jar
lunar-lang.jar
genesis-0.1.0-SNAPSHOT-all.jar
lunar.jar                            (always last)
```

plus `lunar-platform-mappings-v26_2.jar` in the common list when present.

Genesis arguments (`lo-launch/src/lib.rs:315-382`), in order:

```text
--workingDirectory .                    --classpathDir <multiver>
--ichorExternalFiles OptiFine_v1_8.jar   --ichorClassPath <names joined by ','>
--webosrDir <natives>                    --texturesDir <~/.lunarclient/textures>
--jitDir <~/.lunarclient/jit>            --uiDir <~/.lunarclient/ui/<sha1>>
--version 1.8                           --gameDir %APPDATA%/.minecraft
--assetsDir %APPDATA%/.minecraft/assets  --assetIndex 1.8
--uuid <offline uuid>                    --xuid "not specified"
--accessToken 0                         --userProperties {}
--username <nick>                       --userType legacy
--versionType release                   --installationId "not specified"
--width 1280 --height 720 --ipcPort 0
[--fullscreen] [--server host:port]
```

Version table (`lo-detect/src/lib.rs:39-54`): 1.8.9 -> subversion `1.8`, mapping
`lunar-platform-mappings-v1_8.jar`, external `OptiFine_v1_8.jar`, asset index `1.8`;
1.7.10 -> subversion `1.7`, mapping `...v1_7.jar`, `OptiFine_v1_7.jar`, index `1.7.10`.

Startup health checks (`lo-launch/src/lib.rs:50-56`, `:420-456`): a correct Ichor bake logs
**19,039 classes**; a vanilla bake is **4,389**; fewer than expected means a bad classpath.
It also checks that `resources/` exists under the natives dir ("Did not find Ultralight
Resource Directory" prevention). `[LOCAL]`

Natives selection (`lo-detect/src/lib.rs:255-282`): first directory under
`multiver/natives` containing `lwjgl64.dll` **and** `resources/`, else the first with the DLL.
UI selection (`:290-320`): the newest `ui/<sha1>` containing `index.html` and
`static/index.js`, never the `ui/` parent.

JVM flag ownership (`lo-jvm/src/lib.rs:21-29`): the launcher refuses to emit `-cp`, `-jar`,
`-javaagent` unless confirmed, and always drops `-Djava.library.path`, `-Dlunar.*`,
`-Dichor.*`, `-Dwebosr*`, `-Xbootclasspath`.

### 3.3 Accounts / auth

`lunar-offline/crates/lo-paths/src/lib.rs:145-149` and `lo-accounts/src/lib.rs:393-409`:
the official launcher's account store is `~/.lunarclient/settings/game/accounts.json`.
The offline entry it swaps in:

```json
{
  "accessToken": "0",
  "accessTokenExpiresAt": "1970-01-01T00:00:00Z",
  "eligibleForMigration": false,
  "hasMultipleProfiles": false,
  "legacy": true,
  "persistent": false,
  "localId": "<local id>",
  "refreshToken": "",
  "minecraftProfile": {"id": "<offline uuid>", "name": "<nick>"},
  "remoteId": "",
  "type": "Xbox",
  "username": "<nick>"
}
```

It backs up and restores the original file around the run, with an atomic write and a
`swap.pending` marker for crash recovery. `[LOCAL]`

### 3.4 JRE and process layout

- Preferred JRE: `~/.lunarclient/jre` `jre17` > `jre21` > `jre25` > other, else `%JAVA_HOME%`
  (`lo-detect/src/lib.rs:106-117`, `:189-209`).
- Working directory: `~/.lunarclient/offline/multiver` (`lo-launch/src/lib.rs:303`).
- The official launcher's own Lunar profile dir is `~/.lunarclient/profiles/1.8`, and it is
  used for 1.7.10 as well (`lo-detect/src/lib.rs:86-92`).

### 3.5 What Genesis does with it

`[INFERRED]` from the argument names, the Ichor log, and our own Ichor RE
(`research/lunar-map/loader-bridge-mixin-launcher-replay.md`): Genesis builds an Ichor
classloader over `--ichorClassPath` (remapping MCP/SRG names to the runtime namespace using
the mapping set), mixes in the OptiFine external file, runs the Mixin pipeline, installs the
platform services, then starts the game with the given session and window args. It is the
whole Lunar boot, not a shim.

---

## 4. Lunar internals these projects rely on

- Entry class `com.moonsworth.lunar.genesis.Genesis` `[LOCAL]`
- Ichor classpath + mapping jars; runtime namespace remapping `[LOCAL]`/`[INFERRED]`
- Per-version mapping jar and OptiFine external file `[LOCAL]`
- `~/.lunarclient/{offline/multiver, natives, jre, ui, textures, jit, profiles, settings/game/accounts.json}` `[LOCAL]`
- WebOSR props and dirs `[LOCAL]`
- `lcqt2` patches: a class with `launcher_accounts.json` (cracked account, `:10-18`), the
  protobuf `RpcChannel` for cosmetic/emote websocket services (`CosmeticsPatch.kt:16-90`,
  `cosmetics/Proxy.kt:29-109`), and a `URLClassLoader`-shaped game classloader
  (`ClassloaderPatch.kt:18-45`). Cosmetic assets live under
  `~/.lunarclient/textures/assets/lunar` (`Proxy.kt:16`). `[LOCAL]`
- `curxxed-mc/lunar-agent` waits for `MixinEnvironment` to appear and then "adds the agent JAR
  and each mod JAR to Ichor's classloader" (`README.md:31`); it remaps mod bytecode from
  MCP/SRG/obf into the runtime namespace with `combined.csv` (`RuntimeRemapper.java:18-62`).
  `[LOCAL]`

---

## 5. lcqt2 (the rewrite): launcher injection, not launching

- `injector/src/main.rs`: finds `Lunar Client.exe` (Windows `%localappdata%\Programs\launcher`
  or `...\lunarclient`), starts it with `--inspect-brk=0`, reads the "Debugger listening on"
  websocket URL from stderr, connects over CDP, enables the debugger, resumes, and on pause
  evaluates `require('${currentExeDir}/gui.asar/main-inject.js')()` (`:18-49`, `:73-131`). `[LOCAL]`
- `chrome_debugger.rs`: minimal CDP over tungstenite websocket. `[LOCAL]`
- `agent/`: Java premain agent with ASM patches: classloader delegation, cosmetics protobuf
  proxy, cracked account, freelook, hit delay, FPS spoof, raw input, pack fix. `[LOCAL]`
- License is ALL RIGHTS RESERVED (`lcqt2/LICENSE:1-3`), so the technique can be reimplemented
  from the documented CDP behaviour but its code cannot be reused. `[LOCAL]`

This is useful for automating the official launcher (choose version, play, patch UI), not for
running the game.

---

## 6. Related projects, with licenses

| Project | License | Take |
|---|---|---|
| `lunar-offline` | MIT | Exact Genesis command, native/ui detection, accounts swap, JVM flag guard. Reusable with attribution. |
| `lunar-client-agents` | GPL-3.0 | Lunar class targets and agent patterns (LunarEnable, StaffEnable, RemovePlus, CrackedAccount). Copyleft. |
| `lcqt2` | ARR | Ideas only: CDP launch injection, classloader shape, cosmetics RPC. No code reuse. |
| `lunar-agent` (curxxed) | none | Ideas only: runtime remap from mapping CSV, Ichor mixin registration. |
| `LunarPlusPlus` | MIT | `app.asar` patch pipeline against the Lunar launcher (not the game). |
| `youded-lunar-client-agents` | GPL-2.0 | Compiled jars, no sources in tree. |
| `lcqt-agents` | none | Compiled jars only; do not redistribute. |

---

## 7. Comparison with our Boot approach

| Dimension | LCQT / lunar-offline | Our `Boot.java` path |
|---|---|---|
| Runtime owned | Lunar's own Genesis process | Our 1.8.9 game process, Lunar jars added |
| Classpath | Whole `multiver`, ordered, mapping first, `lunar.jar` last | Lunar jars found by name on `java.class.path` (`Boot.java:2377-2408`) |
| Name remapping | Ichor pipeline at runtime | Hand-remapped adapter tree in `swarm/adapter` (`Boot.java:213-220`) |
| Platform services | Real legacy platform from Lunar | Dynamic proxies via `ojbs.Hooks.*Dispatch` (`Boot.java:1185-1227`) |
| Manager registry | Real `yzupzsqzjhhecr.init()` at startGame | Manual `rcbefujmxdxvps.bzsncmafntdwmv(loader)` (`Boot.java:1246-1290`) |
| WebOSR | Genesis sets props, `--webosrDir/--uiDir/--texturesDir/--jitDir` | `seedWebOsr` calls the defaults setters + props (`Boot.java:1380-1417`) |
| Natives | `multiver/natives/<hash>` with `resources/`; `-Djava.library.path` | `findLunarNativesDir` under `multiver/natives`, stages DLLs into the existing library path (`Boot.java:1420-1490`) |
| JVM | Lunar's `jre17`, full module opens | Our harness; `--add-opens/-exports` not necessarily present |
| Auth | `accounts.json` legacy entry, `--accessToken 0` | Not applicable in-process |
| Cosmetic assets | `~/.lunarclient/textures` | Our own cosmetics pipeline |

What they do better/differently:

- They run the real Ichor pipeline, so all of Lunar's names, adapters and platform services are the genuine ones. We substitute proxies and a hand-remapped adapter.
- Their natives layout (`natives/<hash>/resources/`) is exactly the Ultralight resource root; our finder already keys on it.
- They pass the complete module opens/exports the Lunar runtime expects; our harness may be missing some.
- They have a health check (baked class count) that distinguishes "Lunar booted" from "vanilla booted" - a cheap signal we could mirror in our launcher logs.
- We do things they do not: we host Lunar inside another game, feed it synthetic input, and render its HUD/menu on a foreign frame loop.

---

## 8. Top 10 things to take

1. **The exact Genesis argv and classpath order** - launcher path. Effort **M**.
   `lunar-offline/crates/lo-launch/src/lib.rs:258-382`.
2. **WebOSR properties and directories** - `-Dlunar.webosr.url=file:index.html`,
   `ui/<sha1>` (not `ui/`), textures, jit, natives with `resources/`. Effort **S**.
   `lo-launch/src/lib.rs:268-277`, `:336-343`; `lo-detect/src/lib.rs:290-320`.
3. **Natives selection and extraction** - prefer the dir with `lwjgl64.dll` + `resources/`;
   extract the natives zip when absent (`NativesPrepare` javap: `extractNativeFiles` unzips if
   the dir does not exist). Effort **S**. `lo-detect/src/lib.rs:255-282`.
4. **Offline account swap** - `accounts.json` legacy entry with `accessToken "0"`, backup,
   restore, crash marker. Effort **S**. `lo-accounts/src/lib.rs:393-409`.
5. **JRE preference** - `jre17` for 1.8.9, else 21/25/JAVA_HOME. Effort **S**.
   `lo-detect/src/lib.rs:106-117`.
6. **JVM flag set and module opens** - the G1 set, `--add-modules jdk.naming.dns`,
   `--add-exports ...=java.naming`, `--add-opens java.base/java.io=ALL-UNNAMED`,
   `-XX:+DisableAttachMechanism`, `-Dlog4j2.formatMsgNoLookups=true`. Effort **S**.
   `lo-detect/src/lib.rs:70-81`; `lunar-client-qt/src/launch/offlinelauncher.cpp:75-85`.
7. **Startup health checks** - baked class count (19,039 vs 4,389), missing artifact,
   Ultralight resources present. Effort **S/M**. `lo-launch/src/lib.rs:50-56`, `:420-456`.
8. **Mapping-driven adapter remap** - use the version mapping jar's `.kin` tables to generate
   our adapter remap instead of hand-remapping one adapter. Effort **L**.
   `lo-detect/src/lib.rs:39-54`; our `research/19-lunar-platform-mappings.md`.
9. **CDP injection into the Lunar launcher** - clean-room reimplementation only (lcqt2 is
   ARR): `--inspect-brk=0`, read the ws URL, `Debugger.enable`, evaluate. Effort **M**.
   `lcqt2/injector/src/main.rs:73-131`.
10. **Artifact/modloader matrix** - which multiver jars go on the classpath for
    OptiFine/Forge/Fabric, and which go to `--ichorExternalFiles`. Effort **M**.
    `lunar-client-qt-yd/src/util/utils.cpp:77-170`.

---

## 9. Can its startup sequence solve our blockers?

- **Managers map** - **No.** `[INFERRED]` The recipe does not seed the manager registry
  manually; it runs Genesis, which runs the real Ichor pipeline and the real platform, so
  `yzupzsqzjhhecr.init()` executes in the environment the managers expect. Our rig calls
  `rcbefujmxdxvps.bzsncmafntdwmv` with proxies standing in for platform services; nothing in
  lcqt/lunar-offline helps reproduce those services beyond confirming the natives/webosr
  paths and the JVM opens. If the goal is "run Lunar Client itself", the recipe solves it
  completely by launching Genesis instead of hosting Lunar.
- **Ultralight Resource Directory** - **Mostly yes.** `[LOCAL]`/`[INFERRED]` The recipe names
  the exact inputs: `--webosrDir <natives>` where `natives/<hash>/resources/icudt67l.dat`
  exists, `--uiDir ui/<sha1>`, textures and jit dirs, and
  `-Dlunar.webosr.url=file:index.html`. Our `Boot.seedWebOsr` already resolves the natives dir
  by `WebOSR-Binding.dll` + `resources/icudt67l.dat` and sets ui/textures/jit props, but it
  does not set `lunar.webosr.url` (`Boot.java:1380-1417`, grep of the tree). Adding it, and
  extracting the natives zip when the dir is missing, is the direct fix.
- **GuiScreen adapter** - **No, not directly; helps the method.** `[INFERRED]` The adapter
  works in Lunar because Ichor remaps its MCP-named references to the runtime namespace. We
  bypass Ichor and hand-remap instead. The steal is the mapping source and order (version
  mapping jar first) so the remap can be generated from Lunar's own `.kin` tables rather than
  maintained by hand.

---

## 10. Negative findings

- No project in this set downloads, verifies or repairs Lunar's artifacts; they all require an
  existing `~/.lunarclient` from the official launcher. `[LOCAL]`
- `lunar-client-qt` never uses WebOSR APIs directly; it only passes `--texturesDir`. `[LOCAL]`
- No source was found for `hazeytk/lcqt-agents` (jars only, no license). `[LOCAL]`
- `LunarQoL` does not exist on GitHub under that name. `[WEB]`
- `lcqt2` contains no Genesis launch recipe; it automates the Electron launcher. `[LOCAL]`

## 11. Evidence index

- `lunar-client-qt/src/launch/offlinelauncher.cpp` - v1 launch, JRE choice, env scrubbing
- `lunar-client-qt/src/util/{fs,utils}.cpp` - Lunar paths, version discovery
- `lunar-client-qt-yd/src/launch/offlinelauncher.cpp` - fork launch, Weave, helpers, logs
- `lunar-client-qt-yd/src/util/utils.cpp` - artifact/modloader filtering, asset index
- `lunar-offline/crates/lo-launch/src/lib.rs` - full Genesis command
- `lunar-offline/crates/lo-detect/src/lib.rs` - version table, jars, flags, JRE, natives, UI
- `lunar-offline/crates/lo-paths/src/lib.rs` - Lunar/Minecraft paths
- `lunar-offline/crates/lo-accounts/src/lib.rs` - accounts.json swap
- `lunar-offline/crates/lo-jvm/src/lib.rs` - JVM flag ownership rules
- `lcqt2/injector/src/main.rs`, `chrome_debugger.rs` - CDP launcher injection
- `lcqt2/agent/src/main/kotlin/io/github/nilsen84/lcqt/patches/*` - runtime patches
- `lunar-client-agents/agents/*` - agent sources
- `lunar-agent-curxxed/src/main/java/net/curxxed/dev/agent/transformer/RuntimeRemapper.java`
- `NativesPrepare.jar` (`javap`) - natives zip extraction
