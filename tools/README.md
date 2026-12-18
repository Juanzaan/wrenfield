# tools

Release and maintenance scripts for the ojbs workspace.

## package-release.ps1

Builds a repeatable release artifact: the installer payload, a staged install tree, the zip and
the update manifest the launcher consumes.

### Run

From the repo root (Windows PowerShell 5.1 or PowerShell 7+):

```powershell
powershell -NoProfile -ExecutionPolicy Bypass -File tools\package-release.ps1
```

Useful switches:

```powershell
# show the plan only: no build, no staging, no files written
powershell -NoProfile -ExecutionPolicy Bypass -File tools\package-release.ps1 -DryRun

# reuse an existing target\release instead of rebuilding
powershell -NoProfile -ExecutionPolicy Bypass -File tools\package-release.ps1 -SkipBuild

# pin versions or the output location
powershell -NoProfile -ExecutionPolicy Bypass -File tools\package-release.ps1 `
    -Version 0.1.0 -MinVersion 0.1.0 -OutDir "$env:TEMP\ojbs-release"
```

The script stops on the first error (`$ErrorActionPreference = 'Stop'`). It only reads paths
from `$env:` and its own location; no user paths are hardcoded.

### What it does

1. `cargo build --release --workspace --offline` (unless `-SkipBuild`).
2. Deletes any stale staging for the version and rebuilds the payload:
   - `payload\bin\` with `ojbs-launch.exe`, `ojbs-launch-gui.exe`, `ojbs_agent.dll`,
     `ojbs-hud.exe`, `ojbs-accounts.exe`, `ojbs-cosmetics.exe`, `ojbs-decomp.exe`
     (from `target\release`),
   - `payload\java\ojbs-helper\out\**` (helper `.class` files, package tree kept),
   - `payload\assets\lunar-ui\**` (Lunar-derived UI fonts and hero art),
   - `payload\config\*.json` when the repo has `config/` templates.
3. Runs `ojbs-launch.exe install --dir <stage>\install --from <stage>\payload`. The installer
   lays out `bin\`, `lib\helper\`, `assets\lunar-ui\`, `config\`, `logs\` and writes
   `installation.json`; `config\launcher.json` is created once and never overwritten.
4. Zips the staged install tree to `ojbs-<version>.zip` with `Compress-Archive`.
5. Writes `update-manifest.json` with SHA-256 and size for every installed file.

### Output

Under `%TEMP%\ojbs-release` by default:

```text
ojbs-release\
  <version>\
    payload\               installer payload root
    install\               staged install tree (zip contents)
  ojbs-<version>.zip       release artifact
  update-manifest.json     update manifest
```

### What the artifact contains

The zip is a ready install tree, not a payload dump:

```text
installation.json
bin\ojbs-launch.exe  ojbs-launch-gui.exe  ojbs_agent.dll
    ojbs-hud.exe  ojbs-accounts.exe  ojbs-cosmetics.exe  ojbs-decomp.exe
lib\helper\OjbsHelper.class ... ojbs\ingame\Boot$ByteLoader.class
assets\lunar-ui\ui\assets\DMSans-*.ttf
assets\lunar-ui\resources\app.asar\dist\assets\home-container.bmp
assets\README.txt
config\launcher.json
logs\
```

Extract it anywhere and run `bin\ojbs-launch.exe` (or `bin\ojbs-launch-gui.exe`) from the
extracted root.

### Update manifest

`update-manifest.json` matches `UpdateManifest` in `crates/ojbs-launch/src/updater.rs`:

```json
{
  "version": "0.1.0",
  "min_version": "0.1.0",
  "files": [
    { "path": "bin/ojbs-launch.exe", "sha256": "…64 hex…", "size": 1234567 }
  ]
}
```

- `path` is slash-separated and relative to the install root (POSIX style on every platform).
- `sha256` is lowercase hex of the file contents, `size` is the byte length.
- `installation.json` and `config/launcher.json` are deliberately excluded: the marker is
  written locally by the installer and the config is user data that updates must not clobber.
- `min_version` defaults to the release version; pass `-MinVersion` to allow older installs.

### How the launcher consumes it

`ojbs-launch update` is offline-safe: the manifest and the staged files are local.

```powershell
# check an install against the manifest, no changes
bin\ojbs-launch.exe update --check update-manifest.json --dir C:\path\to\ojbs

# apply: copy verified files from the staged tree (the unzipped artifact)
bin\ojbs-launch.exe update --check update-manifest.json --apply C:\path\to\extracted-ojbs --dir C:\path\to\ojbs

# machine-readable output
bin\ojbs-launch.exe update --check update-manifest.json --apply C:\path\to\extracted-ojbs --dir C:\path\to\ojbs --json
```

The launcher reads `installation.json` for the installed version, plans every file that is
missing, the wrong size or the wrong hash, verifies size and SHA-256 again while copying, and
rewrites the marker after a successful apply. `--dir` defaults to `%APPDATA%\ojbs`.
An install below the manifest's `min_version` is blocked and must be refreshed with
`ojbs-launch install` (or the zip) instead.

## live-test.ps1

Automated live in-game test for the agent + Java helper: builds the agent when stale, launches
the real game through `ojbs-launch`, waits for the HUD markers and a world, opens the helper
menu with RSHIFT, and asserts on captured pixels as well as logs.

### Run

From the repo root (Windows PowerShell 5.1 or PowerShell 7+):

```powershell
# join a server and run the full HUD/menu test
powershell -NoProfile -ExecutionPolicy Bypass -File tools\live-test.ps1 -Server astralmc.cc

