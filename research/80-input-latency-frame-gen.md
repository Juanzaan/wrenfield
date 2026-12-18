# 80 - Input latency and frame generation: the 1.8.9 path, every control, and a Lunar One low-latency mode

Date: 2026-12-18.
Scope: map mouse/keyboard-to-photon in Minecraft 1.8.9 (LWJGL 2.9.4, OpenGL fixed function, OptiFine
HD U M6 pre2) on our stack (Rust JVMTI agent `ojbs_agent.dll`, Java 8 helper, Rust launcher), catalogue
every latency control with its exact mechanism and implementation site, analyse frame generation
mathematically, and propose the Lunar One low-latency mode plus a measurement plan.

Method and evidence tags, same contract as the other research files:

- `[LOCAL]` - read from an artifact on this machine: the vanilla 1.8.9 jar, LWJGL 2.9.4, the OptiFine
  install under `%TEMP%\optifine-build`, Lunar's readable source at `%TEMP%\swarm\web\Lunar-Client-Reversal`,
  or this repo. Decompiled scratch lives in `%TEMP%\swarm\latency\` (vineflower, JDK 21).
- `[WEB]` - fetched during this pass; URLs are in the section where the claim is used and repeated in
  Appendix B.
- `[INFERRED]` - a conclusion drawn from the above (a timing estimate, an unmeasured effect, or a
  mechanism that follows from the API contract but was not run end to end).

Nothing outside `research/80-input-latency-frame-gen.md` was modified. All scratch is under
`%TEMP%\swarm\latency\`.

---

## 0. Bottom line

1. The 1.8.9 input path is **two different paths**. Camera rotation is read and applied once per
   rendered frame (`bfk.a(FJ)` -> `avf.c()` -> `Entity.turn`). Mouse buttons, scroll and keyboard events
   are drained only inside `ave.s()` (`runTick`), which runs **only on frames where at least one 20 Hz
   game tick elapsed** (`ave.av` lines 702-703). Click/key latency is therefore quantized to 50 ms
   before any render latency is counted. `[LOCAL]`
2. The default game settings are latency-hostile: **vsync ON** and **maxFPS 120** (`avh` fields
   `t = true`, `g = 120`). `[LOCAL]` On a 60 Hz panel that is a vsync wait plus a second limiter wait,
   because `Display.sync` runs **after** `Display.update()`/swap (`ave.av` 752 vs 792). `[LOCAL]`
3. LWJGL 2.9.4 has no raw mouse input. WM_MOUSEMOVE deltas go through the Windows pointer (including
   "enhance pointer precision" ballistics), are accumulated in `WindowsMouse`, and are polled once per
   frame **after** the buffer swap (`Display.update` -> `processMessages` -> `pollDevices`). The next
   frame consumes them. That is a structural one-frame input age even with vsync off. `[LOCAL]`
4. The biggest cheap wins are in the present path, not in render micro-optimisation: swap interval 0
   with a cap slightly under refresh, queue depth 1, exclusive fullscreen (DWM bypass for OpenGL),
   and a 1 ms timer resolution with a precise limiter. `[INFERRED]`
5. Frame generation by **interpolation** is not a latency feature: it needs the next real frame before
   it can show the current one, so it adds roughly one base-frame time `T` (measured reports range
   about 0.3-1.5 T). `[WEB]` Only **extrapolation / late camera warp** can reduce latency, and it trades
   correctness at disocclusions. `[INFERRED]`
6. On a low-end PC the interpolation case is worst: base `T` is large (33 ms at 30 fps), and the GPU
   cost of generating frames is a larger share of an already saturated GPU. The rule is off below
   ~60 fps pre-generation, off in competitive play, and off on integrated graphics. `[WEB]` `[INFERRED]`
7. A depth-reprojection **camera warp** at present time is the one frame-generation-family feature
   worth building in our helper: one fullscreen pass with depth, ~0.5-2 ms on an iGPU at 1080p
   `[INFERRED]`, and it can remove most of the camera's age without generating a whole frame.
8. The launcher already owns the property contract for a low-latency profile
   (`crates/ojbs-launch/src/launch.rs` lines 240-389: `ojbs.lowLatency`, `ojbs.fpsCap`, `ojbs.vsync`,
   `ojbs.prerenderedFrames`, `ojbs.exclusiveFullscreen`, `ojbs.timerResolution`, `ojbs.rawInput`,
   `ojbs.gcPreset`). `[LOCAL]` There is **no game-side consumer** of those properties yet in this repo.
   That is the gap this document designs for.

---

## 1. The 1.8.9 input-to-photon path

### 1.1 One frame in `ave.av()` (runGameLoop)

Decompiled vanilla 1.8.9, scratch `ave.java`. `av()` is one iteration of the main loop. `[LOCAL]`

| # | Step | Call | Notes |
|---|---|---|---|
| 1 | Timer update | `this.Y.a()` (`avl.a`, line 684-686) | 20 TPS accumulator; partial ticks `Y.c`; max 10 ticks per frame (`avl` line 48) |
| 2 | Game ticks | `for (i < Y.b) this.s();` (lines 702-703) | `s()` = `runTick`: drains mouse/keyboard events, ticks world and player |
| 3 | Sound / render setup | `aH.a(...)`, `bfl.*` (710-723) | |
| 4 | World + HUD + screen | `this.o.a(Y.c, t0)` (725), then `this.o.b(Y.c)` (749) | `o` = EntityRenderer (`bfk`); `a(FJ)` reads the mouse and renders, `b(FJ)` renders the world |
| 5 | Swap + message pump + input poll | `this.h()` (752) -> `Display.update()` (801) | swap first, then pump messages, then `Mouse.poll` |
| 6 | Yield | `Thread.yield()` (753) | gives up the rest of the timeslice |
| 7 | Stream / profiler | `aE.g()`, `aE.h()` (756-758) | |
| 8 | FPS accounting | lines 764-788 | once per second |
| 9 | Frame limiter | `Display.sync(this.j())` (790-793) | **after** the swap; `j()` = 30 in menus, else `maxFramerate` |
| 10 | Next iteration | `while (this.B)` in `a()`, line 190-205 | |

Two consequences fall straight out of the order:

- The swap (step 5) happens before the limiter (step 9). With vsync on, `SwapBuffers` already waits
  for vblank, then `Display.sync` waits again for its own next-frame deadline. Two waits in series.
  `[LOCAL]` `[INFERRED]`
- The input poll (step 5) happens after the swap and after the render that used the previous poll.
  Every mouse delta is at least one frame old when the renderer reads it. `[LOCAL]`

### 1.2 Camera path (per frame)

| Step | Evidence | Detail |
|---|---|---|
| Windows message | `WindowsDisplay.java` WM_MOUSEMOVE = 512, handled in native `nUpdate` | WM_MOUSEMOVE carries client coordinates |
| Delta accumulation | `WindowsMouse.handleMouseMoved(x, y, millis)` | `dx = x - last_x; dy = y - last_y; accum_dx += dx; accum_dy += dy; last_x = x; last_y = y` |
| Cursor recentre | `WindowsMouse.poll` -> `WindowsDisplay.centerCursor(hwnd)` | When grabbed and `accum_dx/dy != 0`, calls `SetCursorPos(center)` every poll; `setMousePosition` updates `last_x/last_y` so the recentre WM_MOUSEMOVE yields zero delta `[LOCAL]` |
| Poll | `Display.pollDevices()` -> `Mouse.poll()` then `Mouse.updateCursor()` | once per frame, after swap `[LOCAL]` |
| LWJGL buffer | `Mouse.read()` -> `readBuffer`; `Mouse.getDX()` returns and clears `dx` | `event_dx` etc. for `Mouse.next()` |
| Game read | `bfk.a(FJ)` line 791-796: `this.h.u.c()` -> `avf.c()` -> `this.a = Mouse.getDX(); this.b = Mouse.getDY();` | `[LOCAL]` |
| Sensitivity | `f = sens*0.6+0.2; f = f*f*f*8; yawDelta = dx*f; pitchDelta = dy*f` | `[LOCAL]` `bfk` 793-796 |
| Apply | `this.h.h.c(yawDelta, pitchDelta)` -> `Entity.turn` | sets `prevRotationYaw = rotationYaw`, then `rotationYaw += yaw` `[LOCAL]` (Entity method name `c`) |
| Interpolation for camera | EntityRenderer uses `prev + (cur-prev)*partialTicks` | partial ticks are **tick** fraction, not frame fraction, so the camera lerps between the last two frames with a tick-based weight; adds up to one frame of rotational lag `[LOCAL]` `[INFERRED]` |

Notes that matter for tuning:

- The recentre is a synchronous `SetCursorPos` in the render thread on every poll with movement. It
  costs a user32 call plus cursor state update; raw input removes the need for recentring while
  grabbed. `[LOCAL]` `[INFERRED]`
- LWJGL 2's Windows mouse and keyboard are message-based (`WindowsMouse`, `WindowsKeyboard`); it is
  not a DirectInput path. DirectInput appears only for controllers (`Controllers.poll()`). So the
  pointer stack, not a gamepad-style device read, is what we tune. `[LOCAL]`
- `Mouse.getDX` has already been filtered through Windows pointer ballistics. Turning "enhance
  pointer precision" off helps, but raw input bypasses it entirely. `[LOCAL]` `[INFERRED]`
- The camera path is per frame, so at high FPS its age is `~1/F` plus present latency. At 60 FPS that
  is 16.7 ms plus; at 240 FPS 4.2 ms plus. `[INFERRED]`
- `smoothCamera` (`avh.ap`, key `key.smoothCamera`) adds an exponential smoothing pass in `bfk`
  (lines 802-808) on top. Off by default; keep it off for latency. `[LOCAL]`

### 1.3 Button / key path (per tick)

`ave.s()` drains `Mouse.next()` and `Keyboard.next()` (lines 1247-1300) and dispatches them to the
current screen or the player's click handling. `Mouse.getEventDWheel` and button state are also consumed
there. `[LOCAL]`

`ave.s()` is only called from the tick loop:

```java
// ave.av() 702-703
for (int i = 0; i < this.Y.b; i++) {
   this.s();
}
```

`Y.b` is `elapsedTicks` clamped to 10 (`avl`). At any frame rate above 20 FPS, most frames execute zero
ticks and therefore drain **zero** input events. Consequences `[LOCAL]`:

- A left click waits for the next tick frame: 0-50 ms, average 25 ms, before the click handler runs.
- WASD/sneak/jump are polled with `Keyboard.isKeyDown` during the tick, so movement input has the same
  20 Hz quantization.
- The queue delays events and can drop them: `WindowsMouse.event_queue = new EventQueue(22)` is a
  22-byte record size, and `EventQueue` allocates 200 records (`QUEUE_SIZE = 200`). `putEvent`
  returns false when full and `WindowsMouse` ignores the result, so overflow is a silent drop. The
  per-poll `Mouse.readBuffer` is 1100 bytes = 50 records. With a 20 Hz drain and a 1000 Hz mouse,
  a long frame stall or GC pause is what fills it. `[LOCAL]`
- Raising FPS does not reduce this. Only draining events per frame (or acting on them earlier) does.

This is the single largest structural latency in 1.8.9 PvP, larger than vsync at 60 Hz, and it is
usually missing from latency discussions that focus on frame rate. `[LOCAL]` `[INFERRED]`

### 1.4 Present path

| Step | Evidence | Detail |
|---|---|---|
| `Display.update()` | `Display.java` 422-455 | `swapBuffers()` first, then `processMessages()`, then `pollDevices()` |
| Swap | `Display.swapBuffers` -> `drawable.swapBuffers()` -> `WindowsContextImplementation.swapBuffers` -> native `nSwapBuffers` | Research 02 lines 222-224: `lwjgl64.dll` imports **GDI32 `SwapBuffers`**, not `wglSwapBuffers` `[LOCAL]` |
| Swap interval | `Display.setSwapInterval` -> `WindowsContextImplementation.setSwapInterval` -> native `nSetSwapInterval` | Backed by `wglSwapIntervalEXT` on Windows; WGL_EXT_swap_control says interval 0 = not synchronized, 1 = one video frame minimum, default 1 `[LOCAL]` `[WEB]` |
| Game setting | `ave` calls `Display.setVSyncEnabled(this.t.t)` at startup and on toggle (lines 333, 1148); `avh.t` defaults true | `[LOCAL]` |
| Message pump | `WindowsDisplay.update()` -> native `nUpdate()` | PeekMessage/DispatchMessage loop; window proc handles WM_MOUSEMOVE, buttons, keys |
| Driver queue | up to 3 pre-rendered frames by default with NVIDIA low-latency mode off; "on" = 1; "ultra" removes the queue on pre-DX12 APIs | `[WEB]` ASCII.jp/NVIDIA summary; `[INFERRED]` applies to the OpenGL path |
| DWM | windowed/borderless OpenGL is composed by the desktop compositor; exclusive fullscreen is not | `[WEB]` flip-model docs describe DWM composition and Independent Flip for DXGI; `[INFERRED]` GDI/OpenGL present does not get DXGI Independent Flip |
| Scanout | display scans the front buffer line by line | half a refresh on average, one refresh worst case |

### 1.5 Queue inventory

| Queue / buffer | Depth or cap | Producer | Consumer | Latency term | Control |
|---|---|---|---|---|---|
| Windows pointer -> WM_MOUSEMOVE | coalesced, effectively 1+ per pump | OS / mouse driver | native `nUpdate` | 0-1 frame | raw input; pump more often |
| LWJGL mouse event queue | 200 records (22 B each); overflow drops | window proc | `Mouse.next` in `runTick` | 0-50 ms (tick) | drain per frame |
| Mouse delta accumulator | one poll's worth | `handleMouseMoved` | `Mouse.getDX` in renderer | 1 frame | read late / warp |
| Keyboard state | bit array | window proc | `Keyboard.isKeyDown` in tick | 0-50 ms | same tick limit |
| Driver pre-render queue | 1-3 frames | driver | GPU | 0-3 x GPU frame | pre-render 1 / fence / Reflex-like pacing |
| Swap chain back buffers | double buffer (+ driver) | GL | DWM / display | 0-1 refresh | swap interval 0 |
| DWM composition | 1 refresh | DWM | display | 0-1 refresh | exclusive fullscreen |
| Scanout + panel | 0-1 refresh + panel processing | display | eye | 0-1 refresh | monitor latency mode/overdrive |
| Tick accumulator | 0-50 ms | `avl` | `runTick` | 0-50 ms | per-frame event drain |
| GC / scheduler stalls | occasional | JVM / OS | everything | 10-300 ms | G1, Xms=Xmx, priority |

### 1.6 Budget model and worked numbers

Define, for the camera path:

```
L_camera = t_age_at_poll + t_poll_to_apply + t_render + t_present
t_present = t_driver_queue + t_vsync_wait + t_dwm + t_scanout
```

For the click path, add the tick quantizer:

```
L_click = t_tick_wait + t_age_at_poll + t_poll_to_dispatch + t_render + t_present
```

Estimates (all `[INFERRED]`, 60 Hz panel unless noted, `T = 16.7 ms`, `R = 16.7 ms`):

| Term | Default 1.8.9 (vsync on, windowed, pre-render 3) | Tuned (vsync off, cap refresh-3, queue 1, exclusive, raw) |
|---|---|---|
| Input age at poll | 0-17 (avg 8) | 0-8 (raw can be read at render) |
| Poll -> rotation applied | 17 (next frame) | 8 (same frame read) |
| Render CPU+GPU | 8-20 | 8-15 |
| Driver queue | 17-50 | 0-8 |
| Vsync wait | 0-17 | 0 |
| DWM | 17 | 0 |
| Scanout | 0-17 (avg 8) | 0-17 (avg 8) |
| **Camera total, typical** | **~80-110 ms** | **~25-45 ms** |
| Click tick wait | 0-50 (avg 25) | 0-50 (avg 25) unless drained per frame |
| **Click total, typical** | **~110-160 ms** | **~55-95 ms** |

At 144 Hz the tuned camera figure drops to roughly 15-25 ms; at 240 Hz roughly 10-18 ms. These are
models, not measurements. Section 5 is the plan to replace them with numbers.

---

## 2. Latency reduction catalogue

Every entry: mechanism, where it lands in our stack, expected effect, cost/risk.

### 2.1 Window and OS

**W1. Exclusive fullscreen instead of windowed/borderless.**
Mechanism: `Display.setFullscreen(true)` destroys and recreates the LWJGL window and switches the
display mode (`Display.java` 292-330 `[LOCAL]`); a fullscreen OpenGL window bypasses DWM composition,
removing up to one refresh. Windows 10 "Fullscreen Optimizations" may silently convert it to a
borderless flip window, so also disable FSO.
Where: launcher already passes `--fullscreen` (`launch.rs` `display_args` 214-229) `[LOCAL]`; agent
sets `SetWindowLongPtr`/window style only if we implement borderless; FSO disabled by the launcher with
the `DISABLEDXMAXIMIZEDWINDOWEDMODE` compatibility layer or the registry `AppCompatFlags\Layers`
value `[INFERRED]`.
Effect: up to one refresh (~17 ms at 60 Hz, ~7 ms at 144). Risk: alt-tab and multi-monitor friction;
exclusive mode can fail and fall back.

**W2. Disable fullscreen optimisations (FSO).**
Mechanism: FSO makes a fullscreen game run as a borderless window managed by DWM (Microsoft's
DirectX blog). `[WEB]` Disabling it restores the game's own exclusive path.
Where: launcher process creation (`__COMPAT_LAYER=DISABLEDXMAXIMIZEDWINDOWEDMODE`) or the registry
compat flag; verify with PresentMon or by checking the window style after launch `[INFERRED]`.
Effect: restores W1 when Windows would have intercepted. Risk: overlays/alt-tab change.

**W3. High-DPI awareness.**
Mechanism: Java 8 is not per-monitor DPI aware by default; DWM then bitmap-scales the window in
windowed mode, adding a compositor blit and blur. Declaring awareness makes the client own its pixels.
Where: agent `VMInit` -> `SetProcessDpiAwarenessContext(PER_MONITOR_AWARE_V2)` (Win10 1703+), fallback
`SetProcessDPIAware()`; must run before the game window exists. `[INFERRED]`
Effect: removes a scaling pass in windowed mode; neutral in true fullscreen. Risk: GUI layout must use
the real framebuffer size (1.8.9 already scales its GUI from display size).

**W4. Borderless window only when it is genuinely cheaper.**
Mechanism: for DXGI flip-model apps borderless can reach Independent Flip, but LWJGL presents through
GDI `SwapBuffers`, so the DXGI bypass does not apply `[LOCAL]` `[WEB]` `[INFERRED]`. Borderless is then
composed by DWM and costs about a refresh. Use it for convenience, not for latency; exclusive is the
latency mode.
Where: launcher window mode setting; agent can restyle the window if we want a borderless option.

### 2.2 GL and present

**G1. `wglSwapIntervalEXT(0)` (vsync off).**
Mechanism: WGL_EXT_swap_control: interval 0 means swaps are not synchronised to the video frame; 1
means at least one frame period per swap. `[WEB]` Default in the spec is 1; LWJGL starts at 0 but
Minecraft sets 1 because `enableVsync` defaults true. `[LOCAL]` `[WEB]`
Where: helper at the first `ave.h()` frame (context current) calls `Display.setVSyncEnabled(false)`
and forces `avh.t = false`; or agent reads `ojbs.vsync` and the helper applies it.
Effect: removes the vblank wait, the biggest single present term. Risk: tearing; mitigate with a cap
and/or VRR.

**G2. Frame cap just under refresh.**
Mechanism: with vsync off the CPU can run ahead and grow the driver queue; a cap below refresh keeps
the present queue shallow and avoids beating against vblank. The launcher already resolves
`refresh - 3` (`FPS_CAP_HEADROOM`, `launch.rs` 259-262, 306-312 `[LOCAL]`).
Where: helper patches/redirects `Display.sync(int)` in `ave` to our limiter (see G4).
Effect: keeps latency at queue depth ~1 instead of 2-3; small FPS loss. Risk: cap too low wastes
headroom; cap exactly at refresh can stutter.

**G3. Queue depth 1 via a GL fence or `glFinish`.**
Mechanism: after the swap, insert `glFenceSync`; before the next frame's first draw, `glClientWaitSync`
with a timeout. The CPU cannot get more than one frame ahead of the GPU, so the driver queue stays at
1 even without driver settings. `glFinish` before swap does the same by blocking on the GPU, at the
cost of a full stall.
Where: helper GL code at `ave.h()` (after swap, insert) and `bfk.a` entry (wait); or the Rust swap
detour described in research 02 (A: hook GDI `SwapBuffers` in `lwjgl64.dll`).
Effect: removes up to two frames of queue on GPU-bound systems. Risk: on a slow GPU the CPU idles and
throughput can drop; fence timeout must fall back to no wait. `[INFERRED]`

**G4. Precise limiter (sleep then spin).**
Mechanism: LWJGL `Sync.sync` does `Thread.sleep(1)` in a loop then `Thread.yield`, with a 1 ms
running average; on a 15.6 ms tick that overshoots badly. `[LOCAL]` Our limiter computes the deadline
from `System.nanoTime`, sleeps until 1-2 ms before it, then spins (or `Thread.yield`s), with a configurable
spin budget.
Where: transformer `redirect=ave#...Display.sync...` is not available (static call owner is
`org/lwjgl/opengl/Display`), but the transformer supports `redirect=<class>#<method><desc>=<class>#<method><desc>` inside one class: redirect `org/lwjgl/opengl/Display#sync(I)V` to `ojbs/Bridge#sync(I)V` in `ave`. `[LOCAL]` (transformer docs, `transformer.rs` 51-57, 96-120)
Effect: removes 5-15 ms of overshoot/jitter when capping; matters more the higher the refresh.
Risk: spin burns CPU on low-end; default spin 1 ms, off on battery.

