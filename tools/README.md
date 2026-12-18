# tools

Helper scripts that sit around the workspace. None of them are needed to build
the crates; run them by hand with `powershell -ExecutionPolicy Bypass -File <script>`.

## package-release.ps1

Build a repeatable release artifact: payload, staged install tree, zip and
update manifest.

- Stages the payload the installer expects, runs `ojbs-launch install` into a
  staging dir, zips it and writes `update-manifest.json`.
- `-DryRun` prints the plan and touches nothing; `-Version`, `-MinVersion`,
  `-OutDir` and `-SkipBuild` tune the run.
- Output defaults to `%TEMP%\ojbs-release`.

## register-protocol.ps1

Register (or remove) the per-user `ojbs://` URL protocol for the launcher.

```powershell
# register for target\debug\ojbs-launch-gui.exe (or target\release if only that exists)
powershell -ExecutionPolicy Bypass -File tools\register-protocol.ps1

# register for an installed launcher
powershell -ExecutionPolicy Bypass -File tools\register-protocol.ps1 -Launcher "C:\Program Files\ojbs\ojbs-launch-gui.exe"

# show what would be written, change nothing
powershell -ExecutionPolicy Bypass -File tools\register-protocol.ps1 -DryRun

# remove
powershell -ExecutionPolicy Bypass -File tools\register-protocol.ps1 -Unregister
```

- Writes `HKCU\Software\Classes\ojbs`: `URL Protocol`, `(default)` display name,
  and `shell\open\command` = `"<launcher>" "%1"`.
- HKCU only. HKLM is never touched, so no elevation is needed.
- Idempotent: values that already match are reported as `unchanged`.
- The launcher can also register the protocol from its Settings page; this
  script is for scripted setup and clean removal.

## convert-ui-assets.ps1

Convert Lunar launcher/GUI PNGs to 24-bpp BMPs, preserving relative paths.

GDI's `LoadImageW` cannot read PNG, so asset trees loaded through GDI have to be
rasterised first. Alpha is composited over `-Background` (default black) because
a 24-bpp BMP has no alpha channel.

```powershell
# preview the whole tree
powershell -ExecutionPolicy Bypass -File tools\convert-ui-assets.ps1 -Source research\16\lunar-ui -Dest "$env:TEMP\ojbs-bmp" -DryRun

# convert for real
powershell -ExecutionPolicy Bypass -File tools\convert-ui-assets.ps1 -Source research\16\lunar-ui -Dest "$env:TEMP\ojbs-bmp"

# only webp-named sources, composited over magenta
powershell -ExecutionPolicy Bypass -File tools\convert-ui-assets.ps1 -Source research\16\lunar-ui -Dest "$env:TEMP\ojbs-bmp" -Filter '*.webp' -Background Magenta
```

- `-Source` / `-Dest` are required; `-Filter` defaults to `*.png`, `-DryRun`
  prints predicted output sizes and writes nothing.
- Relative layout is preserved; `foo\bar\icon.png` becomes `foo\bar\icon.bmp`.
- Skips a file when its BMP already exists and is at least as new as the source,
  so re-runs only do the new work.
- Prints a table: `state  input  output  file`, then a summary line.
