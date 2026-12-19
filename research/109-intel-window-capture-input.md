# 109 - Window automation intel: capture, input injection, identity, timing (web-intel agent 7)

**Date:** 2026-12-18. **Scope:** Windows game-window automation for the Lunar One live-test rig and
future tools: window discovery and geometry, screen capture of an OpenGL window, focus control,
synthetic input, raw input, DPI, fullscreen styles, process identity and timing. **Writes:** this file
only. No `crates/`, `java/` or existing `research/*.md` was touched.

**Method.** Web searches and page reads (Microsoft Learn, Stack Overflow, Khronos forums, GitHub
sources, vendor blogs). The LWJGL 2.9.4 source was read from the upstream GitHub mirror, not from a
downloaded jar. No binary was downloaded or executed; `%TEMP%\swarm\intel7\` was created and stayed
empty. Local baseline already on the machine: `research/80-input-latency-frame-gen.md` maps the 1.8.9
input-to-photon path (LWJGL 2.9.4, WM_MOUSEMOVE deltas, `ave.s()` draining input once per tick); this
file is the web-sourced companion, not a rewrite of it.

**Tags.** `[WEB]` = read from the URL/page this sweep (URL given at the claim). `[INFERRED]` =
deduction from the cited sources, not directly observed. `no-data` = searched, nothing usable found.

---

## 0. Headline

1. **Capture has one good default for an OpenGL game window: Windows.Graphics.Capture (WGC)**, which
   reads the per-window DWM surface and works with GDI, DirectX, OpenGL and Vulkan windows as long as
   they are windowed/borderless, not true exclusive fullscreen `[WEB]`
   https://github.com/robmikh/Win32CaptureSample/issues/48. `PrintWindow` with
   `PW_RENDERFULLCONTENT` is the second rung; plain `PrintWindow`/window-DC `BitBlt` is black for
   OpenGL `[WEB]` https://community.khronos.org/t/blitting-a-window-with-opengl/59927.
2. **`PW_CLIENTONLY` = `0x1`, `PW_RENDERFULLCONTENT` = `0x2`.** The latter is undocumented in the
   Microsoft reference but is the flag that makes DWM render GPU-composited content; it still does
   not make every window capturable `[WEB]`
   https://stackoverflow.com/questions/69605967/c-printwindow-api-returns-black-or-partial-images-alternative-methods.
3. **A DWM thumbnail is a live mirror, not a capture API.** `DwmRegisterThumbnail` draws the source
   window into a destination window owned by the caller; there is no pixel readback. It is useful for
   an always-on-top preview or overlay, and it does display an OpenGL source window `[WEB]`
   https://learn.microsoft.com/en-us/windows/win32/dwm/thumbnail-ovw ,
   https://stackoverflow.com/questions/50515459/how-to-display-a-native-window-within-a-qml-application.
4. **`GetClientRect` is already client-relative:** left/top are 0, right/bottom are width/height, and
   the bottom-right is exclusive `[WEB]`
   https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-getclientrect.
   `ClientToScreen(hwnd, {0,0})` gives the client origin in screen device coordinates `[WEB]`
   https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-clienttoscreen. The pair is
   the whole geometry contract; `GetWindowRect` is not, because it includes the invisible resize
   border / shadow margin on Windows 10+ `[WEB]`
   https://github.com/QwenLM/qwen-code/blob/main/packages/cua-driver/rust/crates/platform-windows/src/capture.rs.
5. **`SetForegroundWindow` is a permission system, not a function call.** Microsoft lists the exact
   conditions; even then the call can be denied `[WEB]`
   https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-setforegroundwindow. The
   reliable tricks are an ALT-key nudge via `SendInput`, `AllowSetForegroundWindow`, or a hotkey you
   own `[WEB]` https://stackoverflow.com/a/27080682. `AttachThreadInput` works sometimes but shares
   the input queue and inherits the target's hangs `[WEB]`
   https://devblogs.microsoft.com/oldnewthing/20080801-00?p=21393.
6. **`SendInput` and `PostMessage` are different layers.** `SendInput` injects into the real input
   stream (updates async key state, feeds raw input and the foreground message queue) `[WEB]`
   https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-sendinput.
   `PostMessage` only puts a message in one window's queue: no async key state, no raw input, and
   games that poll state never see it `[WEB]`
   https://stackoverflow.com/a/74954576. `keybd_event` is the legacy wrapper and is superseded `[WEB]`
   https://learn.microsoft.com/en-us/windows/win32/inputdev/about-keyboard-input.
7. **For LWJGL 2.9.4 (Minecraft 1.8.9), the `lParam` of `WM_KEYUP` must have bit 31 set.** LWJGL
   computes `state = 1 - ((lParam >>> 31) & 1)`; `lParam = 0` therefore turns a key-up into another
   key-down and `Keyboard.isKeyDown` sticks forever `[INFERRED]` from `[WEB]`
   https://github.com/LWJGL/lwjgl/blob/master/src/java/org/lwjgl/opengl/WindowsDisplay.java and
   https://github.com/LWJGL/lwjgl/blob/master/src/java/org/lwjgl/opengl/WindowsKeyboard.java.
8. **Scan code 0 is not cosmetic.** LWJGL uses the scan code to split left/right SHIFT and the extended
   bit for CTRL/ALT; `MapVirtualKey(vk, MAPVK_VK_TO_VSC)` returns 0 when there is no translation
   `[WEB]` https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-mapvirtualkeyw.
9. **Raw input is observable in the background, not targetable by `PostMessage`.** Register with
   `RIDEV_INPUTSINK` and a real `hwndTarget` to receive `WM_INPUT` while unfocused `[WEB]`
   https://learn.microsoft.com/en-us/windows/win32/api/winuser/ns-winuser-rawinputdevice. A
   `HRAWINPUT` is a kernel handle; only the real input path (or `SendInput`) creates one `[INFERRED]`.
10. **DPI unawareness silently scales every coordinate you read.** A 3840x2160 panel at 250% reports
    1536x864 to an unaware process, and a monitor at x=2560 can compute as x=5120 `[WEB]`
    https://github.com/DisplayXR/displayxr-runtime/blob/main/docs/reference/dpi-awareness.md. Set
    `DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2` before creating any window `[WEB]`
    https://learn.microsoft.com/en-us/windows/win32/hidpi/setting-the-default-dpi-awareness-for-a-process.
11. **Borderless fullscreen is the capture-friendly mode; true exclusive fullscreen bypasses DWM and
    defeats WGC, BitBlt, thumbnails and usually PrintWindow.** `WS_POPUP` is necessary but not
    sufficient for OpenGL exclusivity `[WEB]`
    https://gamesbymason.com/2021/02/20/fullscreen-exclusive-is-a-lie. DWM composition cannot be
    disabled on Windows 8+; `DwmEnableComposition` guidance applies to Windows 7 and earlier `[WEB]`
    https://learn.microsoft.com/en-us/windows/win32/dwm/composition-ovw.
12. **Timing: QPC for measurement, `timeBeginPeriod(1)`/`timeEndPeriod(1)` around sleep-heavy work,
    waitable timer plus a short QPC spin for the last sub-millisecond.** `[WEB]`
    https://learn.microsoft.com/en-us/windows/win32/dxtecharts/game-timing-and-multicore-processors ,
    https://learn.microsoft.com/en-us/windows/win32/api/timeapi/nf-timeapi-timebeginperiod ,
    https://www.siliceum.com/en/blog/post/windows-high-resolution-timers.

---

## 1. Target identity and geometry

### 1.1 Process identity: never trust a PID alone

A PID uniquely identifies a process only until that process terminates; after that the number can be
reused `[WEB]` https://learn.microsoft.com/en-us/windows/win32/api/processthreadsapi/nf-processthreadsapi-getprocessid
("Until a process terminates, its process identifier uniquely identifies it"). A window title,
class name and PID are all spoofable or recyclable. The stable tuple is **(PID, process creation
time, image path)** checked on one open handle.

| Step | API | What it proves | Notes | Source |
|---|---|---|---|---|
| HWND -> PID | `GetWindowThreadProcessId(hwnd, &pid)` | process that created the window; returns the thread id | invalid HWND returns 0 | `[WEB]` https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-getwindowthreadprocessid |
| PID -> handle | `OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, FALSE, pid)` | a handle to that process | limited info is enough for path and times | `[WEB]` (access right names) https://learn.microsoft.com/en-us/windows/win32/api/winbase/nf-winbase-queryfullprocessimagenamew |
| handle -> PID | `GetProcessId(handle)` | handle still names the PID you meant | compare with step 1 | `[WEB]` https://learn.microsoft.com/en-us/windows/win32/api/processthreadsapi/nf-processthreadsapi-getprocessid |
| handle -> path | `QueryFullProcessImageNameW(handle, PROCESS_NAME_WIN32, buf, &len)` | executable identity | `PROCESS_NAME_NATIVE = 0x1` for the native path; buffer in UTF-16 chars, `len` in/out | `[WEB]` https://learn.microsoft.com/en-us/windows/win32/api/winbase/nf-winbase-queryfullprocessimagenamew |
| handle -> creation time | `GetProcessTimes(handle, &creation, &exit, &kernel, &user)` | PID-reuse discriminator | `FILETIME`, 100 ns ticks since 1601; requires query access | `[WEB]` https://learn.microsoft.com/en-us/windows/win32/api/processthreadsapi/nf-processthreadsapi-getprocesstimes |
| liveness | `GetExitCodeProcess(handle, &code)`; `STILL_ACTIVE` | process still running | a handle stays valid after the process exits | `[WEB]` https://learn.microsoft.com/en-us/windows/win32/procthread/process-handles-and-identifiers |

Rules for the rig:

- Resolve identity once per session, keep the handle open, and re-check `(creation time, image path)`
  on every attach action. If either changed, the target is gone or the PID was recycled: re-enumerate.
- Do not use `GetProcessId`'s value as a durable key in config; store the creation time with it.
- Compare image paths case-insensitively, normalize to the Win32 path form (`PROCESS_NAME_WIN32`), and
  prefer a fixed comparison form across the whole app `[WEB]`
  https://github.com/sbroenne/mcp-windows/blob/main/src/Sbroenne.WindowsMcp/Utilities/LaunchProcessIdentity.cs.
- A window belonging to a launcher, splash screen or child render window is the classic false
  positive; walk the window tree and confirm the client area is the one drawing `[INFERRED]`.

### 1.2 Client geometry

`GetClientRect` gives the client area in client coordinates: `left = top = 0`, `right` and `bottom`
are width and height, and the bottom-right pixel is exclusive `[WEB]`
https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-getclientrect.

`ClientToScreen` converts a point in place; "all coordinates are device coordinates" `[WEB]`
https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-clienttoscreen. Points above
or left of the client area come back negative, which is normal on multi-monitor setups.

The one geometry recipe:

```
RECT client; GetClientRect(hwnd, &client);        // 0,0,w,h
POINT origin = {0, 0};
ClientToScreen(hwnd, &origin);                    // client origin in screen coords
screen_rect = { origin.x, origin.y,
                origin.x + client.right, origin.y + client.bottom };