**G5. Swap interval readback / driver low-latency settings.**
Mechanism: NVIDIA "Low Latency Mode" = pre-rendered frames 1; "Ultra" also flushes the queue on pre-DX12
APIs. AMD has Anti-Lag / Anti-Lag 2 (game-integrated) and a flip-queue setting. `[WEB]`
Where: not settable portably from inside the process; the launcher can show the recommended driver
profile and the agent logs what it can query. Do not ship driver hacks; implement G3 in-process
instead. `[INFERRED]`

**G6. Do not call `glFinish` globally.**
Mechanism: `glFinish` waits for all GPU work; useful only as a deliberate queue-1 throttle (G3) or for
measurement. Vanilla 1.8.9 does not call it (no matches in the decompiled tree `[LOCAL]`). Keep it off
by default; expose it as a diagnostic.

### 2.3 Timing, threads, GC

**T1. `timeBeginPeriod(1)` / `NtSetTimerResolution(0.5 ms)`.**
Mechanism: Windows' default scheduler tick is ~15.6 ms, so `Sleep(1)` can sleep 15.6 ms. Raising the
resolution improves wait precision for this process (since Windows 10 2004 the benefit is per process).
`[WEB]`
Where: agent `VMInit` loads `winmm.dll!timeBeginPeriod(1)` and optionally
`ntdll.dll!NtSetTimerResolution(5000, TRUE, &cur)`; `timeEndPeriod(1)` on `VMDeath`/unload.
Effect: makes the limiter and any sleep-based wait accurate; 5-15 ms of jitter gone. Risk: more timer
interrupts (power); acceptable in a game, off in menus if desired.