# stored Lunar access token is still valid but the refresh token is not
powershell -NoProfile -ExecutionPolicy Bypass -File tools\live-test.ps1 -Server astralmc.cc -NoRefresh

# logs only, no window or screenshots
powershell -NoProfile -ExecutionPolicy Bypass -File tools\live-test.ps1 -Server astralmc.cc -Headless

# print the plan and resolved launch command, build and launch nothing
powershell -NoProfile -ExecutionPolicy Bypass -File tools\live-test.ps1 -DryRun
```

Parameters: `-Server <host[:port]>` (empty = singleplayer), `-TimeoutSec 180`, `-KeepOpen`,
`-AgentOptions 'hooks=frame|render|hud,cosmetics=on'`, `-OutDir "$env:TEMP\ojbs-live-test"`,
`-Headless`, `-DryRun`, `-NoRefresh`, `-SelfTestKillGuard`.

### What it does

1. Rebuilds `target\debug\ojbs_agent.dll` with `cargo build -p ojbs-agent --offline` when the DLL
   is older than the crate sources, the helper classes or the workspace manifest.
2. Refuses to start when another game instance from this repo is running: both share
   `%APPDATA%\.minecraft\versions\1.8.9\natives`, and the running game locks the native DLLs.
3. Launches
   `target\debug\ojbs-launch.exe launch --account lunar --agent <dll> --agent-options <opts> [--no-refresh] [--server <host>]`
   in the background, teeing stdout/stderr to `game-out.log` / `game-err.log`. A `state=<file>`
   agent option is appended when absent so the world wait can read the in-game snapshot.
4. Waits for the three markers (`hook frame armed`, `Boot ready`, `frame helper ready`) and for a
   world: multiplayer needs `Connecting to` plus a join signal (chat, in-game state snapshot);
   singleplayer waits for `Starting integrated minecraft server`.
5. Brings the `Minecraft 1.8.9` / `LWJGL` window of *this* java process to the foreground, captures
   a baseline, presses RSHIFT (`keybd_event`, VK_RSHIFT `0xA1`), captures `menu.png`, presses ESC,
   and captures `hud.png`. Screenshots use the window client rect (`GetClientRect` +
   `ClientToScreen`) with `SetProcessDPIAware` set, so windowed and fullscreen both work.
6. Kills this run's java child and launcher in a `finally` block unless `-KeepOpen`. Kills go
   through captured process objects with a start-time identity check: Windows recycles pids,
   and a kill by stored integer id can hit an unrelated process that reused it.

`-SelfTestKillGuard` exercises that guard without launching the game: a short-lived child is
recorded, then the guard is handed a live process whose start time does not match and must
refuse (the process stays alive); a matching identity must then be killed. Prints PASS/FAIL.

### Assertions

| Id | Check | Threshold |
|---|---|---|
| a | markers in this run's own stdout/stderr | `hook frame armed at h()V#`, `[ojbs-helper] Boot ready (...)`, `frame helper ready` |
| w | world loaded | join marker / state `in_game=true` (multiplayer), integrated server (singleplayer) |
| b | HUD palette pixels in the top-left 300x120 of `hud.png` | accent `#4E96FF` (tol 30) >= 80 px **and** accent+panel `#101216` family (tol 40) > 200 px |
| c | menu opened | menu detected against the baseline (centre diff > 5% and centre darkened) **and** `menu.png` vs `hud.png` centre-60% diff > 5% (channel tol 16) |
| d | no helper frame failure | no `[ojbs] onFrame failed` / `[ojbs] onFrame disabled after` |

Exit code 0 only when every check passes. `-Headless` drops (b) and (c).

The palette check has two parts on purpose: a dark forest satisfies the broad
accent+panel family alone (the panel tone is blended over the world), so the strict
accent count must also pass. The menu check requires the backdrop to be detected against
a pre-keypress baseline; a raw two-frame diff can exceed 5% from camera motion alone.

### Output

Under `%TEMP%\ojbs-live-test` (or `-OutDir`):

```text
baseline.png           window before RSHIFT (menu-open reference)
menu.png               after RSHIFT
hud.png                after ESC
game-out.log           launcher/game stdout
game-err.log           launcher/game stderr (agent markers live here)
latest.log             copy of the game log at the end
state-<pid>.json       agent in-game snapshot for this run
summary.txt            check list and PNG sizes
```

### Notes

- `-NoRefresh` exists because the Lunar refresh token can expire while the stored access token
  is still valid; without it the launcher aborts before starting the game.
- Singleplayer without a loaded world never reaches the integrated-server marker: the wait then
  times out by design (there is no UI automation to click through the menu).
- Don't run two live tests with the same `-OutDir` at the same time; the PNG/log names collide.
- The game must not be running elsewhere: one instance per `.minecraft` natives directory.
