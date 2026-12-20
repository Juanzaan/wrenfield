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

Companion tools (same window identity and capture code):

```powershell
# bounded client-area capture to timestamped PNGs; never kills the target
powershell -NoProfile -ExecutionPolicy Bypass -File tools\capture-window.ps1 -TitlePart "Minecraft 1.8.9" -ProcessName javaw.exe -IntervalMs 500 -Count 20
powershell -NoProfile -ExecutionPolicy Bypass -File tools\capture-window.ps1 -SelfTest

# bounded full-desktop recorder (JPEG frames) for "what did the game do" evidence
powershell -NoProfile -ExecutionPolicy Bypass -File tools\screen-record.ps1 -OutDir "$env:TEMP\rec" -Fps 2 -MaxMinutes 5
# stop it by creating <OutDir>\STOP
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
| `-Java <java.exe>` | empty | JVM to launch with; empty lets `ojbs-launch` resolve Java 8 (bundled or Mojang `jre-legacy`). Pass Zulu 17 for the real Lunar menu/HUD path |
| `-LunarMenu` | off | pass `--lunar-menu`; with Java 17+ it produces Lunar menu / real-HUD evidence |
| `-SelfTestKillGuard` | off | run the pid-reuse guard self-test and exit |
| `-SelfTestInput` | off | run the key-injection self-test and exit |
| `-SelfTestHudAssert` | off | run the HUD assertion against a blank frame (must fail) and the real `hud.png` vs every HUD-free reference in `-OutDir` (one must pass), then exit; launches nothing |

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
| hud palette pixels | against a HUD-free reference (`baseline.png` from the F1 attempt, or `menu.png`), in the top-left 300x120: at least 200 changed px at channel tolerance 16 **and** at least one changed text-coloured cluster (>= 3 px). The accent+panel family count is logged, not gated |
| menu opened (centre diff) | menu.png differs from hud.png by more than 5% of pixels in the centre 60% (channel tolerance 16) |
| no onFrame failure | no `[ojbs] onFrame failed` / `[ojbs] onFrame disabled after` line |

The family count never gates: the sparse Lunar-parity HUD has no guaranteed accent
pixels (watermark/keystrokes off), so an accent gate would be meaningless. Both gates
that do run are relative to a HUD-free reference - enough changed pixels that a static
world cannot explain them, plus a changed text-coloured cluster.

The menu diff has a **motion floor**: before pressing RSHIFT the rig captures a baseline,
waits 1.2 s with no input and captures again. The required centre diff is
`max(5%, 2 x measured motion)`, so camera animation between two captures cannot be
mistaken for an opened menu. Brightness is not part of the test.

Menu detection is now **marker-first**: the helper logs its menu open/close state and the rig
counts those markers before and after the RSHIFT press; pixels are only the fallback
(`detect markers opened ... via log marker|pixels`). HUD capture after ESC is guaranteed even
when the menu diff fails, so a failed run still leaves both frames for comparison.

The old accent gate is gone: a `hud palette pixels` failure now means the changed-pixel
or text-cluster floor was missed against every reference candidate. `research/115-hud-visual-diff.md`
records the helper HUD drawn at half Lunar's size with the wrong palette coverage - read
it before "fixing" a threshold; never weaken the assertion.

## Lunar's real HUD in the same frame

Since the in-game Lunar HUD landed (`lunar-runtime-hud`, `research/116`), the helper
also draws Lunar's own HUD elements after our 2D pass when Java is 17+ and the Lunar
jars are on the classpath. The palette and menu assertions cannot tell our HUD from
Lunar's, so read the log lines before scoring a HUD failure:

- `[ojbs-helper] Lunar HUD ready (renderer=...)` - the real HUD path initialised.
- `[ojbs-helper] Lunar HUD off (...)` - toggle off, Java 8, or no Lunar jars.
- `[ojbs-helper] Lunar HUD disabled after N consecutive failures` - it fell back to ours.

`-Dojbs.lunarHud=off` forces our HUD. The rig exposes no extra-JVM-arg parameter
today; pass it with `--jvm-arg` in a manual `ojbs-launch` run.

## Input and capture details

- **Scan-code key injection.** `PressKey(vk, holdMs)` calls `keybd_event` with the scan
  code from `MapVirtualKey(vk, 0)`. LWJGL indexes its keyboard state by scan code; a zero
  scan makes the input invisible to `Keyboard.isKeyDown` even though the window message
  arrives. RSHIFT (`0xA1`) is held 160 ms, retried once at 300 ms; ESC (`0x1B`) 160 ms.
- **The `lParam` is the contract.** For `WM_KEYUP`, bit 31 must be 1 and bit 30 must be 1;
  LWJGL computes `state = 1 - ((lParam >>> 31) & 1)`, so `lParam = 0` turns a key-up into a
  key-down and the key sticks forever. Scan code goes in bits 16-23 (`0` collapses
  left/right SHIFT, CTRL, ALT), extended flag in bit 24.
- **`SendInput` vs `PostMessage`.** `SendInput` feeds the real input stream (async key state,
  raw input, the foreground queue). `PostMessage` only queues one message: it works for
  LWJGL's `WM_KEYDOWN` path but not for `GetAsyncKeyState`, and LWJGL polls async state for
  the SHIFT release. Prefer `SendInput` after acquiring focus; verify with
  `GetForegroundWindow`.
- **Focus is a permission system.** `SetForegroundWindow` can be denied; check the result,
  use an ALT-key nudge or `AllowSetForegroundWindow`, and never rely on `AttachThreadInput`
  (shared input queue, hangs with a hung target). Capture does not need focus; input does.
- **PrintWindow capture.** The normal capture is `CopyFromScreen` of the client area. When
  that fails (occluded, DWM-composited, minimized) it falls back to
  `PrintWindow(hwnd, hdc, 2)` (`PW_RENDERFULLCONTENT`) at the window rect and crops the
  client area back out. The capture mode is printed for every image. `PW_RENDERFULLCONTENT`
  renders the whole window anchored at the window origin even when asked for a client-sized
  bitmap - always crop by the client offset, never assume the bitmap starts at the client.
  `PrintWindow` returning true only means "request completed": validate pixels (uniform
  black/white fails) before trusting a frame.
- **Best-to-worst capture:** Windows.Graphics.Capture (per-window DWM surface, works for GL
  windowed/borderless), then `PrintWindow(PW_CLIENTONLY|PW_RENDERFULLCONTENT)`, then
  screen-DC `BitBlt` (includes occluders). True exclusive fullscreen bypasses DWM and defeats
  all of them - run the game borderless/windowed for the rig.
- **Geometry is one recipe:** `GetClientRect` (already client-relative, bottom-right
  exclusive) + `ClientToScreen(hwnd, {0,0})`. Do not use `GetWindowRect` for capture: on
  Windows 10+ it includes the invisible resize border/shadow. Handle minimized windows
  (`IsIconic`, degenerate rect) and negative origins on multi-monitor desktops.
- **DPI:** the rig speaks physical desktop pixels. `SetProcessDPIAware`/PerMonitorV2 before
  any window; an unaware process silently gets virtualized coordinates (a 3840x2160 panel at
  250% reports 1536x864).
- **Window re-resolution.** The handle from world load is not identity: the game recreates
  its window on a display-mode change. The rig re-resolves by stored handle, then enum by
  pid + title/class, then title/class alone, then `MainWindowHandle`, and restores/shows a
  minimized or hidden window before capture.
- **Identity-checked process stop.** Cleanup never kills by pid alone (Windows recycles
  pids). The captured `Process` object, its `StartTime` and its image path are checked
  immediately before `Kill()`; a mismatch is `refused`, not killed. `-SelfTestKillGuard`
  proves this with a recycled-pid simulation.
- One game instance only: the pre-flight scan aborts if another instance with this agent
  DLL is alive. One live test per `-OutDir` at a time - PNG/log names collide.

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