**T2. Thread and process priority.**
Mechanism: `SetPriorityClass(ABOVE_NORMAL_PRIORITY_CLASS)` and
`SetThreadPriority(THREAD_PRIORITY_ABOVE_NORMAL)` on the render thread; optionally MMCSS
`AvSetMmThreadCharacteristics("Games")`, which gives the thread the multimedia scheduling class.
Where: agent `VMInit` (process) and first frame hook (current thread). `[INFERRED]`
Effect: fewer timeslice losses against chunk workers, GC threads and background apps; 1-5 ms on a busy
machine. Risk: starving the integrated server or driver threads if set too high; never `TIME_CRITICAL`.

**T3. G1 with a low pause target and `-Xms = -Xmx`.**
Mechanism: a fixed heap avoids expansion pauses; G1's pause target bounds stop-the-world work. The
launcher already emits `-XX:+UseG1GC -XX:MaxGCPauseMillis=20 -XX:G1NewSizePercent=20
-XX:G1ReservePercent=20 -XX:ParallelGCThreads<=4 -XX:+PerfDisableSharedMem` (`launch.rs` 329-346).
`[LOCAL]`
Where: `launch.rs` `jvm_args`; add `-Xms<same as Xmx>`, consider `-XX:+DisableExplicitGC`,
`-XX:ConcGCThreads=1`, `-XX:+ParallelRefProcEnabled`.
Effect: removes 50-300 ms full-GC hitches on a 2-4 GB heap; the average FPS barely moves, the 1% low
and the input hitch move a lot. Risk: a too-small pause target makes G1 do more frequent young GCs;
20 ms is a sane floor for 1.8.9.