```

Pitfalls, each sourced:

- **`GetWindowRect` is not the client rect.** On Windows 10+ it counts the invisible resize
  border/shadow margin that DWM draws but the window does not paint into; `PrintWindow` output gets a
  black trim if you size the bitmap from it. Use `DWMWA_EXTENDED_FRAME_BOUNDS` for the visible frame,
  or capture the full window and crop by the client offset `[WEB]`
  https://github.com/QwenLM/qwen-code/blob/main/packages/cua-driver/rust/crates/platform-windows/src/capture.rs.
- **`PW_RENDERFULLCONTENT` renders the whole window**, title bar and frame included, even if you
  asked for a client-sized bitmap; the image is anchored at the window origin. Crop the client
  rectangle, do not assume the bitmap starts at the client `[WEB]` same source.
- **Minimized windows report a degenerate client area** and stop producing frames; check
  `IsIconic` and `right > 0 && bottom > 0` before dividing or allocating `[INFERRED]`.
- **DPI virtualisation changes both functions.** An unaware caller gets logical, scaled values;
  see 1.3. OBS hit exactly this with a system-DPI-aware target: the captured area was smaller or
  larger than the real client area `[WEB]`
  https://github.com/obsproject/obs-studio/issues/8706.
- **Fullscreen borderless windows can have a client origin at a negative coordinate** on a
  multi-monitor desktop; never clamp to (0,0) `[INFERRED]` from the ClientToScreen contract.

### 1.3 DPI awareness and coordinate spaces

Microsoft: set the process default with `SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2)`
before any HWND exists; once awareness is set, later calls fail with `ERROR_ACCESS_DENIED` `[WEB]`
https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-setprocessdpiawarenesscontext.

For a DLL (our Java helper / native bridge) the process is the host's: do **not** change global
awareness. Pin the thread around geometry reads and restore it `[WEB]`
https://github.com/DisplayXR/displayxr-runtime/blob/main/docs/reference/dpi-awareness.md:

```
prev = SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
... GetWindowRect / GetClientRect / ClientToScreen / MonitorFromWindow ...
SetThreadDpiAwarenessContext(prev);
```

Facts that matter:

- In a Per-Monitor-v2 process, the values are true physical pixels. In an unaware process the same
  call returns virtualized values, scaled by the *primary* display's factor, whichever monitor the
  window is on `[WEB]` DisplayXR doc above.
- `GetDpiForWindow` (96 = 100%, 120 = 125%, 144 = 150%, 192 = 200%) is for layout, not for correcting
  capture coordinates. Convert UI sizes with `MulDiv(value, dpi, 96)` `[WEB]`
  https://learn.microsoft.com/en-us/windows/win32/learnwin32/dpi-and-device-independent-pixels.
- Mouse and window coordinates from messages are physical pixels for an aware process; do not apply
  the layout scale to them `[WEB]` same doc.
- One contract everywhere: **the rig speaks physical desktop pixels**. Every value published across
  a process boundary says so, and every consumer acts in the same space `[WEB]` DisplayXR doc.
- Thread awareness can be changed at any time; window awareness is fixed at creation from the
  creating thread `[WEB]`
  https://learn.microsoft.com/en-us/windows/win32/hidpi/high-dpi-improvements-for-desktop-applications.

---

## 2. Capturing an OpenGL window

### 2.1 What each path actually reads

| Path | Source surface | Sees OpenGL windowed? | Sees exclusive fullscreen? | Occluded? | Readback cost | Verdict for rig |
|---|---|---|---|---|---|---|
| `BitBlt` from window DC | GDI redirection bitmap | usually no (blank/garbage) | no | yes | CPU copy | fallback only |
| `BitBlt` from screen DC | post-DWM desktop | yes if visible | no | no (includes occluders) | CPU copy | last resort |
| `PrintWindow(hwnd, hdc, 0)` | target's `WM_PRINT` | generally no | no | yes | sync, can block | not for GL |
| `PrintWindow(..., PW_RENDERFULLCONTENT)` | DWM window content | often yes | no | yes | sync, can block | second rung |
| DWM thumbnail | compositor mirror | yes (display only) | no | yes | none (no readback) | preview/overlay only |
| Windows.Graphics.Capture | per-window DWM surface | yes | no | yes | GPU texture | **first rung** |
| `DwmGetDxSharedSurface` | hidden DWM shared surface | no (black client) | no | yes | GPU surface | do not build on it |

Sources: BitBlt/PrintWindow/WGC mechanisms `[WEB]` https://ryanzh.me/en/blog/pc-window-capture;
OpenGL window DC blank `[WEB]` https://community.khronos.org/t/blitting-a-window-with-opengl/59927;
`DwmGetDxSharedSurface` OpenGL black client `[WEB]`
https://blog.techlab-xe.net/post-5285/; WGC graphics-tech independence `[WEB]`
https://github.com/robmikh/Win32CaptureSample/issues/48; exclusive fullscreen bypassing DWM `[WEB]`
https://learn.microsoft.com/en-us/answers/questions/5791521/wgc-capturing-exclusive-fullscreen-games-apps.

### 2.2 PrintWindow

Signature: `BOOL PrintWindow(HWND hwnd, HDC hdcBlt, UINT nFlags)` `[WEB]`
https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-printwindow.

- Flags: `PW_CLIENTONLY = 0x1`, `PW_RENDERFULLCONTENT = 0x2` `[WEB]`
  https://stackoverflow.com/a/70026640 (values shown in code; MS docs name `PW_CLIENTONLY` only).
- The call is synchronous and may block while the target draws; do not run it on the UI thread `[WEB]`
  MS PrintWindow remarks.
- It sends `WM_PRINT`, or `WM_PRINTCLIENT` when `PW_PRINTCLIENT` is specified `[WEB]` MS remarks.
  A GL window has no reason to implement either, which is why it returns black.
- `PW_RENDERFULLCONTENT` asks DWM to render the composed window, including DirectComposition/GPU
  layers; Microsoft does not guarantee it for every target `[WEB]`
  https://sekin.in/why-c-printwindow-returns-black-or-partial-images-and-how-to-fix-it/.
- A nonzero return only means the request completed. Validate pixels separately: uniform black,
  uniform white or a single dominant luma bin means "no content" and should trigger the fallback
  `[WEB]` https://github.com/browser-use/windows-harness/blob/main/src/windows_harness/capture.py.
- Known failure cases: exclusive fullscreen, display-affinity protected content, layered/transparent
  windows, DirectComposition apps with no GDI backing `[WEB]`
  https://ankitg12.github.io/ai/agents/productivity/windows/2026/07/25/dont-screenshot-yourself.html.
- no-data: an authoritative statement that `PW_RENDERFULLCONTENT` captures an **OpenGL** window
  specifically. The evidence is generic "GPU/DWM content" plus the WGC/GL source, not a GL-specific
  PrintWindow test.

### 2.3 DWM thumbnail (live preview, not pixels)

`DwmRegisterThumbnail(hwndDestination, hwndSource, &thumbnail)`:

- Both handles must be top-level windows or it returns `E_INVALIDARG`.
- The destination must be the desktop window or owned by the calling process.
- The returned `HTHUMBNAIL` is process-local; unregister in the same process.
- Registration alone draws nothing: set `DWM_THUMBNAIL_PROPERTIES` (`DWM_TNP_RECTDESTINATION`,
  `DWM_TNP_VISIBLE`, `DWM_TNP_OPACITY`, `DWM_TNP_SOURCECLIENTAREAONLY`, ...) and call
  `DwmUpdateThumbnailProperties`.
- `DwmQueryThumbnailSourceSize` gives the source size.
- It renders in 2-D directly into the destination window; it is not Flip3D and it is not a frame API.
  `[WEB]` https://learn.microsoft.com/en-us/windows/win32/dwm/thumbnail-ovw ,
  https://learn.microsoft.com/en-us/windows/win32/api/dwmapi/nf-dwmapi-dwmregisterthumbnail ,
  https://learn.microsoft.com/en-us/windows/win32/api/dwmapi/nf-dwmapi-dwmupdatethumbnailproperties

Practical use for us: an always-on-top inspector window that mirrors the game while we poke it, or a
thumbnail-sized preview in the rig UI. If we need the pixels, capture the destination window
afterwards (WGC/BitBlt), accepting the extra composition hop `[INFERRED]`. An OpenGL source window
does display through a thumbnail `[WEB]`
https://stackoverflow.com/questions/50515459/how-to-display-a-native-window-within-a-qml-application.

### 2.4 Windows.Graphics.Capture (WGC)

- By handle: `IGraphicsCaptureItemInterop::CreateForWindow` / `CreateForMonitor`, Windows 10 1903+.
  Before that only the system picker `GraphicsCapturePicker` existed (1803/1809). `[WEB]`
  https://ryanzh.me/en/blog/pc-window-capture
- Objects: `GraphicsCaptureItem`, `Direct3D11CaptureFramePool.Create(device, format, bufferCount, size)`,
  `CreateCaptureSession(item)`, `FrameArrived`, `StartCapture` `[WEB]`
  https://learn.microsoft.com/en-us/windows/apps/develop/media-authoring-processing/screen-capture.
- It captures both GDI and GPU-rendered windows, occlusion does not matter, and frames arrive as
  D3D11 textures on the caller's device `[WEB]` https://ryanzh.me/en/blog/pc-window-capture.
- Graphics technology is irrelevant: GDI, DirectX, OpenGL, Vulkan all work **as long as the window is
  not true exclusive fullscreen**. OpenGL and Vulkan games do not participate in the emulated
  fullscreen-exclusive mode, so DWM has no content to read when they go fullscreen `[WEB]`
  https://github.com/robmikh/Win32CaptureSample/issues/48.
- Minimized windows have no rendered content; WGC returns nothing useful `[WEB]`
  https://github.com/QwenLM/open-computer-use/blob/main/packages/cua-driver/rust/crates/platform-windows/src/wgc.rs.
- Border: yellow on Windows 10; on Windows 11 `IsBorderRequired = false` needs a consent call
  (`GraphicsCaptureAccess.RequestAccessAsync(Borderless)`) and a packaged app capability
  `[WEB]` https://ryanzh.me/en/blog/pc-window-capture.
- Frame rate follows DWM composition, capped at the monitor refresh, not the game's present rate
  `[WEB]` same source.
- Hybrid-GPU laptops: cross-adapter copy can be black/broken in practice even though WGC allows a
  different adapter; there is a performance penalty `[WEB]` same source and
  https://github.com/robmikh/Win32CaptureSample/issues/48.
- Rust references: `windows-capture` (crate), `atliac/wgc`, and the `windows` crate WinRT bindings
  `[WEB]` https://github.com/atliac/wgc.

### 2.5 BitBlt notes

- Window DC (`GetDC(hwnd)`) reads the GDI redirection bitmap. Under DWM a plain GDI window has its
  pixels there even when covered, but a GL/D3D flip-model swap chain lives in a separate GPU texture
  that DWM samples; BitBlt gets black `[WEB]` https://ryanzh.me/en/blog/pc-window-capture.
- Screen DC (`GetDC(NULL)`) cropped to the window reads the composed desktop: GL content shows, but
  anything covering the window is included and exclusive fullscreen is not `[WEB]` same source.
- Use `SRCCOPY | CAPTUREBLT` to include layered windows; the observed behaviour can differ from the
  docs, so test it `[WEB]` https://www.mfcguide.com/gdi/bitblt-screen-capture.
- Get the crop from `DWMWA_EXTENDED_FRAME_BOUNDS` (attribute 9), not `GetWindowRect` `[WEB]`
  https://www.mfcguide.com/gdi/bitblt-screen-capture.

### 2.6 Capture recommendation

1. WGC via `CreateForWindow`, cached D3D11 device, frame pool sized to `item.Size`, skip the first
   frame (often blank), validate luma, keep a ring of the last good frame. `[WEB]`
   https://ryanzh.me/en/blog/pc-window-capture ,
   https://github.com/Giltanas/WgcSharp.
2. If WGC is unavailable or returns black: `PrintWindow(hwnd, memDC, PW_CLIENTONLY | PW_RENDERFULLCONTENT)`,
   sized to the client rect (or full window then cropped), validated.
3. If both fail and the window is visible: screen-DC `BitBlt` of the client rect, accepting occlusion.
4. Never: DWM thumbnail as a pixel source, or `DwmGetDxSharedSurface` for an OpenGL target.
5. Keep the game in borderless/windowed for the live-test rig; true exclusive fullscreen has no
   cross-process capture path short of injecting into the game and hooking `wglSwapBuffers` `[WEB]`
   https://ryanzh.me/en/blog/pc-window-capture.

---

## 3. Focus control

`SetForegroundWindow` only works when Microsoft's conditions are met: the caller is a desktop app,
the foreground is not locked (`LockSetForegroundWindow`), no menu is active, and at least one of:
foreground lock timeout expired, caller is the foreground process, caller was started by the
foreground process, no foreground window exists, caller received the last input event, or either
process is being debugged. Even then it can be denied, and Windows flashes the taskbar instead.
`[WEB]` https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-setforegroundwindow

Tools, in order of preference:

| Technique | How | Cost / risk | Source |
|---|---|---|---|
| Already foreground | rig UI is foreground, then `SetForegroundWindow(game)` | none; verify `GetForegroundWindow() == hwnd` | `[WEB]` MS doc |
| `AllowSetForegroundWindow(pid)` | the process that currently owns foreground grants it to another | clean, but needs a cooperative foreground process | `[WEB]` MS doc remarks |
| ALT-key nudge | `SendInput` `VK_MENU` down, `SetForegroundWindow`, `VK_MENU` up | global side effect; the system enables calls after ALT; restore key state | `[WEB]` https://stackoverflow.com/a/27080682 and https://stackoverflow.com/a/79320915 |
| Hotkey you own | `RegisterHotKey`, simulate the hotkey, call `SetForegroundWindow` inside `WM_HOTKEY` | needs a message loop; hotkey may collide | `[WEB]` https://stackoverflow.com/a/43119811 |
| `AttachThreadInput` | attach to foreground thread, `BringWindowToTop`/`SetForegroundWindow`, detach | shares an input queue: if the target hangs, you hang; Old New Thing calls it "Get Into the Same Jail" | `[WEB]` https://devblogs.microsoft.com/oldnewthing/20080801-00?p=21393 and https://devblogs.microsoft.com/oldnewthing/20130607-00?p=4143 |
| `SwitchToThisWindow` + `Sleep(100)` + `SetForegroundWindow` | documented as not for general use, but works | animation/flicker, fragile | `[WEB]` https://stackoverflow.com/a/57007277 |
| Minimize/restore with transitions disabled | `DWMWA_TRANSITIONS_FORCEDISABLED`, `SW_MINIMIZE`, `SW_RESTORE`, `SetForegroundWindow` | disruptive; last resort | `[WEB]` same |

`AttachThreadInput` caveat: it is not a guaranteed bypass on modern Windows, and it can deadlock
`[WEB]` Old New Thing above; one Stack Overflow comment claims Windows 10 (19xx) removed the
permission-sharing effect `[WEB]`
https://stackoverflow.com/questions/72596769/disable-window-from-calling-setforegroundwindow
but that is a comment, not documentation `[INFERRED]`. Do not put it in the rig's hot path; if it is
used, bound the retry and always detach.

Capture does **not** need focus. `SendInput`, async key state and raw input do. Design the rig so
capture-only tests never steal focus, and input tests explicitly acquire it and verify.

---

## 4. Input injection

### 4.1 The three layers

| API | What it writes | Who sees it | Targets an HWND? | Async key state updated? | Verdict |
|---|---|---|---|---|---|
| `SendInput` | the system input stream (serialized `INPUT` events) | foreground message queue, raw input consumers, `GetAsyncKeyState` | no (foreground) | yes | **default for faithful input** |
| `keybd_event` / `mouse_event` | legacy wrappers over the same stream | same as above | no | yes | deprecated; do not use in new code |
| `PostMessage` / `SendMessage` | one window's message queue | that window proc only | yes | **no** | use for message-only consumers, with a correct `lParam` |

Sources: `SendInput` inserts events serially into the input stream and is subject to UIPI; a zero
return means blocked, and neither the return nor `GetLastError` says it was UIPI `[WEB]`
https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-sendinput. `keybd_event` is
superseded `[WEB]` https://learn.microsoft.com/en-us/windows/win32/inputdev/about-keyboard-input.
Raymond Chen: you cannot simulate keyboard input with `PostMessage` `[WEB]`
https://devblogs.microsoft.com/oldnewthing/20050530-11/?p=35513 (quoted at
https://stackoverflow.com/a/1169843). Async vs synchronous key state explained `[WEB]`
https://stackoverflow.com/a/74954576.

### 4.2 What a game actually reads

- **`WM_KEYDOWN` / `WM_KEYUP` pipeline:** `PostMessage` can drive it if `wParam` and `lParam` are
  correct. This is the only case where background injection works cleanly.
- **`GetAsyncKeyState`:** reads the global input queue; only real injected input (`SendInput`)
  updates it. `GetKeyState` reads the calling thread's message-queue state, so `PostMessage` does not
  update that either `[WEB]` https://learn.microsoft.com/en-us/windows/win32/inputdev/about-keyboard-input.
- **Raw input (`WM_INPUT`):** `SendInput` enters the same stream real hardware does, so raw
  consumers see it `[WEB]` https://fireal.dev/blog/sendinput-vs-keybd-event. `PostMessage` cannot
  fabricate a `HRAWINPUT` `[INFERRED]`.
- **DirectInput:** internally creates a thread that reads `WM_INPUT` `[WEB]`
  https://learn.microsoft.com/en-us/windows/win32/dxtecharts/taking-advantage-of-high-dpi-mouse-movement,
  so treat it like raw input: `SendInput`, not `PostMessage`.
- **LWJGL 2.9.4 / Minecraft 1.8.9:** key events come from `WM_KEYDOWN`/`WM_KEYUP` via
  `WindowsDisplay`, not raw input `[WEB]` LWJGL source below. `Keyboard.isKeyDown` reads the event-fed
  buffer, so `PostMessage` can work, but LWJGL also polls `GetAsyncKeyState` for SHIFT release, which
  `PostMessage` does not update `[INFERRED]`.
- Games often ignore input when not focused (`WM_KILLFOCUS` -> release all keys). Focus is part of
  the contract even for the message path `[WEB]` LWJGL `WindowsDisplay.appActivate`.

### 4.3 Constructing `WM_KEYDOWN` / `WM_KEYUP` correctly

`lParam` layout from Microsoft `[WEB]`
https://learn.microsoft.com/en-us/windows/win32/inputdev/wm-keydown:

| Bits | Meaning | Down value | Up value |
|---|---|---|---|
| 0-15 | repeat count | 1 | 1 |
| 16-23 | scan code | `MapVirtualKey(vk, MAPVK_VK_TO_VSC)` | same |
| 24 | extended-key flag | 1 for extended keys | same |
| 25-28 | reserved | 0 | 0 |
| 29 | context code (ALT) | 0 for `WM_KEYDOWN` | 0 |
| 30 | previous key state | 0 on first press, 1 on autorepeat | 1 |
| 31 | transition state | 0 | **1** |

Formulas:

```
down: lparam = 1 | (scan << 16) | (extended << 24) | (prev << 30)
up:   lparam = 1 | (scan << 16) | (extended << 24) | (1 << 30) | (1 << 31)
wparam = virtual key code
```

- `MapVirtualKey` modes: `MAPVK_VK_TO_VSC = 0`, `MAPVK_VSC_TO_VK = 1`, `MAPVK_VK_TO_CHAR = 2`,
  `MAPVK_VSC_TO_VK_EX = 3`, `MAPVK_VK_TO_VSC_EX = 4`; it returns 0 when there is no translation `[WEB]`
  https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-mapvirtualkeyw.
- `MAPVK_VK_TO_VSC_EX` is the one that returns the `0xE0`/`0xE1` prefix in the high byte for extended
  keys; plain `MAPVK_VK_TO_VSC` loses it `[WEB]` same doc.
- Extended keys include right ALT/CTRL, arrows, Insert/Delete/Home/End/PageUp/PageDown, numpad divide
  and Enter `[WEB]` https://learn.microsoft.com/en-us/windows/win32/inputdev/wm-keydown.
- `lParam = 0` is not "no information": it means scan 0, not extended, previous state 0, transition 0.
  A key-up with that value is indistinguishable from a key-down to any consumer that reads bit 31
  `[INFERRED]` from the bit table.

### 4.4 The LWJGL 2.9.4 path, line by line

Classes: `org.lwjgl.opengl.WindowsDisplay`, `org.lwjgl.opengl.WindowsKeyboard`,
`org.lwjgl.input.Keyboard`, `org.lwjgl.opengl.WindowsKeycodes`.

In `WindowsDisplay.doHandleMessage`, for `WM_KEYDOWN`/`WM_KEYUP`/`WM_SYSKEYDOWN`/`WM_SYSKEYUP`:

```
previous_state = (lParam >>> 30) & 1;
state          = 1 - ((lParam >>> 31) & 1);   // bit31 set (keyup) -> 0
repeat         = state == previous_state;
extended       = (lParam >>> 24) & 1;
scan_code      = (lParam >>> 16) & 0xFF;
keyboard.handleKey((int)wParam, scan_code, extended != 0, state, millis, repeat);
```

`[WEB]` https://github.com/LWJGL/lwjgl/blob/master/src/java/org/lwjgl/opengl/WindowsDisplay.java

In `WindowsKeyboard.handleKey(virt_key, scan_code, extended, event_state, millis, repeat)`:

```
virt_key = translateExtended(virt_key, scan_code, extended);
if (!repeat && isKeyPressed(event_state) == isKeyPressed(virt_key_down_buffer[virt_key])) return;
int keycode = WindowsKeycodes.mapVirtualKeyToLWJGLCode(virt_key);
if (keycode < key_down_buffer.length) {
    key_down_buffer[keycode] = event_state;
    repeat &= isKeyPressed(virt_key_down_buffer[virt_key]);
    virt_key_down_buffer[virt_key] = event_state;
}
```

and `translateExtended`: `VK_SHIFT` -> `VK_RSHIFT` only when `scan_code == 0x36`, else `VK_LSHIFT`;
`VK_CONTROL` -> `VK_RCONTROL` when extended, else `VK_LCONTROL`; `VK_MENU` -> `VK_RMENU` when extended,
else `VK_LMENU` `[WEB]`
https://github.com/LWJGL/lwjgl/blob/master/src/java/org/lwjgl/opengl/WindowsKeyboard.java

`Keyboard.isKeyDown(key)` reads `keyDownBuffer.get(key) != 0` after `Keyboard.poll()` has copied
`key_down_buffer` through `WindowsKeyboard.poll(ByteBuffer)` `[WEB]`
https://github.com/LWJGL/lwjgl/blob/master/src/java/org/lwjgl/input/Keyboard.java and the
`WindowsKeyboard` source above.

Consequences, all `[INFERRED]` from the code above:

1. **`WM_KEYUP` with `lParam = 0` is treated as a key-down.** bit31 = 0 -> state = 1. Because bit30
   is also 0, `repeat` is false, the guard passes, and `key_down_buffer` is set to 1 again. The key
   never releases; Minecraft keeps moving/attacking. This is the real "scan code 0 breaks
   `Keyboard.isKeyDown`" failure, and it is a transition-bit failure more than a scan-code one.
2. **Scan code 0 collapses left/right variants.** SHIFT always becomes LSHIFT, CTRL LCTRL, ALT LMENU.
   The same virtual key from the right side updates the left entry.
3. **Extended bit 0 collapses extended keys.** Arrow keys and numpad keys that share a virtual key
   cannot be distinguished.
4. **Wrong bit30 breaks autorepeat classification**, which changes `repeat` and the guard.
5. **`WindowsKeyboard.poll` calls `GetAsyncKeyState(VK_LSHIFT/VK_RSHIFT)`** to synthesize a SHIFT
   release when Windows omits the first up event. `PostMessage` does not update async state, so a
   stuck SHIFT can survive even a correct posted key-up.
6. **`WM_KILLFOCUS` calls `releaseAll`**, which clears the pressed keys. A background target that
   never had focus behaves differently from one that lost focus.
7. `WM_CHAR` is a separate retained event; games that read key state do not need it.

Practical LWJGL injection recipe: post `WM_KEYDOWN` and `WM_KEYUP` with the exact `lParam`, or use
`SendInput` after focusing. For key-up always set bit 31 and bit 30. For SHIFT, use the real scan code
(0x2A left, 0x36 right) or send the specific `VK_LSHIFT`/`VK_RSHIFT` virtual key.

### 4.5 Raw input (`WM_INPUT`)

Registration `[WEB]` https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-registerrawinputdevices:

```
RAWINPUTDEVICE rid[2] = {
  { 0x01, 0x02, RIDEV_INPUTSINK, hwnd },  // mouse, HID_USAGE_PAGE_GENERIC / HID_USAGE_GENERIC_MOUSE
  { 0x01, 0x06, RIDEV_INPUTSINK, hwnd },  // keyboard
};
RegisterRawInputDevices(rid, 2, sizeof(RAWINPUTDEVICE));
```

- `RIDEV_INPUTSINK = 0x00000100`: receive input even when not foreground; `hwndTarget` must be set.
- `RIDEV_NOLEGACY = 0x00000030`: suppress legacy mouse/keyboard messages. Do not set this on a window that also needs `WM_KEYDOWN` (Minecraft does).
- `RIDEV_DEVNOTIFY = 0x00002000`: get `WM_INPUT_DEVICE_CHANGE`.
- `hwndTarget = NULL`: raw input follows keyboard focus only.
- `WM_INPUT` `lParam` is an `HRAWINPUT`; read it with `GetRawInputData(RID_INPUT, ...)` before `DefWindowProc`; `wParam` is `RIM_INPUT` (foreground) or `RIM_INPUTSINK` (background) `[WEB]`
  https://learn.microsoft.com/en-us/windows/win32/inputdev/wm-input.
- `RAWINPUT.data.keyboard` (`RAWKEYBOARD`) carries `MakeCode` (scan code), `Flags` (`RI_KEY_BREAK`, `RI_KEY_E0`, `RI_KEY_E1`) and `VKey`; `RAWINPUT.data.mouse` (`RAWMOUSE`) carries `lLastX`/`lLastY` and `usFlags` (`MOUSE_MOVE_RELATIVE` / `MOUSE_MOVE_ABSOLUTE`) `[WEB]`
  https://learn.microsoft.com/en-us/windows/win32/api/winuser/ns-winuser-rawinput.
- At 1000 Hz, several events can queue between message-loop iterations; drain with `GetRawInputBuffer` and skip `WM_INPUT` via message-range filters if a timer drives the drain `[WEB]`
  https://learn.microsoft.com/en-us/windows/win32/inputdev/using-raw-input.
- `SendInput` feeds the raw pipeline `[WEB]` https://fireal.dev/blog/sendinput-vs-keybd-event, so a raw consumer sees synthetic events as if from hardware `[INFERRED]`.
- Whether a background game receives raw input depends on how the game registered: a `RIDEV_INPUTSINK` game sees it in the background, a focus-following one (`hwndTarget = NULL`) does not. Our own rig can always register `RIDEV_INPUTSINK` to observe `[INFERRED]` from the flags doc.

### 4.6 Injection decision table

| Target reads | Background injection | Foreground injection | Notes |
|---|---|---|---|
| `WM_KEYDOWN` only | `PostMessage` with full `lParam` | `SendInput` | verify key-up bits |
| `GetAsyncKeyState` / `GetKeyState` | impossible via messages | `SendInput` | `PostMessage` never updates state |
| Raw input / DirectInput | only if the game registered `RIDEV_INPUTSINK` | `SendInput` | no HWND targeting |
| Minecraft 1.8.9 / LWJGL2 | `PostMessage` mostly, SHIFT edge may stick | `SendInput` | focus loss calls `releaseAll` |

Mouse, briefly: LWJGL2 consumes `WM_MOUSEMOVE` deltas accumulated by `WindowsMouse` `[WEB]` LWJGL
source; `SendInput` with `MOUSEEVENTF_MOVE` produces realistic relative movement, while
`PostMessage(WM_MOUSEMOVE)` needs the `lParam` coordinates and does not update cursor/async state.
The same layer choice applies.

---

## 5. Fullscreen styles and DWM composition

- `WS_POPUP` removes the frame/caption. SDL's styles are a useful exact reference `[WEB]`
  https://github.com/libsdl-org/SDL/blob/main/src/video/windows/SDL_windowswindow.c:
  - `STYLE_FULLSCREEN = WS_POPUP | WS_MINIMIZEBOX`
  - `STYLE_BORDERLESS = WS_POPUP | WS_MINIMIZEBOX`
  - `STYLE_BORDERLESS_WINDOWED = WS_POPUP | WS_CAPTION | WS_SYSMENU | WS_MINIMIZEBOX`
  - `STYLE_NORMAL = WS_OVERLAPPED | WS_CAPTION | WS_SYSMENU | WS_MINIMIZEBOX`
  - `STYLE_RESIZABLE = WS_THICKFRAME | WS_MAXIMIZEBOX`
- `WS_POPUP` is necessary but not sufficient for OpenGL fullscreen exclusivity; DPI awareness also mattered in one tested set, and on a single-monitor NVIDIA box the author could not force exclusivity at all `[WEB]`
  https://gamesbymason.com/2021/02/20/fullscreen-exclusive-is-a-lie.
- `ChangeDisplaySettings(CDS_FULLSCREEN)` only makes the mode change temporary; it does not create exclusivity `[WEB]` same source.
- Borderless fullscreen without `WS_EX_TOPMOST` is less likely to be auto-promoted to exclusive `[WEB]`
  https://github.com/libsdl-org/SDL/issues/12791.
- Fullscreen optimizations: when a game is borderless fullscreen with nothing else on screen, DWM hands control to the game, giving near-exclusive performance; when an overlay appears, DWM takes over again `[WEB]`
  https://devblogs.microsoft.com/directx/demystifying-full-screen-optimizations.
- DWM composition has been mandatory since Windows 8. The `DwmEnableComposition` guidance ("Windows 7 and earlier only") is historical; do not build a rig that expects to disable it `[WEB]`
  https://learn.microsoft.com/en-us/windows/win32/dwm/composition-ovw `[INFERRED]` for Win8+ no-op.
- Exclusive fullscreen and capture: WGC cannot see it, BitBlt cannot, thumbnails cannot, PrintWindow usually cannot; only in-process present hooks (`wglSwapBuffers` for OpenGL) work `[WEB]`
  https://ryanzh.me/en/blog/pc-window-capture.
- For the live-test rig: run the game borderless at the monitor resolution. Capture works, alt-tab is instant, and DWM keeps the window surface available.

---

## 6. Timing

- **QPC is the clock.** Call `QueryPerformanceFrequency` once, use `QueryPerformanceCounter` deltas. Do not use `RDTSC`; power management and core migration make it unreliable. QPC is cheap enough to call several hundred times per frame, but do not waste calls. `[WEB]`
  https://learn.microsoft.com/en-us/windows/win32/dxtecharts/game-timing-and-multicore-processors
- **`timeBeginPeriod(1)` / `timeEndPeriod(1)`** raise the timer resolution for wait functions. Match every call. Since Windows 10 2004 it no longer changes a global setting for all processes; Windows 11 may not honour it for an occluded/minimized/inaudible process. It does not improve QPC accuracy. `[WEB]`
  https://learn.microsoft.com/en-us/windows/win32/api/timeapi/nf-timeapi-timebeginperiod
- **Sleep granularity:** `Sleep(1)` is a floor, not a promise. For a precise limiter use a waitable timer with a relative due time in 100 ns units (negative value), then spin on QPC for the last fraction of a millisecond. `timeBeginPeriod(1)` is what makes the waitable timer reliable. `[WEB]`
  https://www.siliceum.com/en/blog/post/windows-high-resolution-timers
- **Waitable timer pattern:** `SetWaitableTimer(hTimer, &due, 0, nullptr, nullptr, FALSE); WaitForSingleObject(hTimer, INFINITE);` with `due.QuadPart = -(remaining_100ns)`.
- **Measure latency on one clock:** timestamp before injection, after injection, at frame arrival (WGC callback), and at present; all QPC. Cross-process timestamps need a shared epoch or an offset estimate `[INFERRED]`.
- QPC resolution is typically sub-microsecond on modern hardware, but the scheduler wake-up is the real jitter source `[WEB]`
  https://gamedev.stackexchange.com/questions/26759/best-way-to-get-elapsed-time-in-miliseconds-in-windows.

---

## 7. Pitfall register

| Symptom | Cause | Fix | Source |
|---|---|---|---|
| Screenshot black | GL/D3D content not in GDI DC | WGC, or `PrintWindow` + `PW_RENDERFULLCONTENT` | `[WEB]` Khronos, ryanzh |
| PrintWindow returns true, image blank | return value is not pixel validation | histogram/uniformity check, fallback | `[WEB]` browser-use |
| Captured image shifted/cropped | `GetWindowRect` includes invisible border; PrintWindow anchors at window origin | `DWMWA_EXTENDED_FRAME_BOUNDS`, crop by client offset | `[WEB]` Qwen code, mfcguide |
| Capture area wrong on one monitor | process/system DPI mismatch | PerMonitorV2, physical-pixel contract | `[WEB]` OBS #8706, DisplayXR |
| `SetForegroundWindow` returns true but game is not focused | it can lie / taskbar flash | check `GetForegroundWindow` | `[WEB]` MS doc |
| Rig hangs when calling AttachThreadInput | shared input queue with a hung target | avoid; bounded retry, always detach | `[WEB]` Old New Thing |
| Key press works, release does not | `WM_KEYUP` lParam bit31 missing | set bit31 and bit30 | `[INFERRED]` LWJGL source |
| Right SHIFT/CTRL/ALT act as left | scan code 0 / extended bit 0 | real scan code, `MAPVK_VK_TO_VSC_EX` | `[INFERRED]` LWJGL source |
| Game ignores PostMessage | it polls async state or raw input | focus + `SendInput` | `[WEB]` SO 74954576 |
| `SendInput` returns 0 | UIPI: target higher integrity | run at equal/higher integrity; no error tells you | `[WEB]` MS SendInput |
| Background raw input missing | game registered with `hwndTarget = NULL` | cannot target; acquire focus | `[INFERRED]` RAWINPUTDEVICE doc |
| Exclusive fullscreen uncapturable | bypasses DWM | borderless, or in-process hook | `[WEB]` ryanzh, robmikh |
| Frame limiter jitter | Sleep granularity | `timeBeginPeriod(1)` + waitable timer + QPC spin | `[WEB]` siliceum |
| PID matches but wrong process | PID reuse | compare creation time + image path | `[WEB]` MS GetProcessId |

---

## 8. Ranked top-10: what to take next

1. **Build the `WindowTarget` identity object** (hwnd, pid, process handle, creation time, image path,
   client->screen rect, DPI context) with a `revalidate()` that re-checks creation time and path.
   This is the gate every rig action goes through. `[WEB]` MS QueryFullProcessImageNameW,
   GetProcessTimes, GetWindowThreadProcessId.
2. **Set PerMonitorV2 before any HWND** in the rig executable, and pin the thread context in the
   native helper. Adopt "physical desktop pixels" as the one published coordinate space. `[WEB]`
   SetProcessDpiAwarenessContext doc, DisplayXR DPI doc.
3. **Implement the capture ladder** WGC -> `PrintWindow(PW_CLIENTONLY|PW_RENDERFULLCONTENT)` ->
   screen-DC BitBlt, with pixel validation and a last-good-frame ring. `[WEB]` ryanzh capture survey,
   browser-use validator.
4. **Make geometry a single function** (`GetClientRect` + `ClientToScreen(0,0)`) and ban raw
   `GetWindowRect` in capture code. Handle minimized windows and negative origins. `[WEB]` MS docs,
   OBS issue.
5. **Write the `lParam` builder** with unit tests for: normal key, extended key, right SHIFT, key-up,
   autorepeat. Assert bit31/bit30/bit24 and the scan code byte. `[WEB]` WM_KEYDOWN doc, MapVirtualKey doc.
6. **Keep `PostMessage` for message-path targets and `SendInput` for state/raw targets**, selected by a
   small "input backend" enum. Never mix them silently. `[WEB]` SendInput doc, SO 74954576.
7. **Focus acquisition module**: try `SetForegroundWindow`, verify, ALT-nudge, verify; expose
   `acquire(timeout)` and `release()`. Leave `AttachThreadInput` out of the default path. `[WEB]`
   SetForegroundWindow doc, SO alt-key, Old New Thing.
8. **Raw-input observer** (`RIDEV_INPUTSINK`, `GetRawInputData`/`GetRawInputBuffer`) for the rig to
   record what the game would see, independent of the game's own registration. `[WEB]` RAWINPUTDEVICE,
   Using Raw Input, WM_INPUT docs.
9. **Fullscreen policy**: force borderless for tests, detect `WS_POPUP` + cover-monitor + no caption as
   "possibly exclusive", and refuse to promise capture when true FSE is detected. Do not call
   `DwmEnableComposition`. `[WEB]` gamesbymason, SDL #12791, MS DWM composition doc.
10. **Timing harness**: QPF once, QPC everywhere, scoped `timeBeginPeriod(1)`, waitable timer +
    QPC spin limiter, and a shared timestamp ring for inject -> frame -> present. `[WEB]` MS game
    timing, timeBeginPeriod doc, siliceum.

Deferred / out of scope this pass: in-process `wglSwapBuffers` hooking and GPU shared textures (only
path for true exclusive fullscreen); kernel-level input (interception driver, HID emulation); WGC
window-border suppression details for unpackaged apps; hybrid-GPU cross-adapter copy. Each is a
separate build.

---

## Appendix A - constants and names

| Name | Value | Meaning | Source |
|---|---|---|---|
| `PW_CLIENTONLY` | `0x1` | PrintWindow: client area only | `[WEB]` SO 70026640 (MS names it) |
| `PW_RENDERFULLCONTENT` | `0x2` | PrintWindow: DWM renders full content | `[WEB]` SO 69605967 comment |
| `WM_KEYDOWN` | `0x0100` | key press | `[WEB]` MS |
| `WM_KEYUP` | `0x0101` | key release | `[WEB]` MS |
| `WM_CHAR` | `0x0102` | translated character | `[WEB]` MS |
| `WM_SYSKEYDOWN` | `0x0104` | ALT/system key down | `[WEB]` LWJGL `WindowsDisplay` names it |
| `WM_SYSKEYUP` | `0x0105` | ALT/system key up | `[WEB]` LWJGL `WindowsDisplay` names it |
| `MAPVK_VK_TO_VSC` | `0` | VK -> scan code | `[WEB]` MS MapVirtualKey |
| `MAPVK_VSC_TO_VK` | `1` | scan code -> VK | `[WEB]` MS |
| `MAPVK_VK_TO_CHAR` | `2` | VK -> unshifted char | `[WEB]` MS |
| `MAPVK_VSC_TO_VK_EX` | `3` | scan code -> VK, left/right aware | `[WEB]` MS |
| `MAPVK_VK_TO_VSC_EX` | `4` | VK -> scan code with `0xE0`/`0xE1` | `[WEB]` MS |
| `RIDEV_INPUTSINK` | `0x00000100` | raw input in background; needs hwndTarget | `[WEB]` MS RAWINPUTDEVICE |
| `RIDEV_NOLEGACY` | `0x00000030` | suppress legacy mouse/keyboard messages | `[WEB]` MS |
| `RIDEV_DEVNOTIFY` | `0x00002000` | device-change notifications | `[WEB]` MS |
| `PROCESS_NAME_WIN32` | `0` | Win32 path form | `[WEB]` MS QueryFullProcessImageNameW |
| `PROCESS_NAME_NATIVE` | `0x00000001` | native path form | `[WEB]` MS |
| `PROCESS_QUERY_LIMITED_INFORMATION` | named access right | enough for path + times | `[WEB]` MS |
| `DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2` | context handle | true physical pixels | `[WEB]` MS |
| `DWMWA_EXTENDED_FRAME_BOUNDS` | attribute 9 | visible frame without shadow margin | `[WEB]` mfcguide (attribute number `[INFERRED]` from code usage) |
| `VK_LSHIFT` / `VK_RSHIFT` | left/right shift | used by LWJGL release logic | `[WEB]` LWJGL |
| `VK_MENU` | ALT | ALT-nudge trick | `[WEB]` MS VK list / SO |

## Appendix B - source index

- https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-printwindow
- https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-getclientrect
- https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-clienttoscreen
- https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-setforegroundwindow
- https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-mapvirtualkeyw
- https://learn.microsoft.com/en-us/windows/win32/inputdev/wm-keydown
- https://learn.microsoft.com/en-us/windows/win32/inputdev/about-keyboard-input
- https://learn.microsoft.com/en-us/windows/win32/inputdev/about-raw-input
- https://learn.microsoft.com/en-us/windows/win32/inputdev/using-raw-input
- https://learn.microsoft.com/en-us/windows/win32/inputdev/wm-input
- https://learn.microsoft.com/en-us/windows/win32/api/winuser/ns-winuser-rawinputdevice
- https://learn.microsoft.com/en-us/windows/win32/api/winuser/ns-winuser-rawinput
- https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-sendinput
- https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-registerrawinputdevices
- https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-getwindowthreadprocessid
- https://learn.microsoft.com/en-us/windows/win32/api/processthreadsapi/nf-processthreadsapi-getprocessid
- https://learn.microsoft.com/en-us/windows/win32/procthread/process-handles-and-identifiers
- https://learn.microsoft.com/en-us/windows/win32/api/winbase/nf-winbase-queryfullprocessimagenamew
- https://learn.microsoft.com/en-us/windows/win32/api/processthreadsapi/nf-processthreadsapi-getprocesstimes
- https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-setprocessdpiawarenesscontext
- https://learn.microsoft.com/en-us/windows/win32/hidpi/setting-the-default-dpi-awareness-for-a-process
- https://learn.microsoft.com/en-us/windows/win32/hidpi/high-dpi-improvements-for-desktop-applications
- https://learn.microsoft.com/en-us/windows/win32/learnwin32/dpi-and-device-independent-pixels
- https://learn.microsoft.com/en-us/windows/win32/dwm/thumbnail-ovw
- https://learn.microsoft.com/en-us/windows/win32/api/dwmapi/nf-dwmapi-dwmregisterthumbnail
- https://learn.microsoft.com/en-us/windows/win32/api/dwmapi/nf-dwmapi-dwmupdatethumbnailproperties
- https://learn.microsoft.com/en-us/windows/win32/dwm/composition-ovw
- https://learn.microsoft.com/en-us/windows/apps/develop/media-authoring-processing/screen-capture
- https://learn.microsoft.com/en-us/windows/win32/dxtecharts/game-timing-and-multicore-processors
- https://learn.microsoft.com/en-us/windows/win32/api/timeapi/nf-timeapi-timebeginperiod
- https://learn.microsoft.com/en-us/windows/win32/dxtecharts/taking-advantage-of-high-dpi-mouse-movement
- https://learn.microsoft.com/en-us/answers/questions/5791521/wgc-capturing-exclusive-fullscreen-games-apps
- https://devblogs.microsoft.com/directx/demystifying-full-screen-optimizations
- https://devblogs.microsoft.com/oldnewthing/20080801-00?p=21393
- https://devblogs.microsoft.com/oldnewthing/20130607-00?p=4143
- https://devblogs.microsoft.com/oldnewthing/20050530-11/?p=35513
- https://stackoverflow.com/questions/1279867/black-pictures-when-making-screenshots-with-printwindow
- https://stackoverflow.com/questions/69605967/c-printwindow-api-returns-black-or-partial-images-alternative-methods
- https://stackoverflow.com/questions/26874115/how-to-switch-focus-to-different-application-c-winapi
- https://stackoverflow.com/questions/19136365/win32-setforegroundwindow-not-working-all-the-time
- https://stackoverflow.com/questions/57004387/bringing-a-window-to-foreground-from-a-background-process
- https://stackoverflow.com/questions/72620538/whats-the-correct-way-to-bring-a-window-to-the-front
- https://stackoverflow.com/questions/74953397/sending-a-keyboard-input-to-a-game-running-in-the-background
- https://stackoverflow.com/questions/1169732/wm-keydown-how-to-use-it
- https://stackoverflow.com/questions/50515459/how-to-display-a-native-window-within-a-qml-application
- https://stackoverflow.com/questions/39968089/bitblt-failing-on-window-rendered-by-opengl
- https://community.khronos.org/t/blitting-a-window-with-opengl/59927
- https://community.khronos.org/t/need-help-to-take-screenshot-of-opengl-app-in-other-app-c/74037
- https://github.com/LWJGL/lwjgl/blob/master/src/java/org/lwjgl/opengl/WindowsDisplay.java
- https://github.com/LWJGL/lwjgl/blob/master/src/java/org/lwjgl/opengl/WindowsKeyboard.java
- https://github.com/LWJGL/lwjgl/blob/master/src/java/org/lwjgl/input/Keyboard.java
- https://github.com/robmikh/Win32CaptureSample/issues/48
- https://github.com/libsdl-org/SDL/blob/main/src/video/windows/SDL_windowswindow.c
- https://github.com/libsdl-org/SDL/issues/12791
- https://github.com/obsproject/obs-studio/issues/8706
- https://github.com/browser-use/windows-harness/blob/main/src/windows_harness/capture.py
- https://github.com/QwenLM/qwen-code/blob/main/packages/cua-driver/rust/crates/platform-windows/src/capture.rs
- https://github.com/QwenLM/open-computer-use/blob/main/packages/cua-driver/rust/crates/platform-windows/src/wgc.rs
- https://github.com/atliac/wgc
- https://github.com/Giltanas/WgcSharp
- https://github.com/DisplayXR/displayxr-runtime/blob/main/docs/reference/dpi-awareness.md
- https://github.com/sbroenne/mcp-windows/blob/main/src/Sbroenne.WindowsMcp/Utilities/LaunchProcessIdentity.cs
- https://ryanzh.me/en/blog/pc-window-capture
- https://gamesbymason.com/2021/02/20/fullscreen-exclusive-is-a-lie
- https://www.siliceum.com/en/blog/post/windows-high-resolution-timers
- https://fireal.dev/blog/sendinput-vs-keybd-event
- https://sekin.in/why-c-printwindow-returns-black-or-partial-images-and-how-to-fix-it/
- https://ankitg12.github.io/ai/agents/productivity/windows/2026/07/25/dont-screenshot-yourself.html
- https://blog.techlab-xe.net/post-5285/
- https://www.mfcguide.com/gdi/bitblt-screen-capture
- https://gamedev.stackexchange.com/questions/26759/best-way-to-get-elapsed-time-in-miliseconds-in-windows
- https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-locksetforegroundwindow
