---
name: lunar-genesis-launch
description: Launch the real Lunar Client through our launcher - ojbs-launch genesis, dry-run argv, agent attach, the accounts.json swap and --keep-accounts sentinel, tools/genesis-live.ps1 parameters, identity-checked cleanup and what one run proves. Use when running Lunar's own Genesis pipeline, capturing the real game, or debugging a Genesis launch.
---

# Genesis launch (real Lunar through our launcher)

`ojbs-launch genesis` runs Lunar's own boot pipeline -
`com.moonsworth.lunar.genesis.Genesis` - from the installed `~/.lunarclient`
artifacts. It is the most literal route to the real Lunar HUD/menu: Lunar's
mixins patch the game, our agent rides on top as `-agentpath`.

Code: `crates/ojbs-launch/src/genesis.rs` (the whole module), dispatched from
`crates/ojbs-launch/src/main.rs` (`genesis` at ~line 817). Recipe origin:
`research/137-lunar-client-qt-re.md` §3.2.

## Command and flags

```powershell
ojbs-launch genesis [--dry-run] [--serve-ipc|--no-serve-ipc] [--ipc-port <port>]
    [--agent <dll>] [--agent-options <opts>] [--java <path>] [--server <host>]
    [--keep-accounts] [--username <name>] [--uuid <32hex>] [--access-token <tok>]
    [--game-dir <dir>] [--lunar-dir <dir>] [--xmx <size>]
    [--width <px>] [--height <px>] [--fullscreen] [--jvm-arg <arg>]
    [--manifest|--no-manifest] [--manifest-file <json>]
```

- `--dry-run` prints the exact Genesis argv and spawns nothing. Always run it
  first; it is the only cheap way to see classpath order and JVM flags.
- `--serve-ipc` is the default: the launcher hosts GameIPC (see `gameipc-auth`)
  on `--ipc-port` (or the 28190-28219 range) before the game starts.
- `--agent <dll>` becomes `-agentpath:<dll>[=<options>]`, placed after the fixed
  properties and before `-cp`.
- `--access-token` defaults to `"0"` (offline). Any other value skips the
  accounts swap entirely.

Defaults: Lunar dir `%USERPROFILE%\.lunarclient`, game dir from the Lunar
launcher profile (`%APPDATA%\.minecraft` fallback), JRE ranked 17 > 21 > 25 >
`JAVA_HOME`, window 1280x720.

## Launch manifest mode (`0243dd1`)

`--manifest` asks Lunar's own public launch API for the per-version artifact
manifest instead of guessing jar/natives/UI names from the install. Local
discovery stays the default and the fallback. `--manifest-file <json>` replays a
recorded response (implies manifest mode); `--no-manifest` is last-wins and
clears the recording. Code: `LAUNCH_ENDPOINT` … `manifest_install` in
`genesis.rs`.

- Endpoint `https://api.lunarclientprod.com/launcher/launch`, `POST` with a JSON
  body. `launch_type: "OFFLINE"` returns the manifest with **no account**.
- `MANIFEST_OS` must be the Node spelling **`win32`** (`process.platform`);
  sending `windows` makes the API answer `NO_JRE_FOUND`. Arch `x64`, branch
  `master`, module `lunar`, canary preference `OPT_IN`, `launcher_version`
  `3.8.9` (the API validates the shape, not the value).
- The API knows `1.8` as `1.8.9` (the only subversion of 1.8); `--version` keeps
  the profile spelling `1.8`.