**T4. Use a modern 8u.**
Mechanism: G1 fixes and Windows timer fixes land in later 8u builds. The launcher pins Java 8 by design
(`launch.rs` 385-433 `[LOCAL]`); prefer the newest 8u available, not the oldest.

### 2.4 Input

**I1. Raw mouse input.**
Mechanism: `RegisterRawInputDevices` with `RAWINPUTDEVICE{usUsagePage=1, usUsage=2, dwFlags=0,
hwndTarget=game hwnd}`; WM_INPUT carries `RAWMOUSE` with relative `lLastX/lLastY`, unaffected by pointer
ballistics and without the recentre dance. Lunar does exactly this: native `nToggleRawInput(hwnd, flag)`,
a `WM_INPUT` handler in `WindowsDisplayMixin`, and `WindowsMouseMixin.bridge$handleMouseMovedRelative`
feeding the existing accumulator. `[LOCAL]` Lunar source `src/reference/.../WindowsDisplayMixin.java`,
`.../WindowsMouseMixin.java`; Lunar's `general.json` ships `rawMouseInput: true` `[LOCAL]`.
Where (ours): Rust agent `latency.rs` creates a hidden message-only window on a dedicated thread,
registers raw input with `RIDEV_INPUTSINK`, accumulates deltas in atomics; helper `Bridge.getRawDX/DY`
reads and clears them; transformer redirects `Mouse.getDX()I` / `Mouse.getDY()I` inside `avf` to those
methods (needs `inspect=` to cover `avf`, or a dedicated transform target).
Effect: removes pointer acceleration and the per-poll `SetCursorPos`; 0-8 ms and much better
consistency. Risk: must keep legacy WM_MOUSEMOVE for GUI cursor position; do not use
`RIDEV_NOLEGACY`.

**I2. Mouse smoothing / acceleration off.**
Mechanism: Windows "Enhance pointer precision" applies to WM_MOUSEMOVE; Minecraft's `smoothCamera`
adds its own lerp. Raw input (I1) bypasses the former; keep `smoothCamera` false for the latter.
Where: raw input in agent; `smoothCamera` is a game setting (can be forced off by the helper).
Effect: predictability more than milliseconds. Risk: users who like acceleration lose it; make it a
toggle.

**I3. Per-frame event drain.**
Mechanism: drain `Mouse.next()`/`Keyboard.next()` every frame into a latch (latest button state plus
press timestamp) instead of only in `runTick`. The tick handler then reads the latch with no queue
delay. This does not beat the 20 Hz simulation, but it removes the extra frame of queue age and gives
an honest click timestamp for ordering.
Where: transformer mixin at `ave.h()` head or a new per-frame hook; helper/agent latch. `[INFERRED]`
Effect: up to one frame on click/key processing. Risk: must preserve event order and not double
dispatch; screens rely on `Mouse.next` semantics.

**I4. Early click action (aggressive).**
Mechanism: on button-down, timestamp and (optionally) trigger the swing/attack immediately instead of
waiting for the tick. The server still validates at tick boundaries; this only changes what the client
sends and how it feels.
Where: agent/helper hook. Risk: anti-cheat and server-side ordering; only with a clear opt-in. Probably
out of scope for v1.

### 2.5 Render and content

**R1. Reduce GPU-bound frame time.**
Mechanism: lower render distance, particles, clouds, entity shadows, AA/shaders, or render scale.
Latency ≈ frame time, so every ms of frame time removed is a ms of latency (until display-bound).
Where: OptiFine settings profile in the launcher; helper can reflect OptiFine GameSettings fields.
`[LOCAL]` OptiFine runtime is research 32.
Effect: large on low-end. Risk: visual quality.

**R2. OptiFine settings that add latency or spikes.**
- `Smooth FPS`: a frame-rate quantizer/limiter. Any limiter can only add waiting; off for latency.
  `[INFERRED]` (option exists; `Config.isSmoothFps()` reads `gameSettings.ofSmoothFps` `[LOCAL]`)
- `Chunk Updates`: the per-frame chunk rebuild budget; default 10 ticks between builds in the Lunar
  map (`research/70` R? / `research/26`), higher values reduce throughput but also reduce per-frame
  spikes. For latency, one update per frame and smooth pacing is better than a burst. `[LOCAL]`
