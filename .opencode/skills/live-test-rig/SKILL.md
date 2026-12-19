---
name: live-test-rig
description: Run and read the automated in-game rig (tools/live-test.ps1) that launches 1.8.9 with the ojbs agent, waits for the helper and a world, injects keys, captures the window and asserts HUD/menu pixels. Use for live agent verification, screenshot artifacts or troubleshooting a failed in-game run.
---

# Live test rig (`tools/live-test.ps1`)

The automated replacement for "launch the game and look at it": builds a stale agent,
launches the real game through `ojbs-launch`, waits for the helper markers and a world,
opens the helper menu with RSHIFT, screenshots it, closes it and screenshots the HUD, then
asserts on both the logs and the pixels.

## Usage

```powershell
powershell -NoProfile -ExecutionPolicy Bypass -File tools\live-test.ps1 -DryRun
powershell -NoProfile -ExecutionPolicy Bypass -File tools\live-test.ps1 -Server astralmc.cc
powershell -NoProfile -ExecutionPolicy Bypass -File tools\live-test.ps1 -Server astralmc.cc -Headless -TimeoutSec 240
powershell -NoProfile -ExecutionPolicy Bypass -File tools\live-test.ps1 -SelfTestKillGuard
```

| Parameter | Default | Meaning |
|---|---|---|
| `-Server <host[:port]>` | empty | quickplay target; empty launches singleplayer and waits for "Starting integrated minecraft server" |
| `-TimeoutSec <n>` | 180 | overall budget for markers + world + window |
| `-AgentOptions <s>` | `hooks=frame\|render\|hud,cosmetics=on` | `--agent-options`; `state=<file>` is appended when absent |
| `-OutDir <dir>` | `%TEMP%\ojbs-live-test` | artifact directory |
| `-Headless` | off | skip the window/screenshot half; assert logs only |
| `-DryRun` | off | print the plan and resolved launch command; build nothing, launch nothing |
| `-KeepOpen` | off | leave the game running (skip the `finally` cleanup) |
| `-NoRefresh` | off | pass `--no-refresh`; use when the stored refresh token is expired but the access token is valid |
| `-SelfTestKillGuard` | off | run the pid-reuse guard self-test and exit |

## What a run does

1. Rebuilds `target\debug\ojbs_agent.dll` when older than its sources
   (`cargo build -p ojbs-agent --offline`).
2. Refuses to start when another game instance is already running: it scans
   `java.exe` command lines for this agent DLL, because one game per `.minecraft` owns
   the natives DLLs and the client jar lock.
3. Launches `target\debug\ojbs-launch.exe launch --account lunar --agent <dll>
   --agent-options "<opts>,state=<OutDir>\state-<PID>.json"`, redirecting stdout/stderr to
   `game-out.log` / `game-err.log`.
4. Waits for the three helper markers, then a world, then the game window.

## Assertions

| Check | Passes when |
|---|---|
| marker hook frame armed | `[ojbs-agent] hook frame armed at h()V#<n>` |
| marker Boot ready | `[ojbs-helper] Boot ready (helper=OjbsHelper, screen=OjbsScreen, world=true)` |
| marker frame helper ready | `[ojbs-agent] frame helper ready` |
| world loaded | multiplayer join marker (`[CHAT]`, `joined the game`, `Sending join game`) or `Starting integrated minecraft server`, or `in_game: true` in the state snapshot |
| game window found | a visible window titled `Minecraft 1.8.9`, class `LWJGL` (non-headless) |
| hud palette pixels | in the top-left 300x120: at least 80 px of accent `#4E96FF` at tolerance 30 **and** more than 200 px of accent+panel `#101216` at tolerance 40 |
| menu opened (centre diff) | menu.png differs from hud.png by more than 5% of pixels in the centre 60% (channel tolerance 16) |
| no onFrame failure | no `[ojbs] onFrame failed` / `[ojbs] onFrame disabled after` line |

Both HUD palette counts are required: a dark forest backdrop can satisfy the broad
accent+panel count alone, so the strict accent count gates it.

The menu diff has a **motion floor**: before pressing RSHIFT the rig captures a baseline,
waits 1.2 s with no input and captures again. The required centre diff is
`max(5%, 2 x measured motion)`, so camera animation between two captures cannot be
mistaken for an opened menu. Brightness is not part of the test.

## Input and capture details

- **Scan-code key injection.** `PressKey(vk, holdMs)` calls `keybd_event` with the scan
  code from `MapVirtualKey(vk, 0)`. LWJGL indexes its keyboard state by scan code; a zero
  scan makes the input invisible to `Keyboard.isKeyDown` even though the window message
  arrives. RSHIFT (`0xA1`) is held 160 ms, retried once at 300 ms; ESC (`0x1B`) 160 ms.
- **PrintWindow capture.** The normal capture is `CopyFromScreen` of the client area. When
  that fails (occluded, DWM-composited, minimized) it falls back to
  `PrintWindow(hwnd, hdc, 2)` (`PW_RENDERFULLCONTENT`) at the window rect and crops the
  client area back out. The capture mode is printed for every image.
- **Window re-resolution.** The handle from world load is not identity: the game recreates
  its window on a display-mode change. The rig re-resolves by stored handle, then enum by
  pid + title/class, then title/class alone, then `MainWindowHandle`, and restores/shows a
  minimized or hidden window before capture.
- **Identity-checked process stop.** Cleanup never kills by pid alone (Windows recycles
  pids). The captured `Process` object, its `StartTime` and its image path are checked
  immediately before `Kill()`; a mismatch is `refused`, not killed. `-SelfTestKillGuard`
  proves this with a recycled-pid simulation.
- One game instance only: the pre-flight scan aborts if another instance with this agent
  DLL is alive.

## Reading the artifacts

Default `%TEMP%\ojbs-live-test`:

| File | What it is |
|---|---|
| `summary.txt` | every assertion with PASS/FAIL and detail, plus image info and capture mode |
| `game-out.log`, `game-err.log` | this run's launcher/game stdout/stderr - the authoritative log |
| `latest.log` | copy of `.minecraft\logs\latest.log` (shared by every instance, so only trusted when fresh) |
| `state-<PID>.json` | live agent state snapshot for this run |
| `baseline.png` | world before the menu, the diff reference |
| `menu.png` | frame after RSHIFT |
| `hud.png` | frame after ESC, expected back on the HUD |

Exit code is 0 only when every check passes. Read `summary.txt` first, then the failure
detail: a failed marker means the agent/helper never armed; a failed world means the join
or world load timed out; a failed menu diff with a good HUD usually means RSHIFT input was
not delivered (known input-delivery limit - check the game window was foreground and only
one instance ran); a failed palette with a good menu means the HUD drew but not in the
helper palette.

## Rules

- Do not weaken the `no onFrame failure` or marker assertions; the pixel thresholds are
  calibrated against real captures.
- One instance at a time; close any running game before a rig run.
- `-DryRun` first when changing agent options - it prints the exact launch command.
- The rig proves the live path; a unit test proves the codec. Use both.