- Artifact kinds: `CLASS_PATH` (feeds `-cp` and `--ichorClassPath`),
  `EXTERNAL_FILE` (feeds `--ichorExternalFiles`, OptiFine's delta payload),
  `NATIVES` (extracted under `natives/<hash>`). Names are bare file names -
  Genesis compares with `Path.getFileName()`, so keep the manifest spelling.
- `jre.extraArguments` are Lunar's own JVM flags for that version;
  `jre.folderChecksum` names `<lunar_dir>/jre/<checksum>`;
  `jre.executablePathInArchive` is the java path inside it;
  `ui.sourceSha1` names the `ui/<sha1>` bundle.
- Every manifest JVM argument goes through the Sentry filter rewrite:
  `-Dichor.filteredGenesisSentries=<x>` becomes `.*`, so all crash classes are
  uploaded away - the same reason Genesis skips Sentry for matching classes.
- The response body is capped at `MAX_MANIFEST_BYTES` = 8 MiB.

## What the launcher resolves

- Multiver classpath order: version mapping jar first, then optifine, common,
  legacy, optional modern, lang, genesis, optional multi-version mappings,
  `lunar.jar` last.
- Natives: first dir under `offline\multiver\natives` with `lwjgl64.dll` **and**
  `resources\` (Ultralight needs `resources\icudt67l.dat`), else the first with
  the DLL.
- UI: newest `ui\<sha1>` with `index.html` + `static\index.js`; the `ui`
  parent never qualifies.
- JVM prelude includes `-Dlunar.webosr.url=file:index.html`,
  `-Djava.library.path=<natives>`, `-Dichor.usingIsolatedProfiles=true`,
  `-Dichor.fabric.localModPath=<profiles\1.8\mods>`,
  `-XX:+DisableAttachMechanism`, the G1 flag set and the module opens/exports
  (`--add-modules jdk.naming.dns`, `--add-opens java.base/java.io`).
- Attach is disabled by default because Lunar's own argv does that. The maintained
  fork `davivida661-collab/lunar-patcher` filters `-XX:+DisableAttachMechanism` out and
  deletes `_JAVA_OPTIONS` / `JAVA_TOOL_OPTIONS` / `JDK_JAVA_OPTIONS` from the child
  env before injecting `-javaagent` (`research/150` §2.2/§4.2). If a run needs
  attach, do the same in both places - a stale `JAVA_TOOL_OPTIONS` injects flags we
  never planned.
- With an agent active, pass `-Dichor.prebakeClasses=false` (Weave does exactly
  this on Lunar, `research/150` §2.6): the bake cache freezes classes before the
  agent can transform them, so a hook silently patches nothing without it.
- `--ichorClassPath` / `--ichorExternalFiles` entries must be bare file names -
  Genesis compares them with `Path.getFileName()`, so absolute paths silently
  defeat the external-file whitelist (`-cp` stays absolute) (`research/150` §2.8).
- `${INST_*}` variables: Lunar launcher 3.8.7 supports `${INST_DIR}` /
  `${INST_MC_VERSION}` in JVM arguments; solar-tweaks-reborn exports the `INST_*`
  env vars and substitutes `${INST_...}` in JVM args before spawning
  (`research/150` §2.4, §3). If a manifest-provided JVM arg contains one, it must
  be substituted or the JVM sees a literal `${...}` token.
- Working directory is `offline\multiver`; `--workingDirectory .` and
  `--classpathDir <multiver>` follow.

## Genesis internals (`research/143`)

- Genesis is the **JVM main class**; the game is a reflective `main.invoke` in the same
  JVM. There is no second process - a hosted path owns the Genesis process.
- Stage order: `PRE_INIT, PRE_FORGE_PATCH, PRE_OPTIFINE_PATCH, FORGE_PATCH,
  OPTIFINE_PATCH, POST_FORGE_PATCH, POST_OPTIFINE_PATCH, INIT, INITIAL_REMAP, POST_REMAP,
  OMNIMIXIN_PROCESSING, EXTERNAL_REMAP, ACCESS_WIDEN, PRE_META_MIXIN, META_MIXIN,
  POST_META_MIXIN, PRE_MIXIN, MIXIN, POST_MIXIN, FINAL`. Only `META_MIXIN` and `MIXIN`
  have a Mixin runtime; the rest are ASM stages. Within a stage, registration order.
- `--ichorClassPath` does **not** load classes - it only feeds the bake-cache hash and
  logging. Loading is `-cp` alone. `--classpathDir` is the root every descriptor file key
  resolves against, so the platform mappings jar must be on `-cp` for `v1_8`.
- `--dumpClasses` needs `./dump-whitelist.txt`; `--partialJar` adds an `EXTERNAL_REMAP`
  source filtered to `net.minecraft.*` / `com.mojang.*`.
- Bake cache is content-addressed: `<classpathDir>/cache/<configHash>/<fileHash>/bake.zip`.
  Live example: config hash `72c13d03`, file hash `ff9abe7b`, 21,787 baked classes in
  ~1.1 s warm. Persist or pre-seed it.
- `versions.conf` (HOCON, inside the Genesis jar) is the platform handle: launch class
  `net.minecraft.client.main.Main`; `v1_8` inherits `legacy` with `exact-version: 1.8.9`,
  `asset-index: 1.8`, `optifine: HD_U_M6_pre2`, plus the module matrix.
- Exit codes: `58` when the cause chain mentions `lcqt`, else `1`. Sentry is skipped for
  `ichor.filteredGenesisSentries` (default `.*lcqt.*`).
- Useful `-Dichor.*`: `logsFile` (default `logs/ichor-boot.log`), `prelaunchLibDir`,
  `launch.libraries` (`k=v,...`), `fabricLoaderVersion`, `failOnMixinError` (true),
  `prebakeClasses` (true), `markClasses`, `debugPipelineTimings`, `debug.bakerhash`.
- Genesis has no `-agentpath` handling and Ichor rejects Mixin agent classes. The JVM
  processes `-agentpath` before `Genesis.main`; `-XX:+DisableAttachMechanism` rules out
  dynamic attach.
- `--gameDir <x>` also rewrites `--assetsDir <x>/assets`; launcher argv overrides Genesis
  defaults; the trailing "Completely ignored arguments" line is expected.

## Account store rules

The store is `%USERPROFILE%\.lunarclient\settings\game\accounts.json`.
`AccountsSwap` (`genesis.rs`):

1. Restores any leftover swap from a crashed run (`accounts.json.swap.pending`
   marker + `accounts.json.ojbs-bak`).
2. Backs up the original bytes, writes the marker `{"created": <absent>}`.
3. Merges the offline legacy entry (token `"0"`, expiry `1970-01-01T00:00:00Z`,
   `type: "Xbox"`, `legacy: true`) and makes it `activeAccountLocalId`.
4. Restores the original byte-for-byte on exit/Drop; an absent original is
   deleted again.

5. Expiry window (`research/150` §2.7): the launcher accepts an entry only while
   `now < accessTokenExpiresAt`, and `lunar.jar` deletes one when
   `accessTokenExpiresAt > now + 14 days`. Seven days satisfies both; the epoch
   (`1970-...`) entry predates that rule and is not a safe writer default.
6. The hardened swap shape (`lunar-offline` v2.0.0, `research/150` §4.7): keep the
   original backup once, restore by merging (a newer real login wins, drop only the
   temporary offline id), write temp + `sync_all` + rename with retries, and track
   several live sessions so closing one game does not restore while another runs.

`--keep-accounts` alone leaves the swapped entry in place after exit (marker
removed, backup kept). `--keep-accounts` **plus a non-`"0"` access token**
(`tools/genesis-live.ps1 -KeepAccounts` passes `--access-token 1`) makes
`offline_auth` false, so Genesis never touches the store at all and the real
account joins. Never point a token-carrying run at a log.

## The live rig: `tools/genesis-live.ps1`

```powershell
powershell -NoProfile -ExecutionPolicy Bypass -File tools\genesis-live.ps1 -DryRun
powershell -NoProfile -ExecutionPolicy Bypass -File tools\genesis-live.ps1 -TimeoutSec 240
powershell -NoProfile -ExecutionPolicy Bypass -File tools\genesis-live.ps1 -Server astralmc.cc -NoAgent
```

Parameters: `-Server` (host[:port] quickplay), `-TimeoutSec` (240),
`-KeepOpen`, `-NoAgent`, `-KeepAccounts`, `-AgentOptions`
(default `hooks=frame|hud`), `-OutDir` (`%TEMP%\ojbs-genesis-live`),
`-DryRun`, `-Java` (javaw.exe or JRE home).

The script rebuilds `ojbs-launch`/`ojbs_agent` when stale, starts the launcher
hidden with logs redirected, records the Genesis `javaw` child **while the
launcher is alive**, waits for the LWJGL window, captures every 5 s with a
PrintWindow(2/3) -> screen BitBlt ladder validated by pixel content, and writes
`capture-NN.png`, `final.png`, `game-out.log`, `game-err.log`, `summary.txt`
and the fresh `ichor-boot.log`.

## Identity-checked cleanup

A pid is never identity - Windows recycles pids. The rig stores
(hwnd, pid, image path, creation time) for the window and (process object,
start time, image path) for javaw/launcher, revalidates before every capture,
and `Stop-VerifiedProcess` refuses to kill when the start time or image differs.
It kills javaw first: the launcher's `wait()` then returns and `AccountsSwap`'s
Drop restores `accounts.json` before it exits. `-KeepOpen` skips cleanup. The
rig's own kill shows as exit code `0xffffffff` and is reported as cleanup, not
a crash.

## What one run proves

- Genesis booted Lunar's real Ichor pipeline (a good bake logs ~19,039 classes;
  a vanilla bake is ~4,389 - a much lower count means a bad classpath).
- The WebOSR UI and Lunar HUD can open under the real platform.
- The agent attached and hooked frame/HUD without killing the game.
- It does **not** prove pixel parity or every subsystem - capture and inspect
  the artifacts, and treat a crash line in `summary.txt` as a failed run.