- `AA` / `FXAA`, shaders, `Smooth World`, `Dynamic Lights`: more GPU work or more frame-time variance.
- `Fast Render`: extra fullscreen passes; can be a win or a loss depending on the scene; measure.
Where: launcher profile JSON (`crates/ojbs-launch/assets/lunar-config/game/Default/...`) and/or helper
reflection at startup.
Effect: 5-30 ms on low-end; risk is visual.

**R3. HUD cost and HUD caching.**
The helper already caches the HUD in an FBO with a 20 Hz redraw floor (`OjbsHelper` lines 214, 297,
1499-1509; `research/36`, `research/70` R2, `research/73`). `[LOCAL]` Keep HUD drawing out of the world
pass; a cheaper HUD means shorter frame time and less chance of missing a present deadline.

**R3b. Avoid extra full-screen post passes in the helper.**
`research/72` documents the post-effect runtime (one shader pipeline per target, temp FBO + blit).
Each pass is GPU time in the present path; a latency mode should reduce passes, not add them.

**R4. Chunk rebuild spikes.**
`bfr.updateChunks(finishTimeNano)` is called from the renderer with a deadline derived from
`max(60, min(measured FPS, cap))` (`bfk` 828-832 `[LOCAL]`). At low FPS the deadline grows and chunk
uploads eat the frame. Cap chunk work in the low-latency profile (OptiFine chunk updates 1, lazy
chunk loading) to protect frame time. `[LOCAL]` `research/70`.

**R5. OptiFine `waitForServerThread()` in singleplayer.**
OptiFine's patched renderer waits for the integrated server thread before finishing the frame
(`research/25` section 1, `[LOCAL]`). In singleplayer that couples render latency to server tick time.
Nothing to do in multiplayer; in singleplayer, a faster server tick (GC, chunk gen) helps.

### 2.6 Driver and owner settings outside the client

These are not ours to set programmatically, but the launcher can show a checklist:

- NVIDIA Control Panel: Low Latency Mode = On (or Ultra on pre-DX12), Power Management = Prefer
  maximum performance, Vsync = Off (or "Fast" only if tearing is unacceptable), Texture filtering
  quality = Performance. `[WEB]` for the pre-render meaning.
- AMD Adrenalin: Anti-Lag (or Anti-Lag 2 in supported games), Radeon Chill off, Enhanced Sync off when
  capping. FSR3 docs explicitly warn Anti-Lag can fight frame pacing when FG is on. `[WEB]`
- Windows: Enhance pointer precision off, Game Mode on/off measured, HAGS measured, fullscreen
  optimisations off for the JVM executable if we do not set the compat layer ourselves.
- Monitor: overdrive/low-latency mode ("instant"/"fastest" overdrive can overshoot; tune), VRR on if
  the owner wants tear-free without vsync.
- Mouse: 1000 Hz polling or higher, no vendor smoothing, no Windows acceleration.

### 2.7 Implementation map

| Knob | Property today | Launcher file | Game-side site | Mechanism |
|---|---|---|---|---|
| Mode master | `ojbs.lowLatency` | `launch.rs` 241 | agent `lib.rs` config parse | gate all below |
| FPS cap | `ojbs.fpsCap` | `launch.rs` 243 | `ave` `Display.sync` redirect | G2/G4 |
| Vsync | `ojbs.vsync` | `launch.rs` 245 | helper at `ave.h()` | G1 |
| Pre-render | `ojbs.prerenderedFrames` | `launch.rs` 247 | helper fence at `ave.h()`/`bfk.a` | G3 |
| Exclusive FS | `ojbs.exclusiveFullscreen` | `launch.rs` 249 | agent `latency.rs` window style + `Display.setFullscreen` | W1/W2 |
| Timer resolution | `ojbs.timerResolution` | `launch.rs` 251 | agent `VMInit` | T1 |
| Raw input | `ojbs.rawInput` | `launch.rs` 253 | agent hidden window + `avf` redirect | I1 |
| GC preset | `ojbs.gcPreset` | `launch.rs` 255 | `jvm_args` | T3 |
| (new) swap fence | - | `launch.rs` | helper/agent | G3 |
| (new) precise limiter | - | `launch.rs` | `Display.sync` redirect | G4 |
| (new) thread priority | - | `launch.rs` | agent `VMInit`/frame | T2 |
| (new) DPI aware | - | `launch.rs` | agent `VMInit` | W3 |
| (new) per-frame drain | - | - | `ave.h()`/`ave.s()` mixin | I3 |
| (new) camera warp | - | `launch.rs` | helper FBO/post shader | section 3/4 |

---

## 3. Frame generation and latency

### 3.1 Interpolation (the DLSS 3 / FSR 3 model)

A generated frame sits **between** two real frames. To show frame N, the system may first need frame
N+1 (the second endpoint of the interpolation). With `k` generated frames per real frame:

```
real frame period              T = 1/F
generated interval             T/(k+1)
output rate                    (k+1)F
newest real content age        ~T (must wait for the next real frame)
added latency (first order)    dL ~= T
```

Why: the click that changes frame N+1 cannot appear before N+1 is rendered; with interpolation the
whole N..N+1 sequence is paced out over one extra real period. The exact penalty depends on pacing and
on whether a Reflex-like mechanism trims the queue. Reported measurements bracket it:

- DLSS 3 FG in Cyberpunk: 72 fps upscaled, no FG, 47 ms; FG at 112 fps, 63 ms (+16 ms) `[WEB]`
- DLSS 3 FG in F1 22: +11 ms despite +40 fps `[WEB]`
- FSR 3 FG in Immortals of Aveum: 95.2 ms -> 122.7 ms (+27.5 ms) at a 60 fps base `[WEB]`
- AMD's own FSR 3 tables: 90 fps base, 48 ms -> 55 ms with FG at 164 fps (+7 ms) `[WEB]`

So `dL` is roughly `0.3-1.5 T`, scaling with the **base** frame time, not the output frame rate.
Doubling the displayed frame rate does not halve the input age; it can increase it.

### 3.2 Extrapolation and late warp

Extrapolation does not wait for N+1. It takes the last rendered frame N and shifts it toward the input
sampled at present time `t_p`:

```
warp angle      dtheta = omega * (t_p - t_N)
pixel shift     du  = dtheta * (W/2) / tan(fov/2)
added latency   dL ~= -(t_p - t_N) + t_warp      (can be negative vs no warp)
error           e ~= omega * dt * disocclusion_fraction
```

NVIDIA Reflex 2 Frame Warp is this idea: CPU computes the newer camera from the latest mouse input and
warps the just-rendered frame right before scanout, with depth/colour-based in-painting `[WEB]`. It
reports up to 75% latency reduction in the demo (56 -> 14 ms at 4K on RTX 5070) `[WEB]`; treat the
number as marketing for a specific scene, but the direction is real.

For our fixed-function stack, a depth-aware reprojection is implementable: read the depth buffer,
reconstruct view-space position, apply the yaw/pitch delta, sample the colour buffer; where the
reprojected sample is occluded or outside the screen, clamp to the original pixel or the previous
frame. Small angles (< 1-2 degrees) hide almost all error.

### 3.3 When frame generation helps

