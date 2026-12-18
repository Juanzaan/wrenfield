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