| Regime | What FG does | Latency verdict | Enable? |
|---|---|---|---|
| Display-limited (GPU idle waiting on refresh) | fills refresh slots, smooths motion | adds queue age; no throughput gain | Only for visual smoothness, never for latency |
| GPU-limited | more displayed frames per real frame | +T; base fps is the feel | Only if base >= 60 and not competitive |
| CPU-limited | output fps rises but real frames do not | no latency improvement; stutter unchanged | Only for visual smoothness in singleplayer |
| Competitive / PvP | doubles visual fps, doubles input age | strictly worse | Never |
| Low-end / iGPU | FG cost is a large share of a saturated GPU | +T plus FG compute | Never; cut settings or render scale instead |

The rule we should encode:

```
enable_interpolation_fg =
      singleplayer_or_non_competitive
   && base_fps >= 60            // AMD's own recommendation [WEB]
   && gpu_utilization < 85%      // leave headroom for the FG pass
   && display_hz >= 2*base_fps   // otherwise no visible benefit
   && fg_gpu_cost < 0.15 * T
   && user_accepts_extra_latency
```

### 3.4 Low-end PCs specifically

Rough GPU cost estimates at 1080p (all `[INFERRED]` from bandwidth and pass counts):

| Technique | iGPU (UHD 620 class, ~25 GB/s) | GTX 1050 class (~112 GB/s) | RTX 3060 class |
|---|---|---|---|
| Depth-reprojection warp, 1 pass | 1-2 ms | < 0.5 ms | < 0.3 ms |
| Lightweight optical-flow interpolation (3-5 passes) | 5-10 ms | 2-4 ms | 1-2 ms |
| FSR3-class optical flow + interpolation | 8-15 ms | 3-6 ms | 2-3 ms |

At 30 fps base (T = 33 ms), a 10 ms FG pass is 30% of the frame budget and pushes latency to
43 ms + pacing. That is why "60 fps with FG" on an iGPU feels worse than 45 fps without it. On a
GTX 1050 at 60 base, a 3 ms interpolation pass is affordable for singleplayer; on an RTX 3060 it is
nearly free. The lower the tier, the more the answer is "render fewer pixels, not more frames".
Lossless Scaling-style external FG is worse for latency: it captures the window, generates, and
presents, adding capture and a present queue on top. `[INFERRED]`

### 3.5 Hiding the latency that FG adds

If we ever enable interpolation, these are the mitigations that keep the *input* feeling fresh even
while the world is one frame old:

1. **Composite HUD and input feedback after generation.** Crosshair, CPS, hit markers, keystrokes,
   click flashes drawn at present time from the freshest input. AMD's FSR3 guidance recommends an
   engine callback for display-rate UI exactly for this reason. `[WEB]` Our HUD-cache FBO already
   separates HUD drawing (`research/36`, `research/73`).
2. **Late input latching.** Sample raw mouse right before present/warp, not at frame start. The warp
   uses the freshest delta; the next frame starts from the same accumulator without double-applying.
3. **Queue depth 1.** Never more than one real frame in flight; a generated frame must not add a
   second real frame of queue.
4. **Extrapolation with a disocclusion mask.** Depth-aware clamp/edge extend; skip the warp where the
   reprojected sample is occluded.
5. **Warp only the world, not the HUD.** If that is too invasive, warp everything and redraw the
   crosshair at its true position afterwards.
6. **Never generate the frame the player is aiming with.** The newest real frame is what the aim
   reads; generated frames are for motion perception only.

### 3.6 What is possible in our stack

- DLSS FG: impossible. Needs DX12/Vulkan, motion vectors, and RTX 40 tensor cores `[WEB]`.
- FSR 3 FG: needs a DX12/Vulkan swapchain integration `[WEB]`; not available in a fixed-function OpenGL
  1.8.9 client.
- Driver AFMF: DirectX 11/12 only `[INFERRED]`.
- Lossless Scaling: works on any window but adds capture + present latency, and its GPU cost lands on
  the same GPU `[INFERRED]`.
- **Our own reprojection/warp in the helper**: possible, cheap, and the only variant that can reduce
  camera latency. That is the recommendation.

---

## 4. Lunar One low-latency mode design

### 4.1 Config schema

Extend the existing `LowLatencySettings` (`launch.rs` 268-301 `[LOCAL]`) rather than inventing a
second profile:

```text
LowLatencySettings (existing)          new fields
  enabled                               swap_fence: bool        // G3
  fps_cap                               precise_limiter: bool   // G4
  vsync                                 spin_ms: u32            // G4
  pre_rendered_frames                   thread_priority: bool   // T2
  exclusive_fullscreen                  dpi_aware: bool         // W3
  timer_resolution                      disable_fso: bool       // W2
  gc_preset                             per_frame_input: bool   // I3
  raw_input                             camera_warp: bool       // 3.2
                                        warp_max_px: u32
                                        frame_gen: Off|Auto|Force
                                        hud_after_gen: bool
                                        latency_probe: bool
                                        render_scale_pct: u32
```

Persisted in `crates/ojbs-launch/src/gui/config.rs` (`LowLatencyConfig`, lines 115-176 `[LOCAL]`),
resolved per launch in `main.rs` (`resolve_low_latency`, 306-340 `[LOCAL]`), passed as one
`-Dojbs.*` property per knob (`launch.rs` 347-369 `[LOCAL]`).

### 4.2 Defaults per hardware tier

Tier detection (new `crates/ojbs-launch/src/hardware.rs`): GPU name/VRAM via DXGI or WMI, logical
cores, RAM, refresh rate. Suggested classification `[INFERRED]`:

- **Low**: integrated GPU, or VRAM < 2 GB, or measured in-game FPS < 60 at 1080p.
- **Mid**: discrete GPU 2-6 GB, 60-144 Hz.
- **High**: discrete GPU >= 8 GB, 144 Hz+.

| Knob | Low-end | Mid | High |
|---|---|---|---|
| vsync | off | off | off (VRR users: off) |
| fps cap | min(60, refresh-3) | refresh-3 | refresh-3 |
| pre-render / fence | 1 / on | 1 / on | 1 / on |
| exclusive fullscreen | on when fullscreen | on when fullscreen | on when fullscreen |
| disable FSO | on | on | on |
| raw input | on | on | on |
| timer resolution | on | on | on |
| thread priority | above normal | above normal | above normal |
| DPI aware | on | on | on |
| GC preset | on, Xms=Xmx | on, Xms=Xmx | on, Xms=Xmx |
| per-frame input drain | on | on | on |
| camera warp | on, cap 2 px | on, cap 2 px | on, cap 1.5 px |
| frame gen (interpolation) | off | auto (only if base >= 90 and singleplayer) | auto (base >= 90) |
| HUD after gen | n/a | on | on |
| render scale | 75-100% | 100% | 100% |
| smooth FPS | off | off | off |
| chunk updates | 1 | 1 | 1-2 |

Rationale: the present-path knobs are tier-independent; the differencing knobs are render scale (only
low), frame gen (never low), and warp cap (higher fps -> smaller delta -> tighter cap).

### 4.3 Behaviour matrix

| Situation | Mode behaviour |
|---|---|
| Windowed / borderless | keep fps cap + fence + raw input; skip exclusive-FS-only claims; latency ~1 DWM refresh higher |
| Exclusive fullscreen | all knobs; DWM term removed |
| VRR display | vsync off, cap inside VRR range (refresh-3), no tearing |
| Fixed 60 Hz | vsync off + cap 57; tearing possible but input age lower |
| Menu / alt-tabbed | restore vsync 1 and 30 fps menu cap (the game already caps menus at 30, `ave.j()` `[LOCAL]`) |
| Singleplayer | allow frame gen only here; `waitForServerThread` may dominate, so also tune server tick |
| Multiplayer / competitive | frame gen forced off; warp allowed but capped |
| Agent missing | launcher still passes the properties; no game-side effect (the game stays vanilla) |
| GL context not current | helper defers all GL calls to the first `ave.h()` frame |

### 4.4 Implementation files

| File | Role |
|---|---|
| `crates/ojbs-launch/src/launch.rs` | extend `LowLatencySettings`, property constants, `jvm_args`, `summary` (exists, 240-389) |
| `crates/ojbs-launch/src/gui/config.rs` | persisted mirror (exists, 115-176) |
| `crates/ojbs-launch/src/main.rs` | resolution, tier defaults, `--print-latency-plan` (exists, 306-370) |
| `crates/ojbs-launch/src/hardware.rs` | **new**: GPU/CPU/RAM/refresh detection and tier |
| `crates/ojbs-agent/src/lib.rs` | parse the new `ojbs.*` properties into agent config; arm the hooks |
| `crates/ojbs-agent/src/latency.rs` | **new**: Win32 latency module - timer resolution, DPI, priority/MMCSS, raw-input hidden window + atomics, WndProc helpers, swap interval via `opengl32.dll!wglGetProcAddress("wglSwapIntervalEXT")` |
| `crates/ojbs-agent/src/hooks.rs` | new hook points: `ave.h()` present marker, `avf.c()` mouse read, `bfk.a` camera apply |
| `crates/ojbs-agent/src/transformer.rs` | rules: redirect `Mouse.getDX/getDY` in `avf`; redirect `Display.sync(I)V` in `ave` to `ojbs/Bridge.sync`; mixin at `ave.h()` head for the probe/present marker |
| `crates/ojbs-agent/src/render.rs` | present-stage push (HUD after warp, probe markers) |
| `java/ojbs-helper/src/ojbs/ingame/Boot.java` | native declarations (`rawDX`, `rawDY`, `sync`, `swapInterval`, `fence`, `probe`) |
| `java/ojbs-helper/src/OjbsHelper.java` | FBO capture, warp shader, HUD composite, crosshair redraw |
| `java/ojbs-helper/src/OjbsWorld.java` | unchanged (world-space overlay) |
| `crates/ojbs-agent/Cargo.toml` | add `windows` crate features (`Win32_UI_WindowsAndMessaging`, `Win32_UI_Input`, `Win32_Graphics_Gdi`, `Win32_Graphics_OpenGL`, `Win32_System_Threading`, `Win32_Media`) |

The `windows` crate is already in the workspace through the HUD platform code
(`crates/ojbs-hud/src/platform.rs` uses Win32 window APIs `[LOCAL]`), so this is a dependency reuse,
not a new stack.

### 4.5 Failure modes and fallbacks

- `wglSwapIntervalEXT` missing: log once, leave the driver default; the fence and cap still work.
- Raw input registration fails (no window yet): retry at the first frame hook; fall back to WM_MOUSEMOVE.
- Exclusive fullscreen fails or the user alt-tabs: restore windowed mode, keep all other knobs.
- Fence timeout on a slow GPU: disable the fence for the session (log once); never hang the render thread.
- Timer resolution denied: continue with the default tick; the limiter spin budget compensates.
- Transformer rule fails: class bytes unchanged (the pipeline fails closed `[LOCAL]` `transformer.rs` docs); the game stays vanilla.
- Frame gen (if ever on): if the generated frame misses its present slot, drop it and present the real frame; never queue.

---

## 5. Measurement plan without LDAT

LDAT/Reflex Analyzer are hardware latency probes; 1.8.9 has no Reflex integration. We can still measure
properly, at three levels of rigor.

### 5.1 In-process instrumentation (cheap, per-frame)

Add a latency probe in the agent (Rust, `QueryPerformanceCounter`) at these points, written as CSV
when `-Dojbs.latencyProbe=on`:

```
t0  WM_INPUT / WM_MOUSEMOVE arrival (raw input thread or WndProc)
t1  Mouse.getDX read (avf.c entry)
t2  rotation applied (bfk after Entity.turn)
t3  world render done (bfk.b return)
t4  HUD done / ave.h entry
t5  SwapBuffers entry and return
t6  DwmFlush return (windowed only)
```

Derived per frame: input age `t1-t0`, apply delay `t2-t1`, render `t3-t2`, present `t5-t3`, and the
full software path `t5-t0`. Report p50/p95/p99 and the 1% worst frames, not averages. This is relative
truth: it cannot see the display, but it ranks configurations reliably.

### 5.2 Click-to-photon approximation (software)

Record `WM_LBUTTONDOWN` time (`GetMessageTime` or QPC in the WndProc/raw thread) and the time the
resulting visible change is submitted (`SwapBuffers` return). Draw a white flash at the present stage
so the frame is unambiguous. Estimate display time as:

```
t_display ~= t_swap_return + (vsync ? time_to_next_vblank : scanout/2) + panel_processing
```

Absolute error is about one frame; the A/B delta between configs is much more accurate. Use it to
compare vsync on/off, pre-render 1/3, exclusive/windowed, raw/legacy.

### 5.3 Camera-turn sampling (software, high precision for the input half)

Inject a known mouse delta (SendInput or a scripted raw event), log yaw before each frame until it
changes, and find the first frame whose yaw moved by >= 50% of the expected delta. That gives
input-to-simulation delay. Combine with the present timestamp for input-to-submit. Repeat 50 times per
config; median and IQR.

### 5.4 High-speed camera / photodiode (ground truth, for the owner)

Two methods, described so they can be run without buying an LDAT:

1. **Phone camera.** 240 fps (4.17 ms per frame) is the minimum; 960 fps (1.04 ms) is ideal. Dark room,
   screen and mouse button LED both in frame, manual or electronic shutter, 10 clicks. Count the
   frames between the LED lighting and the screen flash. Median and IQR. Error is one camera frame.
2. **Photodiode + microcontroller.** A photodiode taped to the screen corner where the flash is drawn,
   and the mouse switch wired to a digital input (or a small solenoid tapping the button). An Arduino
   (or any MCU) records both edges with `micros()`; precision is sub-0.1 ms. This is essentially a
   home-made LDAT and is the best value for money.

For frame-generation tests, measure camera **motion-to-photon** (turn the mouse by a known angle, film
the crosshair/world moving) rather than click-to-flash: it is the metric frame gen affects.

### 5.5 Experiment matrix

| Axis | Values | Metric |
|---|---|---|
| Vsync | on / off / VRR | click-to-photon, camera-to-photon |
| Cap | refresh / refresh-3 / 60 / uncapped | p50, p99 |
| Pre-render / fence | driver default / 1 / fence | queue depth proxy (t5-t3) |
| Display mode | windowed / borderless / exclusive | DWM term (t6-t5) |
| Input | legacy / raw | input age (t1-t0), jitter |
| Timer | default / 1 ms / 1 ms + spin | limiter overshoot |
| GC | default / G1 preset | p99, max hitch |
| OptiFine | smooth FPS on/off, chunk updates, AA, shaders | frame time distribution |
| Frame gen | off / warp only / interpolation | camera-to-photon, artifacts |

Protocol: same world spot, same render distance, 5 minutes per cell, warm JVM, no background apps,
fixed GPU clocks where possible. Report deltas with confidence intervals; never compare absolute
numbers across different monitors.

---

## 6. Ranking: top-12 latency wins

Impact is an estimated reduction in end-to-end latency for a typical case; effort is S (config/flag),
M (helper/agent code), L (new render path).

### 6.1 Low-end PC (iGPU or old dGPU, 30-60 fps, 60 Hz)

| # | Win | Impact | Effort |
|---|---|---|---|
| 1 | Vsync off + cap refresh-3 (G1/G2) | 17-50 ms | S |
| 2 | Queue depth 1 / pre-render 1 (G3) | 17-33 ms | S-M |
| 3 | Exclusive fullscreen + FSO off (W1/W2) | 17 ms | S |
| 4 | Reduce render cost: render scale 75%, AA/shaders off, chunk updates 1, smooth FPS off (R1/R2) | 10-30 ms (raises fps) | M |
| 5 | 1 ms timer + precise limiter (T1/G4) | 5-15 ms jitter | S |
| 6 | G1 + Xms=Xmx (T3) | removes 50-300 ms hitches | S |
| 7 | Raw input (I1) | 0-8 ms + consistency | M |
| 8 | Thread/process priority (T2) | 1-5 ms | S |
| 9 | Per-frame input drain (I3) | 0-17 ms on click | M |
| 10 | HUD caching / no extra post passes (R3/R3b) | keeps frame time | S |
| 11 | DPI awareness (W3) | windowed only | S |
| 12 | Camera warp (3.2) | 5-15 ms camera at 30-60 fps, artifacts | L |

Frame generation is not on this list on purpose: on a low-end PC it is a net loss (section 3.4).

### 6.2 High-end PC (modern dGPU, 144-360 Hz)

| # | Win | Impact | Effort |
|---|---|---|---|
| 1 | Vsync off + cap refresh-3 (G1/G2) | 7-20 ms | S |
| 2 | Queue depth 1 / pre-render 1 (G3) | 7-20 ms | S-M |
| 3 | Exclusive fullscreen + FSO off (W1/W2) | 4-7 ms | S |
| 4 | 1 ms timer + precise limiter (T1/G4) | 2-8 ms | S |
| 5 | Raw input (I1) | 1-5 ms | M |
| 6 | Camera warp with tight cap (3.2) | 3-8 ms camera | L |
| 7 | G1 + Xms=Xmx (T3) | hitch removal | S |
| 8 | Thread priority/MMCSS (T2) | 1-3 ms | S |
| 9 | HUD composite after present (R3) | 1-3 ms | M |
| 10 | Per-frame input drain (I3) | 0-17 ms on click | M |
| 11 | VRR tuning: cap inside range, no vsync (G2) | tear-free + low age | S |
| 12 | Frame gen only for singleplayer visuals (never for latency) | - | S |

### 6.3 Do-not-do list

- Frame generation in PvP or on an iGPU.
- Triple buffering, pre-render > 1, or an uncapped FPS with vsync off (queue grows).
- `glFinish` every frame as a default (throughput collapse).
- Vsync on plus an FPS cap (double wait).
- A cap exactly at refresh with vsync off (beating against vblank).
- Setting the process to `TIME_CRITICAL` (starves driver/GC/server threads).
- Chasing render micro-optimisations before the present path is fixed.

---

## 7. Open questions

- Does LWJGL's GDI swap path ever reach a DWM Independent Flip equivalent on Windows 11? Microsoft's
  docs only cover DXGI; PresentMon can answer empirically on the owner's machine. `[WEB]` `[INFERRED]`
- Exact OptiFine "Smooth FPS" implementation: the installer ships xdelta patches, so the patched
  `GameSettings`/renderer code could not be read directly; `Config.isSmoothFps()` is the only local
  anchor. Behaviour is described as a limiter, which is the only thing a smooth-FPS feature can be.
  `[LOCAL]` `[INFERRED]`
- Whether `glFenceSync` on the GDI swap path actually throttles the driver queue or only the GL
  command stream. Needs a live A/B with the probe.
- Exact DWM composition cost for this OpenGL path at 60/144/240 Hz, measured with `DwmFlush` +
  photodiode.
- How much of click latency is tick quantization vs network vs server in real PvP: instrument the
  client, then compare with server-side swing timestamps.

---

## Appendix A - Local evidence index

- Vanilla 1.8.9 jar: `%APPDATA%\.minecraft\versions\1.8.9\1.8.9.jar`, decompiled to
  `%TEMP%\swarm\latency\out-vanilla\` (`ave`, `avl` Timer, `avh` GameSettings, `avf` MouseHelper,
  `bfk` EntityRenderer, `bfr` RenderGlobal).
- LWJGL 2.9.4: `%APPDATA%\.minecraft\libraries\org\lwjgl\lwjgl\lwjgl\2.9.4-nightly-20150209\`, decompiled
  `Display`, `Mouse`, `WindowsDisplay`, `WindowsMouse`, `WindowsContextImplementation`, `Sync`.
- OptiFine: `%USERPROFILE%\.lunarclient\offline\multiver\OptiFine_v1_8.jar` (installer bundle),
  installed tree `%TEMP%\optifine-build\mc\`, `Config.class` decompiled.
- Lunar readable source: `%TEMP%\swarm\web\Lunar-Client-Reversal\src\...` (`WindowsDisplayMixin`,
  `WindowsMouseMixin`, `GameSettings`, `Minecraft`).
- Repo: `crates/ojbs-launch/src/launch.rs`, `crates/ojbs-launch/src/gui/config.rs`,
  `crates/ojbs-launch/src/main.rs`, `crates/ojbs-agent/src/{lib,hooks,transformer,render}.rs`,
  `java/ojbs-helper/src/{OjbsHelper.java,ojbs/ingame/Boot.java}`, `research/{02,25,26,32,36,70,72,73}`.

## Appendix B - Web sources

- NVIDIA Reflex (render queue, latency markers, Frame Warp):
  https://developer.nvidia.com/performance-rendering-tools/reflex and
  https://www.nvidia.com/en-us/geforce/news/reflex-low-latency-platform/
- Reflex 2 Frame Warp: https://www.nvidia.com/en-us/geforce/news/reflex-2-even-lower-latency-gameplay-with-frame-warp/
- Pre-rendered frames 1/3 semantics: https://ascii.jp/elem/000/004/459/4459193
- DLSS 3 FG latency measurements: https://www.techspot.com/article/2546-dlss-3 ,
  https://www.digitalfoundry.net/articles/digitalfoundry-2022-first-look-nvidia-dlss-3-ai-upscaling-enters-a-new-dimension ,
  https://www.digitaltrends.com/computing/when-frames-dont-win-games
- AMD FSR 3 guidance (60 fps pre-interpolation, latency, UI callback):
  https://gpuopen.com/fsr3-in-games-technical-details , https://gpuopen.com/fidelityfx-super-resolution-3
- DWM / flip model / fullscreen optimisations:
  https://learn.microsoft.com/en-us/windows/win32/direct3ddxgi/for-best-performance--use-dxgi-flip-model ,
  https://devblogs.microsoft.com/directx/demystifying-full-screen-optimizations ,
  https://geargeeksgaming.com/latency/borderless-vs-fullscreen-input-lag
- WGL_EXT_swap_control: https://registry.khronos.org/OpenGL/extensions/EXT/WGL_EXT_swap_control.txt
- Timer resolution: https://learn.microsoft.com/en-us/windows/win32/api/timeapi/nf-timeapi-timebeginperiod ,
  https://randomascii.wordpress.com/2020/10/04/windows-timer-resolution-the-great-rule-change
