<#
.SYNOPSIS
    Automated live in-game test for the ojbs agent + Java helper.

.DESCRIPTION
    Replaces the manual "launch the game and look at it" loop:

      1. rebuilds target\debug\ojbs_agent.dll when it is older than its sources
         (cargo build -p ojbs-agent --offline),
      2. launches the game through target\debug\ojbs-launch.exe in the background,
         capturing stdout/stderr to log files,
      3. waits for the frame-helper markers and for a world to load,
      4. brings the game window to the foreground, opens the helper menu with RSHIFT,
         screenshots the window (menu.png), closes it with ESC and screenshots the HUD
         (hud.png),
      5. asserts on the logs AND on the captured pixels.

    Assertions (full mode):
      (a) the agent/helper markers appear in the logs,
      (b) hud.png shows the HUD in the top-left 300x120 against a HUD-free
          reference (the baseline captured with the HUD hidden by F1, or
          menu.png's top-left when F1 was not delivered): at least 200 changed
          pixels at channel tolerance 16 and at least one changed text-coloured
          pixel cluster. The accent+panel family count is logged, not gated:
          the sparse Lunar-parity HUD has no guaranteed accent pixels,
      (c) menu.png differs from hud.png by more than 5% of pixels in the centre 60%,
      (d) no "[ojbs] onFrame failed" / "[ojbs] onFrame disabled after" line,
      (w) the world loaded (server join / integrated server marker).

    Exit code 0 when every check passes, 1 otherwise. The game process is always
    killed in a finally block unless -KeepOpen.

.PARAMETER Server
    host[:port] to quickplay into. Empty (default) launches singleplayer: the script
    then waits for "Starting integrated minecraft server", i.e. a world has to be
    loaded in the running game.

.PARAMETER TimeoutSec
    Overall budget for markers + world load + window. Default 180.

.PARAMETER KeepOpen
    Leave the game running when the script ends (skips the finally cleanup).

.PARAMETER NoRefresh
    Pass --no-refresh to the launcher: use the stored Lunar access token as-is.
    Needed when the stored refresh token is expired/revoked but the access token
    is still valid (the launcher otherwise aborts before starting the game).

.PARAMETER AgentOptions
    Value for --agent-options. A state=<file> option is appended when absent so the
    world-load wait can also read the in-game snapshot.

.PARAMETER OutDir
    Artifact directory: PNGs, logs, state snapshot, summary.txt.
    Default %TEMP%\ojbs-live-test.

.PARAMETER Java
    Java executable to run the game with. Passed to ojbs-launch as --java. Empty
    (default) keeps the bundled Java 8 (jre-legacy).

.PARAMETER LunarMenu
    Pass --lunar-menu to the launcher so Lunar's mod-menu jars join the classpath.
    Only meaningful on Java 17+: when the chosen Java is 17 or newer the rig also
    asserts that the Lunar menu classes loaded and that the real Lunar HUD path
    (-Dojbs.lunarHud) initialised; on Java 8 the launcher skips the jars.

.PARAMETER Headless
    Skip the window/screenshot half: launch, wait for the world, assert logs only.

.PARAMETER SelfTestHudAssert
    Run the HUD assertion against a blank frame (must fail) and against the real
    hud.png in -OutDir compared with every HUD-free reference candidate there
    (baseline.png / menu.png; at least one must pass), then exit. Launches nothing.

.PARAMETER DryRun
    Print the plan and the resolved launch command; build nothing, launch nothing.

.EXAMPLE
    powershell -NoProfile -ExecutionPolicy Bypass -File tools\live-test.ps1 -Server astralmc.cc

.EXAMPLE
    powershell -NoProfile -ExecutionPolicy Bypass -File tools\live-test.ps1 -DryRun

.EXAMPLE
    powershell -NoProfile -ExecutionPolicy Bypass -File tools\live-test.ps1 -Server astralmc.cc -Headless -TimeoutSec 240
#>
[CmdletBinding()]
param(
    [string]$Server = '',
    [int]$TimeoutSec = 180,
    [switch]$KeepOpen,
    [string]$AgentOptions = 'hooks=frame|render|hud,cosmetics=on',
    [string]$OutDir = (Join-Path $env:TEMP 'ojbs-live-test'),
    [switch]$Headless,
    [switch]$DryRun,
    [switch]$NoRefresh,
    [string]$Java = '',
    [switch]$LunarMenu,
    [switch]$SelfTestKillGuard,
    [switch]$SelfTestInput,
    [switch]$SelfTestHudAssert
)

$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest

# --- paths -------------------------------------------------------------------
$RepoRoot = Split-Path -Parent $PSScriptRoot
$LaunchExe = Join-Path $RepoRoot 'target\debug\ojbs-launch.exe'
$AgentDll = Join-Path $RepoRoot 'target\debug\ojbs_agent.dll'
$McRoot = Join-Path $env:APPDATA '.minecraft'
$LatestLog = Join-Path $McRoot 'logs\latest.log'
$JavaExe = Join-Path $McRoot 'runtime\jre-legacy\bin\java.exe'
if ($Java) { $JavaExe = $Java }

$WindowTitlePart = 'Minecraft 1.8.9'
$WindowClassPart = 'LWJGL'
$VkRShift = 0xA1
$VkEscape = 0x1B
$VkF1 = 0x70

# Assertion tuning (see README: never weaken (d) or the marker asserts; b/c are
# calibrated against real captures).
# HUD (b) has two components, both against a HUD-free reference: enough changed
# pixels that a static world cannot explain them, and at least one changed
# cluster of text-coloured pixels. The accent+panel family count is logged for
# information only: the sparse Lunar-parity HUD does not guarantee accent
# pixels (watermark/keystrokes off), so an accent gate would be meaningless.
$HudRegionWidth = 300
$HudRegionHeight = 120
$HudChangedMin = 200
$HudRegionChannelTolerance = 16
# Text pixel: bright, low colour spread, next to something darker - the HUD font
# is a thin light stroke over a darker field. The cluster gate is the size of the
# largest 4-connected group; the real 2026-12-19 capture's HUD text gives a 6 px
# cluster against menu.png, so 3 is a presence floor, not a shape test.
$HudTextMinChannel = 170
$HudTextMaxSpread = 40
$HudTextMinContrast = 80
$HudTextClusterMin = 3
# A text-count drop this large after F1 is treated as "something was hidden",
# which arms the restore check: the HUD text must come back to the anchor level.
$HudHideDropMin = 100
$PaletteTolerance = 40
$AccentR = 0x4E; $AccentG = 0x96; $AccentB = 0xFF      # #4E96FF
$PanelR = 0x10; $PanelG = 0x12; $PanelB = 0x16         # #101216 (0.063/0.071/0.086 * 255)
$MenuDiffMin = 0.05
$MenuCenterMargin = 0.20
$MenuChannelTolerance = 16

$script:StartTime = Get-Date
$script:Deadline = $script:StartTime
$script:Checks = New-Object System.Collections.Generic.List[object]
$script:StatePath = $null
$script:GameProcess = $null
$script:GamePid = 0
# Process OBJECT + start time of the java child, captured while it is alive.
# Windows reuses pids, so a stored integer id is never used to kill anything.
$script:GameJavaProcess = $null
$script:GameJavaStartTime = [datetime]::MinValue
$script:GameJavaPath = ''
$script:LauncherStartTime = [datetime]::MinValue
$script:LauncherPath = ''
$script:LastCaptureHwnd = [IntPtr]::Zero
$script:LastCaptureMode = ''
$script:LastCaptureDiag = ''
$script:GameExitReason = ''
# Window identity: hwnd alone is never trusted, the tuple is (pid, creation
# time, image path) revalidated before every action (research/109 section 1.1).
$script:WindowTarget = $null
# Input backend enum: SendInput (real input stream) is preferred; PostMessage is
# only the fallback when SendInput is UIPI-blocked (research/109 section 4.6).
$script:InputBackend = 'unset'
$script:QpcFrequency = 0L
$script:TimerPeriodRaised = $false
$script:WgcHelperPath = Join-Path $PSScriptRoot 'wgc-capture.exe'
$script:OutLog = Join-Path $OutDir 'game-out.log'
$script:ErrLog = Join-Path $OutDir 'game-err.log'

# --- native + pixel helpers --------------------------------------------------
Add-Type -AssemblyName System.Drawing

$NativeSource = @'
using System;
using System.Runtime.InteropServices;
using System.Text;

public struct OjbsRect { public int Left; public int Top; public int Right; public int Bottom; }
public struct OjbsPoint { public int X; public int Y; }

public static class OjbsNative {
    public delegate bool EnumWindowsProc(IntPtr hWnd, IntPtr lParam);

    [DllImport("user32.dll")] public static extern IntPtr SetThreadDpiAwarenessContext(IntPtr value);
    [DllImport("user32.dll")] public static extern bool EnumWindows(EnumWindowsProc lpEnumFunc, IntPtr lParam);
    [DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern int GetWindowText(IntPtr hWnd, StringBuilder text, int count);
    [DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern int GetClassName(IntPtr hWnd, StringBuilder text, int count);
    [DllImport("user32.dll")] public static extern bool GetClientRect(IntPtr hWnd, out OjbsRect rect);
    [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr hWnd, out OjbsRect rect);
    [DllImport("user32.dll")] public static extern bool IsWindow(IntPtr hWnd);
    [DllImport("user32.dll")] public static extern bool IsWindowVisible(IntPtr hWnd);
    [DllImport("user32.dll")] public static extern bool PrintWindow(IntPtr hWnd, IntPtr hdc, uint flags);
    [DllImport("user32.dll")] public static extern bool ClientToScreen(IntPtr hWnd, ref OjbsPoint point);
    [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr hWnd);
    [DllImport("user32.dll")] public static extern IntPtr SetFocus(IntPtr hWnd);
    [DllImport("user32.dll")] public static extern bool ShowWindow(IntPtr hWnd, int nCmdShow);
    [DllImport("user32.dll")] public static extern bool IsIconic(IntPtr hWnd);
    [DllImport("user32.dll")] public static extern IntPtr GetForegroundWindow();
    [DllImport("user32.dll")] public static extern uint GetWindowThreadProcessId(IntPtr hWnd, out uint pid);
    [DllImport("user32.dll")] public static extern bool AttachThreadInput(uint idAttach, uint idAttachTo, bool fAttach);
    [DllImport("kernel32.dll")] public static extern uint GetCurrentThreadId();
    [DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern uint MapVirtualKey(uint uCode, uint uMapType);
    [DllImport("user32.dll", SetLastError = true)] public static extern uint SendInput(uint nInputs, INPUT[] pInputs, int cbSize);
    [DllImport("user32.dll", SetLastError = true)] public static extern bool PostMessage(IntPtr hWnd, uint msg, IntPtr wParam, IntPtr lParam);
    [DllImport("user32.dll")] public static extern IntPtr GetDC(IntPtr hWnd);
    [DllImport("user32.dll")] public static extern int ReleaseDC(IntPtr hWnd, IntPtr hDC);
    [DllImport("gdi32.dll")] public static extern bool BitBlt(IntPtr hdcDest, int xDest, int yDest, int w, int h, IntPtr hdcSrc, int xSrc, int ySrc, uint rop);
    [DllImport("kernel32.dll")] public static extern bool QueryPerformanceFrequency(out long frequency);
    [DllImport("kernel32.dll")] public static extern bool QueryPerformanceCounter(out long counter);
    [DllImport("winmm.dll")] public static extern uint timeBeginPeriod(uint milliseconds);
    [DllImport("winmm.dll")] public static extern uint timeEndPeriod(uint milliseconds);
    [DllImport("user32.dll")] public static extern bool BringWindowToTop(IntPtr hWnd);
    [DllImport("user32.dll")] public static extern bool SetWindowPos(IntPtr hWnd, IntPtr hWndInsertAfter, int x, int y, int cx, int cy, uint flags);

    public const int WM_KEYDOWN = 0x0100;
    public const int WM_KEYUP = 0x0101;
    public const int WM_SYSKEYDOWN = 0x0104;
    public const int WM_SYSKEYUP = 0x0105;
    public const uint SRCCOPY_CAPTUREBLT = 0x00CC0020u | 0x40000000u;
    public const uint MAPVK_VK_TO_VSC_EX = 4;

    [StructLayout(LayoutKind.Sequential)]
    public struct MOUSEINPUT { public int dx; public int dy; public uint mouseData; public uint dwFlags; public uint time; public IntPtr dwExtraInfo; }
    [StructLayout(LayoutKind.Sequential)]
    public struct KEYBDINPUT { public ushort wVk; public ushort wScan; public uint dwFlags; public uint time; public IntPtr dwExtraInfo; }
    [StructLayout(LayoutKind.Sequential)]
    public struct HARDWAREINPUT { public uint uMsg; public ushort wParamL; public ushort wParamH; }
    [StructLayout(LayoutKind.Explicit)]
    public struct INPUTUNION {
        [FieldOffset(0)] public MOUSEINPUT mi;
        [FieldOffset(0)] public KEYBDINPUT ki;
        [FieldOffset(0)] public HARDWAREINPUT hi;
    }
    [StructLayout(LayoutKind.Sequential)]
    public struct INPUT { public uint type; public INPUTUNION u; }

    public static IntPtr FindGameWindow(string titlePart, string classPart, int processId) {
        IntPtr found = IntPtr.Zero;
        EnumWindows(delegate(IntPtr hWnd, IntPtr lParam) {
            StringBuilder title = new StringBuilder(256);
            GetWindowText(hWnd, title, title.Capacity);
            if (title.ToString().IndexOf(titlePart, StringComparison.OrdinalIgnoreCase) < 0) return true;
            StringBuilder cls = new StringBuilder(256);
            GetClassName(hWnd, cls, cls.Capacity);
            if (classPart.Length > 0 && cls.ToString().IndexOf(classPart, StringComparison.OrdinalIgnoreCase) < 0) return true;
            if (processId != 0) {
                uint pid;
                GetWindowThreadProcessId(hWnd, out pid);
                if ((int)pid != processId) return true;
            }
            found = hWnd;
            return false;
        }, IntPtr.Zero);
        return found;
    }

    // Every titled top-level window as "hwnd|pid|visible|iconic|class|title", for
    // the failure dump when a capture cannot resolve the game window.
    public static string[] ListWindows(int max) {
        System.Collections.Generic.List<string> rows = new System.Collections.Generic.List<string>();
        EnumWindows(delegate(IntPtr hWnd, IntPtr lParam) {
            StringBuilder title = new StringBuilder(256);
            GetWindowText(hWnd, title, title.Capacity);
            if (title.Length == 0) return true;
            StringBuilder cls = new StringBuilder(256);
            GetClassName(hWnd, cls, cls.Capacity);
            uint pid;
            GetWindowThreadProcessId(hWnd, out pid);
            rows.Add(string.Format("0x{0:X}|pid {1}|visible {2}|iconic {3}|{4}|\"{5}\"",
                hWnd.ToInt64(), pid, IsWindowVisible(hWnd), IsIconic(hWnd), cls, title));
            return rows.Count < max;
        }, IntPtr.Zero);
        return rows.ToArray();
    }

    // Every top-level window of one process, titled or not, for the failure dump.
    public static string[] ListProcessWindows(int processId, int max) {
        System.Collections.Generic.List<string> rows = new System.Collections.Generic.List<string>();
        EnumWindows(delegate(IntPtr hWnd, IntPtr lParam) {
            uint pid;
            GetWindowThreadProcessId(hWnd, out pid);
            if ((int)pid != processId) return true;
            StringBuilder title = new StringBuilder(256);
            GetWindowText(hWnd, title, title.Capacity);
            StringBuilder cls = new StringBuilder(256);
            GetClassName(hWnd, cls, cls.Capacity);
            rows.Add(string.Format("0x{0:X}|visible {1}|iconic {2}|{3}|\"{4}\"",
                hWnd.ToInt64(), IsWindowVisible(hWnd), IsIconic(hWnd), cls, title));
            return rows.Count < max;
        }, IntPtr.Zero);
        return rows.ToArray();
    }

    // lParam for WM_KEYDOWN/WM_KEYUP: repeat 1, scan code, extended bit,
    // previous state, transition. A key-up with lParam 0 is read as a key-down
    // by LWJGL (bit 31 is the transition flag), so this is built, never zero.
    // MapVirtualKey's VSC_EX mode returns the 0xE0 prefix only on some systems
    // (this one returns 0x004B for VK_LEFT), so the extended bit also comes from
    // the documented extended-key set.
    private static bool IsExtendedVirtualKey(byte vk) {
        return (vk >= 0x21 && vk <= 0x28) || vk == 0x2D || vk == 0x2E || vk == 0x90 ||
               vk == 0x6F || vk == 0xA3 || vk == 0xA5 || vk == 0x5B || vk == 0x5C || vk == 0x5D;
    }

    public static IntPtr BuildKeyLParam(byte vk, bool up, bool previousDown) {
        uint scanEx = MapVirtualKey(vk, MAPVK_VK_TO_VSC_EX);
        uint scan = scanEx & 0xFF;
        bool extended = (((scanEx >> 8) & 0xFF) == 0xE0) || IsExtendedVirtualKey(vk);
        uint lp = 1u | (scan << 16) | (extended ? (1u << 24) : 0u);
        if (previousDown) lp |= 1u << 30;
        if (up) lp |= (1u << 30) | (1u << 31);
        return (IntPtr)(int)lp;
    }

    // Real input stream: updates async key state and raw input, unlike a message.
    public static bool SendKeyInput(byte vk, bool down) {
        INPUT[] inputs = new INPUT[1];
        inputs[0].type = 1; // INPUT_KEYBOARD
        uint scanEx = MapVirtualKey(vk, MAPVK_VK_TO_VSC_EX);
        inputs[0].u.ki.wVk = vk;
        inputs[0].u.ki.wScan = (ushort)(scanEx & 0xFF);
        uint flags = down ? 0u : 2u;                       // KEYEVENTF_KEYUP
        if ((((scanEx >> 8) & 0xFF) == 0xE0) || IsExtendedVirtualKey(vk)) flags |= 1u; // KEYEVENTF_EXTENDEDKEY
        inputs[0].u.ki.dwFlags = flags;
        inputs[0].u.ki.dwExtraInfo = IntPtr.Zero;
        return SendInput(1, inputs, Marshal.SizeOf(typeof(INPUT))) == 1;
    }

    // Message-queue path for a target that never gets real input.
    public static bool PostKeyMessage(IntPtr hwnd, byte vk, bool up) {
        bool alt = vk == 0x12 || vk == 0xA4 || vk == 0xA5; // ALT arrives as SYSKEY
        uint msg = (uint)(up ? (alt ? WM_SYSKEYUP : WM_KEYUP) : (alt ? WM_SYSKEYDOWN : WM_KEYDOWN));
        IntPtr lp = BuildKeyLParam(vk, up, false);
        if (alt) lp = (IntPtr)((int)lp | (1 << 29));       // context code
        return PostMessage(hwnd, msg, (IntPtr)vk, lp);
    }
}
'@

$PixelSource = @'
using System;

public static class OjbsPixel {
    // data is 32bpp BGRA from Bitmap.LockBits(Format32bppArgb).
    public static int CountPalette(byte[] data, int stride, int x0, int y0, int w, int h,
            int r1, int g1, int b1, int r2, int g2, int b2, int tol) {
        if (data == null || stride <= 0) return 0;
        int width = stride / 4;
        int height = data.Length / stride;
        int x1 = Math.Min(x0 + w, width);
        int y1 = Math.Min(y0 + h, height);
        int tol2 = tol * tol;
        int count = 0;
        for (int y = Math.Max(0, y0); y < y1; y++) {
            int row = y * stride;
            for (int x = Math.Max(0, x0); x < x1; x++) {
                int i = row + x * 4;
                int b = data[i], g = data[i + 1], r = data[i + 2];
                int d1 = (r - r1) * (r - r1) + (g - g1) * (g - g1) + (b - b1) * (b - b1);
                int d2 = (r - r2) * (r - r2) + (g - g2) * (g - g2) + (b - b2) * (b - b2);
                if (d1 <= tol2 || d2 <= tol2) count++;
            }
        }
        return count;
    }

    // Fraction of differing pixels inside an explicit region (clamped to the
    // image). Both buffers must share stride/width/height; the caller checks.
    public static double RegionDiffFraction(byte[] a, byte[] b, int stride, int width, int height,
            int x0, int y0, int w, int h, int channelTol) {
        if (a == null || b == null || stride <= 0) return 0.0;
        int x1 = Math.Min(x0 + w, width);
        int y1 = Math.Min(y0 + h, height);
        long total = 0, diff = 0;
        for (int y = Math.Max(0, y0); y < y1; y++) {
            int row = y * stride;
            for (int x = Math.Max(0, x0); x < x1; x++) {
                int i = row + x * 4;
                int db = Math.Abs(a[i] - b[i]);
                int dg = Math.Abs(a[i + 1] - b[i + 1]);
                int dr = Math.Abs(a[i + 2] - b[i + 2]);
                if (db > channelTol || dg > channelTol || dr > channelTol) diff++;
                total++;
            }
        }
        return total == 0 ? 0.0 : (double)diff / total;
    }

    // Exact count of differing pixels in the region, same rule as the fraction.
    public static long RegionDiffCount(byte[] a, byte[] b, int stride, int width, int height,
            int x0, int y0, int w, int h, int channelTol) {
        if (a == null || b == null || stride <= 0) return 0;
        int x1 = Math.Min(x0 + w, width);
        int y1 = Math.Min(y0 + h, height);
        long diff = 0;
        for (int y = Math.Max(0, y0); y < y1; y++) {
            int row = y * stride;
            for (int x = Math.Max(0, x0); x < x1; x++) {
                int i = row + x * 4;
                if (Math.Abs(a[i] - b[i]) > channelTol ||
                    Math.Abs(a[i + 1] - b[i + 1]) > channelTol ||
                    Math.Abs(a[i + 2] - b[i + 2]) > channelTol) diff++;
            }
        }
        return diff;
    }

    // {largest 4-connected text cluster, total text pixels} in the region.
    // A text pixel is bright, has low colour spread, sits next to something
    // darker (a thin light stroke over a darker field - the HUD font) and,
    // when a reference is given, differs from it. A null reference scores the
    // frame on its own, which is how an F1 toggle is verified: HUD text
    // disappears when the HUD is hidden.
    public static int[] ChangedTextStats(byte[] data, byte[] reference, int stride, int width, int height,
            int x0, int y0, int w, int h, int channelTol, int minChannel, int maxSpread, int minContrast) {
        int[] result = new int[2];
        if (data == null || stride <= 0) return result;
        int ox = Math.Max(0, x0);
        int oy = Math.Max(0, y0);
        int x1 = Math.Min(x0 + w, width);
        int y1 = Math.Min(y0 + h, height);
        int rw = Math.Max(0, x1 - ox);
        int rh = Math.Max(0, y1 - oy);
        if (rw == 0 || rh == 0) return result;
        bool[] mask = new bool[rw * rh];
        for (int y = 0; y < rh; y++) {
            int row = (y + oy) * stride;
            for (int x = 0; x < rw; x++) {
                int i = row + (x + ox) * 4;
                int b = data[i], g = data[i + 1], r = data[i + 2];
                int max = Math.Max(r, Math.Max(g, b));
                int min = Math.Min(r, Math.Min(g, b));
                if (min < minChannel || (max - min) > maxSpread) continue;
                if (reference != null &&
                    Math.Abs(b - reference[i]) <= channelTol &&
                    Math.Abs(g - reference[i + 1]) <= channelTol &&
                    Math.Abs(r - reference[i + 2]) <= channelTol) continue;
                int luma = (r + g + b) / 3;
                bool darkNeighbour = false;
                for (int ny = Math.Max(0, y - 1); ny <= Math.Min(rh - 1, y + 1) && !darkNeighbour; ny++) {
                    int nrow = (ny + oy) * stride;
                    for (int nx = Math.Max(0, x - 1); nx <= Math.Min(rw - 1, x + 1); nx++) {
                        int ni = nrow + (nx + ox) * 4;
                        if ((data[ni] + data[ni + 1] + data[ni + 2]) / 3 <= luma - minContrast) { darkNeighbour = true; break; }
                    }
                }
                if (!darkNeighbour) continue;
                mask[y * rw + x] = true;
                result[1]++;
            }
        }
        int total = rw * rh;
        int[] stack = new int[total];
        bool[] seen = new bool[total];
        for (int start = 0; start < total; start++) {
            if (!mask[start] || seen[start]) continue;
            int top = 0;
            stack[top++] = start;
            seen[start] = true;
            int size = 0;
            while (top > 0) {
                int cur = stack[--top];
                size++;
                int cx = cur % rw, cy = cur / rw;
                if (cx > 0) { int n = cur - 1; if (mask[n] && !seen[n]) { seen[n] = true; stack[top++] = n; } }
                if (cx + 1 < rw) { int n = cur + 1; if (mask[n] && !seen[n]) { seen[n] = true; stack[top++] = n; } }
                if (cy > 0) { int n = cur - rw; if (mask[n] && !seen[n]) { seen[n] = true; stack[top++] = n; } }
                if (cy + 1 < rh) { int n = cur + rw; if (mask[n] && !seen[n]) { seen[n] = true; stack[top++] = n; } }
            }
            if (size > result[0]) result[0] = size;
        }
        return result;
    }

    // Fraction of differing pixels inside the centre region (margin on each side).
    public static double DiffFraction(byte[] a, byte[] b, int stride, int width, int height,
            double margin, int channelTol) {
        if (a == null || b == null || stride <= 0) return 0.0;
        int x0 = (int)(width * margin);
        int x1 = (int)(width * (1.0 - margin));
        int y0 = (int)(height * margin);
        int y1 = (int)(height * (1.0 - margin));
        long total = 0, diff = 0;
        for (int y = y0; y < y1; y++) {
            int row = y * stride;
            for (int x = x0; x < x1; x++) {
                int i = row + x * 4;
                int db = Math.Abs(a[i] - b[i]);
                int dg = Math.Abs(a[i + 1] - b[i + 1]);
                int dr = Math.Abs(a[i + 2] - b[i + 2]);
                if (db > channelTol || dg > channelTol || dr > channelTol) diff++;
                total++;
            }
        }
        return total == 0 ? 0.0 : (double)diff / total;
    }

    // True when the frame carries real content: a non-trivial luma range and
    // something brighter than near-black. A uniform or all-black PrintWindow
    // result returns true from the API but fails here.
    public static bool HasContent(byte[] data, int stride, int minLumaRange, int minMaxLuma) {
        if (data == null || stride <= 0) return false;
        int min = 255, max = 0;
        for (int i = 0; i + 3 < data.Length; i += 16) {
            int l = (data[i] + data[i + 1] + data[i + 2]) / 3;
            if (l < min) min = l;
            if (l > max) max = l;
        }
        return max >= minMaxLuma && (max - min) >= minLumaRange;
    }

    // Mean luminance of the centre region, used to tell the menu backdrop (a 75%
    // black overlay) from ordinary world motion.
    public static double MeanLuma(byte[] data, int stride, int width, int height, double margin) {
        if (data == null || stride <= 0) return 0.0;
        int x0 = (int)(width * margin);
        int x1 = (int)(width * (1.0 - margin));
        int y0 = (int)(height * margin);
        int y1 = (int)(height * (1.0 - margin));
        double sum = 0;
        long n = 0;
        for (int y = y0; y < y1; y++) {
            int row = y * stride;
            for (int x = x0; x < x1; x++) {
                int i = row + x * 4;
                sum += (data[i] + data[i + 1] + data[i + 2]) / 3.0;
                n++;
            }
        }
        return n == 0 ? 0.0 : sum / n;
    }
}
'@

if (-not ('OjbsNative' -as [type])) { Add-Type -TypeDefinition $NativeSource }
if (-not ('OjbsPixel' -as [type])) { Add-Type -TypeDefinition $PixelSource }
# PerMonitorV2 on this thread before any HWND is touched: every coordinate the
# rig reads is then a physical desktop pixel (item 2 of research/109 section 8).
$script:DpiContext = [OjbsNative]::SetThreadDpiAwarenessContext([IntPtr](-4))
Write-Host ("dpi         thread context PerMonitorV2 (previous {0})" -f $script:DpiContext)

# --- small helpers -----------------------------------------------------------
function Add-Check {
    param([string]$Name, [bool]$Pass, [string]$Detail = '')
    $script:Checks.Add([pscustomobject]@{ Name = $Name; Pass = $Pass; Detail = $Detail })
    $tag = if ($Pass) { 'PASS' } else { 'FAIL' }
    $suffix = if ($Detail) { " - $Detail" } else { '' }
    Write-Host ("[{0}] {1}{2}" -f $tag, $Name, $suffix)
}

function Get-RemainingSeconds {
    $left = [int](($script:Deadline - (Get-Date)).TotalSeconds)
    if ($left -lt 5) { return 5 }
    return $left
}

function Read-TextShared {
    param([string]$Path)
    for ($i = 0; $i -lt 3; $i++) {
        try {
            $fs = [System.IO.File]::Open($Path, [System.IO.FileMode]::Open, [System.IO.FileAccess]::Read, [System.IO.FileShare]::ReadWrite)
            $reader = New-Object System.IO.StreamReader($fs)
            try { return $reader.ReadToEnd() } finally { $reader.Dispose() }
        } catch {
            Start-Sleep -Milliseconds 100
        }
    }
    return ''
}

# latest.log is only trusted once this run wrote it: an old file from a previous
# launch must not satisfy a marker assertion.
function Get-FreshLatestLogText {
    if (-not (Test-Path -LiteralPath $LatestLog)) { return '' }
    $item = Get-Item -LiteralPath $LatestLog
    if ($item.LastWriteTime -lt $script:StartTime.AddSeconds(-2)) { return '' }
    return (Read-TextShared $LatestLog)
}

function Get-CombinedLogText {
    $parts = New-Object System.Collections.Generic.List[string]
    foreach ($file in @($script:OutLog, $script:ErrLog)) {
        if (Test-Path -LiteralPath $file) { $parts.Add((Read-TextShared $file)) }
    }
    $parts.Add((Get-FreshLatestLogText))
    return ($parts -join "`n")
}

# This run's own stdout/stderr: the authoritative log for marker and failure
# assertions. latest.log is shared by every game instance on the machine.
function Get-OwnLogText {
    $parts = New-Object System.Collections.Generic.List[string]
    foreach ($file in @($script:OutLog, $script:ErrLog)) {
        if (Test-Path -LiteralPath $file) { $parts.Add((Read-TextShared $file)) }
    }
    return ($parts -join "`n")
}

function Find-MarkerLine {
    param([string]$Text, [string]$Pattern)
    foreach ($line in ($Text -split "`r?`n")) {
        if ($line -match $Pattern) { return $line.Trim() }
    }
    return ''
}

# The helper logs one line when the menu is displayed and one when it returns
# (Boot.logMenuOpened / logMenuReturned). Markers are the deterministic signal;
# pixels are only the fallback.
function Get-MenuMarkerCount {
    param([string]$Marker)
    $text = (Get-OwnLogText) + "`n" + (Get-FreshLatestLogText)
    return ([regex]::Matches($text, [regex]::Escape($Marker))).Count
}

function Get-MenuMarkerState {
    $opened = Get-MenuMarkerCount '[ojbs] menu opened'
    $closed = Get-MenuMarkerCount '[ojbs] menu closed'
    return [pscustomobject]@{ Opened = $opened; Closed = $closed; Open = ($opened -gt $closed) }
}

# The first real cause line of a client crash in this run's own log, if any.
function Get-CrashLine {
    $text = Get-OwnLogText
    $line = Find-MarkerLine $text '^\s*java\.(lang|util)\.[A-Za-z0-9_$]+(Error|Exception):'
    if ($line) { return $line }
    $line = Find-MarkerLine $text 'Description: '
    if ($line) { return $line }
    $line = Find-MarkerLine $text '^\s*exit\s+exit code:'
    return $line
}

function Test-GameProcessAlive {
    if ($script:GameJavaProcess) {
        try {
            $script:GameJavaProcess.Refresh()
            if (-not $script:GameJavaProcess.HasExited) { return $true }
            return $false
        } catch { }
    }
    if ($script:GamePid -gt 0) {
        $proc = Get-Process -Id $script:GamePid -ErrorAction SilentlyContinue
        if ($proc) { return (-not $proc.HasExited) }
    }
    return $false
}

function Write-LogTail {
    param([string]$Label, [string]$Path, [int]$Lines = 25)
    if (-not (Test-Path -LiteralPath $Path)) { return }
    Write-Host "--- $Label (last $Lines lines) ---"
    Get-Content -LiteralPath $Path -Tail $Lines -ErrorAction SilentlyContinue | ForEach-Object { Write-Host "  $_" }
}

function Test-StateInGame {
    if (-not $script:StatePath -or -not (Test-Path -LiteralPath $script:StatePath)) { return $false }
    $text = Read-TextShared $script:StatePath
    return ($text -match '"in_game"\s*:\s*true')
}

function Format-Arg {
    param([string]$Value)
    if ($Value -match '[\s"]') { return '"' + $Value.Replace('"', '\"') + '"' }
    return $Value
}

function Get-NewestSourceTime {
    $newest = [datetime]::MinValue
    $roots = @()
    $crates = Join-Path $RepoRoot 'crates'
    if (Test-Path $crates) {
        foreach ($crate in Get-ChildItem -LiteralPath $crates -Directory) {
            $src = Join-Path $crate.FullName 'src'
            if (Test-Path $src) { $roots += $src }
            $manifest = Join-Path $crate.FullName 'Cargo.toml'
            if (Test-Path $manifest) { $roots += $manifest }
        }
    }
    $helperOut = Join-Path $RepoRoot 'java\ojbs-helper\out'
    if (Test-Path $helperOut) { $roots += $helperOut }
    foreach ($extra in @('Cargo.toml', 'Cargo.lock')) {
        $path = Join-Path $RepoRoot $extra
        if (Test-Path $path) { $roots += $path }
    }
    foreach ($root in $roots) {
        $item = Get-Item -LiteralPath $root
        if ($item.PSIsContainer) {
            $stamp = (Get-ChildItem -LiteralPath $root -Recurse -File | Sort-Object LastWriteTime -Descending | Select-Object -First 1)
            if ($stamp -and $stamp.LastWriteTime -gt $newest) { $newest = $stamp.LastWriteTime }
        } elseif ($item.LastWriteTime -gt $newest) {
            $newest = $item.LastWriteTime
        }
    }
    return $newest
}

function Build-AgentOptions {
    param([string]$Options)
    # Per-process name: two rigs can share the default OutDir without reading
    # each other's state snapshot.
    $statePath = Join-Path $OutDir "state-$PID.json"
    if ($Options -match 'state=([^,]+)') {
        $script:StatePath = $Matches[1].Trim()
        return $Options
    }
    $script:StatePath = $statePath
    $trimmed = $Options.Trim().TrimEnd(',')
    if ($trimmed.Length -eq 0) { return "state=$statePath" }
    return "$trimmed,state=$statePath"
}

# Java feature version (8, 17, 21...) from `java -version`, 0 when it cannot be
# read. The launcher owns runtime selection; the rig only needs the number to
# decide whether the Lunar-menu/Lunar-HUD assertions apply.
function Get-JavaMajorVersion {
    param([string]$Exe)
    if (-not (Test-Path -LiteralPath $Exe)) { return 0 }
    # java -version writes to stderr; with ErrorActionPreference Stop the merged
    # NativeCommandError would throw, so the probe runs under Continue.
    $previousPreference = $ErrorActionPreference
    $ErrorActionPreference = 'Continue'
    try {
        $text = (& $Exe -version 2>&1 | Out-String)
    } finally {
        $ErrorActionPreference = $previousPreference
    }
    try {
        $match = [regex]::Match($text, 'version "(\d+)(?:\.(\d+))?')
        if (-not $match.Success) { return 0 }
        $first = [int]$match.Groups[1].Value
        if ($first -eq 1 -and $match.Groups[2].Success) { return [int]$match.Groups[2].Value }
        return $first
    } catch {
        return 0
    }
}

function New-LaunchArgs {
    param([string]$Options)
    $parts = @('launch', '--account', 'lunar', '--agent', (Format-Arg $AgentDll), '--agent-options', (Format-Arg $Options))
    if ($Java) { $parts += @('--java', (Format-Arg $JavaExe)) }
    if ($LunarMenu) { $parts += '--lunar-menu' }
    if ($NoRefresh) { $parts += '--no-refresh' }
    if ($Server) {
        if ($Server -match '^(?<host>[^:]+):(?<port>\d+)$') {
            $parts += @('--server', $Matches['host'], '--port', $Matches['port'])
        } else {
            $parts += @('--server', $Server)
        }
    }
    return ($parts -join ' ')
}

function As-Hwnd {
    param($Value)
    if ($null -eq $Value) { return [IntPtr]::Zero }
    if ($Value -is [IntPtr]) { return $Value }
    return [IntPtr]$Value
}

function Get-ClientScreenRect {
    param($Hwnd)
    $Hwnd = As-Hwnd $Hwnd
    $rect = New-Object OjbsRect
    if (-not [OjbsNative]::GetClientRect($Hwnd, [ref]$rect)) { throw 'GetClientRect failed' }
    $point = New-Object OjbsPoint
    $point.X = 0
    $point.Y = 0
    if (-not [OjbsNative]::ClientToScreen($Hwnd, [ref]$point)) { throw 'ClientToScreen failed' }
    return [pscustomobject]@{
        X      = $point.X
        Y      = $point.Y
        Width  = $rect.Right - $rect.Left
        Height = $rect.Bottom - $rect.Top
    }
}

# Everything the summary needs to explain a capture: the handle, whether the
# window still exists, whether it can be seen at all, and both rects.
function Get-WindowDiagnostics {
    param([IntPtr]$Hwnd)
    $Hwnd = As-Hwnd $Hwnd
    $exists = [OjbsNative]::IsWindow($Hwnd)
    $visible = $false
    $iconic = $false
    $windowRect = 'n/a'
    $clientRect = 'n/a'
    if ($exists) {
        $visible = [OjbsNative]::IsWindowVisible($Hwnd)
        $iconic = [OjbsNative]::IsIconic($Hwnd)
        $wr = New-Object OjbsRect
        if ([OjbsNative]::GetWindowRect($Hwnd, [ref]$wr)) {
            $windowRect = "{0},{1} {2}x{3}" -f $wr.Left, $wr.Top, ($wr.Right - $wr.Left), ($wr.Bottom - $wr.Top)
        } else {
            $windowRect = 'GetWindowRect failed'
        }
        $cr = New-Object OjbsRect
        if ([OjbsNative]::GetClientRect($Hwnd, [ref]$cr)) {
            $clientRect = "{0}x{1}" -f ($cr.Right - $cr.Left), ($cr.Bottom - $cr.Top)
        } else {
            $clientRect = 'GetClientRect failed'
        }
    }
    return [pscustomobject]@{
        Hwnd       = $Hwnd
        IsWindow   = $exists
        Visible    = $visible
        Iconic     = $iconic
        WindowRect = $windowRect
        ClientRect = $clientRect
    }
}

function Format-WindowDiagnostics {
    param($Diag)
    return ("hwnd 0x{0:X} IsWindow {1} visible {2} iconic {3} rect {4} client {5}" -f `
        $Diag.Hwnd.ToInt64(), $Diag.IsWindow, $Diag.Visible, $Diag.Iconic, $Diag.WindowRect, $Diag.ClientRect)
}

# --- window identity ---------------------------------------------------------
# A bare hwnd or pid is never identity: the window can be recreated and the pid
# recycled. The target tuple is (hwnd, pid, image path, creation time), captured
# once and revalidated before every focus or capture (research/109 section 1.1).
function New-WindowTarget {
    param($Hwnd)
    $Hwnd = As-Hwnd $Hwnd
    if ($Hwnd -eq [IntPtr]::Zero -or -not [OjbsNative]::IsWindow($Hwnd)) { return $null }
    $procId = 0
    [void][OjbsNative]::GetWindowThreadProcessId($Hwnd, [ref]$procId)
    if ($procId -le 0) { return $null }
    $proc = Get-Process -Id $procId -ErrorAction SilentlyContinue
    if (-not $proc) { return $null }
    $path = ''
    try { $path = $proc.MainModule.FileName } catch { $path = '' }
    return [pscustomobject]@{
        Hwnd         = $Hwnd
        Pid          = [int]$procId
        ImagePath    = $path
        CreationTime = $proc.StartTime
    }
}

function Format-WindowTarget {
    param($Target)
    if (-not $Target) { return 'none' }
    return ("hwnd 0x{0:X} pid {1} created {2:o} image '{3}'" -f `
        (As-Hwnd $Target.Hwnd).ToInt64(), $Target.Pid, $Target.CreationTime, $Target.ImagePath)
}

function Test-WindowTarget {
    param($Target)
    if (-not $Target) { return $false }
    $hwnd = As-Hwnd $Target.Hwnd
    if ($hwnd -eq [IntPtr]::Zero -or -not [OjbsNative]::IsWindow($hwnd)) { return $false }
    $procId = 0
    [void][OjbsNative]::GetWindowThreadProcessId($hwnd, [ref]$procId)
    if ([int]$procId -ne [int]$Target.Pid) { return $false }
    $proc = Get-Process -Id $Target.Pid -ErrorAction SilentlyContinue
    if (-not $proc) { return $false }
    try {
        if ($proc.StartTime -ne $Target.CreationTime) { return $false }
        if ($Target.ImagePath) {
            $path = $proc.MainModule.FileName
            if (-not [string]::Equals($path, $Target.ImagePath, [System.StringComparison]::OrdinalIgnoreCase)) { return $false }
        }
    } catch {
        return $false
    }
    return $true
}

function Format-UnresolvedWindow {
    Write-Host 'window      target unresolved; running process and window dump'
    $proc = if ($script:GamePid -gt 0) { Get-Process -Id $script:GamePid -ErrorAction SilentlyContinue } else { $null }
    $alive = if ($proc) { -not $proc.HasExited } else { $false }
    $mainHandle = if ($proc) { (As-Hwnd $proc.MainWindowHandle).ToInt64() } else { 0 }
    Write-Host ("window      game pid {0} alive {1} MainWindowHandle 0x{2:X}" -f $script:GamePid, $alive, $mainHandle)
    if ($script:GamePid -gt 0) {
        $rows = @([OjbsNative]::ListProcessWindows($script:GamePid, 20))
        Write-Host ("window      top-level windows of pid {0}: {1}" -f $script:GamePid, $(if ($rows.Count) { '' } else { 'none' }))
        foreach ($row in $rows) { Write-Host "              $row" }
    }
    $titleMatches = @([OjbsNative]::ListWindows(200) | Where-Object { $_ -match 'Minecraft|LWJGL' })
    Write-Host ("window      titled windows matching Minecraft/LWJGL: {0}" -f $(if ($titleMatches.Count) { '' } else { 'none' }))
    foreach ($row in $titleMatches) { Write-Host "              $row" }
}

# Revalidate the target, or re-enumerate the same window by title/class/pid and
# process MainWindowHandle. Never trusts the stored handle without the tuple.
function Resolve-WindowTarget {
    param($Target = $null, [int]$TimeoutSec = 15)
    $deadline = (Get-Date).AddSeconds($TimeoutSec)
    $lastReason = ''
    while ((Get-Date) -lt $deadline) {
        if (Test-WindowTarget $Target) {
            $script:WindowTarget = $Target
            $hwnd = As-Hwnd $Target.Hwnd
            $reason = 'identity revalidated'
        } else {
            $reason = 'stored target invalid or absent'
            $hwnd = [IntPtr]::Zero
            $found = As-Hwnd ([OjbsNative]::FindGameWindow($WindowTitlePart, $WindowClassPart, $script:GamePid))
            if ($found -ne [IntPtr]::Zero) {
                $hwnd = $found
                $reason = 'enum match by title/class/pid'
            } else {
                $found = As-Hwnd ([OjbsNative]::FindGameWindow($WindowTitlePart, $WindowClassPart, 0))
                if ($found -ne [IntPtr]::Zero) {
                    $hwnd = $found
                    $reason = 'enum match by title/class (pid filter dropped)'
                }
            }
            if ($hwnd -eq [IntPtr]::Zero) {
                $main = [IntPtr]::Zero
                if ($script:GameJavaProcess) {
                    try {
                        $script:GameJavaProcess.Refresh()
                        $main = As-Hwnd $script:GameJavaProcess.MainWindowHandle
                    } catch {
                        $main = [IntPtr]::Zero
                    }
                }
                if ($main -eq [IntPtr]::Zero -and $script:GamePid -gt 0) {
                    $proc = Get-Process -Id $script:GamePid -ErrorAction SilentlyContinue
                    if ($proc) {
                        try { $main = As-Hwnd $proc.MainWindowHandle } catch { $main = [IntPtr]::Zero }
                    }
                }
                if ($main -ne [IntPtr]::Zero -and [OjbsNative]::IsWindow($main)) {
                    $hwnd = $main
                    $reason = 'process MainWindowHandle'
                }
            }
            if ($hwnd -eq [IntPtr]::Zero) {
                $lastReason = 'no window matches title/class and no MainWindowHandle'
                if ($script:GameProcess -and $script:GameProcess.HasExited) { break }
                Start-Sleep -Milliseconds 300
                continue
            }
            $Target = New-WindowTarget $hwnd
            if (-not $Target) {
                $lastReason = 'window has no owning process'
                Start-Sleep -Milliseconds 300
                continue
            }
            Write-Host ("window      {0} ({1})" -f (Format-WindowTarget $Target), $reason)
        }
        $script:WindowTarget = $Target
        $hwnd = As-Hwnd $Target.Hwnd
        # Hidden or minimised has no drawable client area; restore before use.
        if ([OjbsNative]::IsIconic($hwnd)) {
            [void][OjbsNative]::ShowWindow($hwnd, 9)   # SW_RESTORE
            Start-Sleep -Milliseconds 300
        }
        if (-not [OjbsNative]::IsWindowVisible($hwnd)) {
            [void][OjbsNative]::ShowWindow($hwnd, 5)   # SW_SHOW
            Start-Sleep -Milliseconds 300
        }
        return $Target
    }
    Write-Host "window      unresolved after ${TimeoutSec}s ($lastReason)"
    Format-UnresolvedWindow
    return $null
}

# --- timing harness ----------------------------------------------------------
# QPF once, QPC deltas everywhere; timeBeginPeriod(1) is scoped to the run.
function Get-QpcTicks {
    $counter = 0L
    if (-not [OjbsNative]::QueryPerformanceCounter([ref]$counter)) { throw 'QueryPerformanceCounter failed' }
    return $counter
}

function Get-ElapsedMs {
    param([long]$StartTicks)
    if ($script:QpcFrequency -le 0) { return 0.0 }
    $now = Get-QpcTicks
    return [Math]::Round(1000.0 * ($now - $StartTicks) / $script:QpcFrequency, 1)
}

# --- input backend -----------------------------------------------------------
# SendInput writes the real input stream (async key state, raw input, foreground
# queue); PostMessage only reaches one window queue and is the fallback when
# SendInput is blocked (UIPI). The choice is logged, never silent.
function Send-KeyInput {
    param([IntPtr]$Hwnd, [byte]$Vk, [bool]$Down)
    $sent = $false
    try { $sent = [OjbsNative]::SendKeyInput($Vk, $Down) } catch { $sent = $false }
    if ($sent) {
        if ($script:InputBackend -ne 'SendInput') {
            $script:InputBackend = 'SendInput'
            Write-Host 'input       backend SendInput (real input stream)'
        }
        return 'SendInput'
    }
    if ($script:InputBackend -ne 'PostMessage') {
        $script:InputBackend = 'PostMessage'
        Write-Host 'input       SendInput returned 0 (UIPI-blocked or no foreground queue); backend PostMessage'
    }
    [void][OjbsNative]::PostKeyMessage((As-Hwnd $Hwnd), $Vk, (-not $Down))
    return 'PostMessage'
}

function Press-Key {
    param($Hwnd, [byte]$Vk, [int]$HoldMs)
    $start = Get-QpcTicks
    $backend = Send-KeyInput -Hwnd (As-Hwnd $Hwnd) -Vk $Vk -Down $true
    Start-Sleep -Milliseconds $HoldMs
    [void](Send-KeyInput -Hwnd (As-Hwnd $Hwnd) -Vk $Vk -Down $false)
    Write-Host ("input       vk 0x{0:X} hold {1} ms via {2} ({3} ms)" -f $Vk, $HoldMs, $backend, (Get-ElapsedMs $start))
}

# --- focus acquisition -------------------------------------------------------
# SetForegroundWindow is a permission system: direct, then the ALT nudge, then
# AttachThreadInput as a bounded last resort that always detaches.
function Invoke-FocusAcquire {
    param($Target, [int]$TimeoutSec = 8)
    $deadline = (Get-Date).AddSeconds($TimeoutSec)
    $Target = Resolve-WindowTarget -Target $Target -TimeoutSec $TimeoutSec
    if (-not $Target) { return 'no-window' }
    $hwnd = As-Hwnd $Target.Hwnd

    [void][OjbsNative]::SetForegroundWindow($hwnd)
    Start-Sleep -Milliseconds 150
    if ([OjbsNative]::GetForegroundWindow() -eq $hwnd) { return 'SetForegroundWindow' }

    Write-Host 'focus       SetForegroundWindow did not take; trying the ALT nudge via SendInput'
    [void](Send-KeyInput -Hwnd $hwnd -Vk 0x12 -Down $true)
    Start-Sleep -Milliseconds 60
    [void][OjbsNative]::SetForegroundWindow($hwnd)
    [void](Send-KeyInput -Hwnd $hwnd -Vk 0x12 -Down $false)
    Start-Sleep -Milliseconds 150
    if ([OjbsNative]::GetForegroundWindow() -eq $hwnd) { return 'ALT nudge' }

    Write-Host 'focus       ALT nudge did not take; AttachThreadInput as the last resort (bounded)'
    $foreground = [OjbsNative]::GetForegroundWindow()
    $foregroundPid = 0
    $foregroundThread = [OjbsNative]::GetWindowThreadProcessId($foreground, [ref]$foregroundPid)
    $thisThread = [OjbsNative]::GetCurrentThreadId()
    $attached = $false
    try {
        if ($foregroundThread -ne 0 -and $foregroundThread -ne $thisThread) {
            $attached = [OjbsNative]::AttachThreadInput($thisThread, $foregroundThread, $true)
        }
        for ($i = 0; $i -lt 5 -and (Get-Date) -lt $deadline; $i++) {
            [void][OjbsNative]::BringWindowToTop($hwnd)
            [void][OjbsNative]::SetForegroundWindow($hwnd)
            [void][OjbsNative]::SetFocus($hwnd)
            Start-Sleep -Milliseconds 200
            if ([OjbsNative]::GetForegroundWindow() -eq $hwnd) { return 'AttachThreadInput' }
        }
    } finally {
        if ($attached) { [void][OjbsNative]::AttachThreadInput($thisThread, $foregroundThread, $false) }
    }
    return 'none'
}

# --- capture ladder ----------------------------------------------------------
function Test-BitmapContent {
    param([System.Drawing.Bitmap]$Bitmap)
    $pixels = Get-BitmapPixels $Bitmap
    return [OjbsPixel]::HasContent($pixels.Bytes, $pixels.Stride, 8, 12)
}

function New-PrintWindowBitmap {
    param($Hwnd, $Geometry, [uint32]$Flags)
    $Hwnd = As-Hwnd $Hwnd
    if ($Geometry.Width -le 0 -or $Geometry.Height -le 0) { throw 'game window client rect is empty' }
    $bitmap = New-Object System.Drawing.Bitmap $Geometry.Width, $Geometry.Height
    try {
        $graphics = [System.Drawing.Graphics]::FromImage($bitmap)
        try {
            $hdc = $graphics.GetHdc()
            try {
                $ok = [OjbsNative]::PrintWindow($Hwnd, $hdc, $Flags)
            } finally {
                $graphics.ReleaseHdc($hdc)
            }
        } finally {
            $graphics.Dispose()
        }
        if (-not $ok) { throw ("PrintWindow flags 0x{0} returned false" -f $Flags.ToString('X')) }
    } catch {
        $bitmap.Dispose()
        throw
    }
    return $bitmap
}

function New-ScreenBitBltBitmap {
    param($Geometry)
    if ($Geometry.Width -le 0 -or $Geometry.Height -le 0) { throw 'game window client rect is empty' }
    $bitmap = New-Object System.Drawing.Bitmap $Geometry.Width, $Geometry.Height
    try {
        $graphics = [System.Drawing.Graphics]::FromImage($bitmap)
        try {
            $hdcDest = $graphics.GetHdc()
            try {
                $hdcScreen = [OjbsNative]::GetDC([IntPtr]::Zero)
                try {
                    if ($hdcScreen -eq [IntPtr]::Zero) { throw 'GetDC(NULL) failed' }
                    $ok = [OjbsNative]::BitBlt($hdcDest, 0, 0, $Geometry.Width, $Geometry.Height, $hdcScreen, $Geometry.X, $Geometry.Y, [OjbsNative]::SRCCOPY_CAPTUREBLT)
                } finally {
                    [void][OjbsNative]::ReleaseDC([IntPtr]::Zero, $hdcScreen)
                }
            } finally {
                $graphics.ReleaseHdc($hdcDest)
            }
        } finally {
            $graphics.Dispose()
        }
        if (-not $ok) { throw 'BitBlt from the screen DC returned false' }
    } catch {
        $bitmap.Dispose()
        throw
    }
    return $bitmap
}

function Invoke-WgcCapture {
    param($Target, [string]$OutPath)
    & $script:WgcHelperPath --hwnd (As-Hwnd $Target.Hwnd).ToInt64() --out $OutPath 2>&1 | ForEach-Object { Write-Host "wgc         $_" }
    if ($LASTEXITCODE -ne 0) { throw "wgc helper exited $LASTEXITCODE" }
    if (-not (Test-Path -LiteralPath $OutPath)) { throw "wgc helper wrote no file at $OutPath" }
    $image = [System.Drawing.Image]::FromFile($OutPath)
    try { return [System.Drawing.Bitmap]::new($image) } finally { $image.Dispose() }
}

# One entry point: revalidate identity, take the physical client geometry from
# the single geometry function, then walk the ladder until a rung validates.
function Get-CaptureBitmap {
    param($Target)
    $start = Get-QpcTicks
    $Target = Resolve-WindowTarget -Target $Target -TimeoutSec 15
    if (-not $Target) { throw 'game window target is gone (identity invalid, no enum match, no MainWindowHandle)' }
    $hwnd = As-Hwnd $Target.Hwnd
    $script:LastCaptureHwnd = $hwnd
    $geometry = Get-ClientScreenRect $hwnd
    if ($geometry.Width -le 0 -or $geometry.Height -le 0) { throw 'game window client rect is empty' }

    # Rung 1: PrintWindow, PW_RENDERFULLCONTENT first, client-only variant second.
    foreach ($flags in @([uint32]2, [uint32]3)) {
        try {
            $bitmap = New-PrintWindowBitmap $hwnd $geometry $flags
            if (Test-BitmapContent $bitmap) {
                $script:LastCaptureMode = "printwindow(0x$($flags.ToString('X')))"
                Write-Host ("capture     rung 1 PrintWindow flags 0x{0}: content ok ({1} ms)" -f $flags.ToString('X'), (Get-ElapsedMs $start))
                return $bitmap
            }
            Write-Host ("capture     rung 1 PrintWindow flags 0x{0}: rejected, uniform or black bitmap" -f $flags.ToString('X'))
            $bitmap.Dispose()
        } catch {
            Write-Host ("capture     rung 1 PrintWindow flags 0x{0}: {1}" -f $flags.ToString('X'), $_)
        }
    }

    # Rung 2: Windows.Graphics.Capture, only when a helper is present.
    if (Test-Path -LiteralPath $script:WgcHelperPath) {
        try {
            $out = Join-Path $OutDir ("wgc-{0}.png" -f $PID)
            $bitmap = Invoke-WgcCapture -Target $Target -OutPath $out
            if ($bitmap -and (Test-BitmapContent $bitmap)) {
                $script:LastCaptureMode = 'wgc'
                Write-Host ("capture     rung 2 WGC: content ok ({0} ms)" -f (Get-ElapsedMs $start))
                return $bitmap
            }
            if ($bitmap) { $bitmap.Dispose() }
            Write-Host 'capture     rung 2 WGC: rejected, uniform or black bitmap'
        } catch {
            Write-Host "capture     rung 2 WGC failed: $_"
        }
    } else {
        Write-Host "capture     rung 2 WGC skipped: no helper at $script:WgcHelperPath"
    }

    # Rung 3: screen BitBlt of the client rect; includes anything on top.
    $bitmap = New-ScreenBitBltBitmap $geometry
    if (-not (Test-BitmapContent $bitmap)) {
        $bitmap.Dispose()
        throw 'all capture rungs returned an empty image'
    }
    $script:LastCaptureMode = 'screen-bitblt'
    Write-Host ("capture     rung 3 screen BitBlt: content ok ({0} ms)" -f (Get-ElapsedMs $start))
    return $bitmap
}

function Get-BitmapPixels {
    param([System.Drawing.Bitmap]$Bitmap)
    $rect = New-Object System.Drawing.Rectangle 0, 0, $Bitmap.Width, $Bitmap.Height
    $data = $Bitmap.LockBits($rect, [System.Drawing.Imaging.ImageLockMode]::ReadOnly, [System.Drawing.Imaging.PixelFormat]::Format32bppArgb)
    $stride = $data.Stride
    try {
        $length = $stride * $data.Height
        $bytes = New-Object byte[] $length
        [System.Runtime.InteropServices.Marshal]::Copy($data.Scan0, $bytes, 0, $length)
    } finally {
        $Bitmap.UnlockBits($data)
    }
    return [pscustomobject]@{ Bytes = $bytes; Stride = $stride; Width = $Bitmap.Width; Height = $Bitmap.Height }
}

function Get-HudFamilyCount {
    param($Pixels)
    return [OjbsPixel]::CountPalette($Pixels.Bytes, $Pixels.Stride, 0, 0, $HudRegionWidth, $HudRegionHeight,
        $AccentR, $AccentG, $AccentB, $PanelR, $PanelG, $PanelB, $PaletteTolerance)
}

# One decision function shared by the live assertion, the F1 restore probe and
# -SelfTestHudAssert, so the self-test proves the code that actually runs. The
# reference must be HUD-free. Every number is in the detail string whether it
# passes or fails. The family count never gates - it is the info line.
function Test-HudAssert {
    param([System.Drawing.Bitmap]$HudBitmap, $ReferencePixels, [string]$ReferenceSource = 'none')
    $pixels = Get-BitmapPixels $HudBitmap
    $family = Get-HudFamilyCount $pixels
    $sourceText = if ($ReferenceSource) { $ReferenceSource } else { 'none' }
    if (-not $ReferencePixels) {
        return [pscustomobject]@{ Pass = $false; Changed = -1; TextCluster = -1; TextTotal = -1; Family = $family
            Detail = ("no HUD-free reference; family {0} px (info) in {1}x{2}" -f $family, $HudRegionWidth, $HudRegionHeight) }
    }
    if ($ReferencePixels.Width -ne $pixels.Width -or $ReferencePixels.Height -ne $pixels.Height) {
        return [pscustomobject]@{ Pass = $false; Changed = -1; TextCluster = -1; TextTotal = -1; Family = $family
            Detail = ("reference {0} is {1}x{2}, hud is {3}x{4}" -f $sourceText, $ReferencePixels.Width, $ReferencePixels.Height, $pixels.Width, $pixels.Height) }
    }
    $changed = [OjbsPixel]::RegionDiffCount($pixels.Bytes, $ReferencePixels.Bytes, $pixels.Stride, $pixels.Width, $pixels.Height,
        0, 0, $HudRegionWidth, $HudRegionHeight, $HudRegionChannelTolerance)
    $text = [OjbsPixel]::ChangedTextStats($pixels.Bytes, $ReferencePixels.Bytes, $pixels.Stride, $pixels.Width, $pixels.Height,
        0, 0, $HudRegionWidth, $HudRegionHeight, $HudRegionChannelTolerance, $HudTextMinChannel, $HudTextMaxSpread, $HudTextMinContrast)
    $pass = ($changed -ge $HudChangedMin) -and ($text[0] -ge $HudTextClusterMin)
    $detail = ("changed {0} px (need >= {1}) at channel tol {2}; text cluster {3} px (need >= {4}), {5} text px; family {6} px (info); reference {7}" -f `
        $changed, $HudChangedMin, $HudRegionChannelTolerance, $text[0], $HudTextClusterMin, $text[1], $family, $sourceText)
    return [pscustomobject]@{ Pass = $pass; Changed = $changed; TextCluster = $text[0]; TextTotal = $text[1]; Family = $family; Detail = $detail }
}

function Get-ImageInfo {
    param([string]$Path)
    if (-not (Test-Path -LiteralPath $Path)) { return 'missing' }
    $item = Get-Item -LiteralPath $Path
    $image = [System.Drawing.Image]::FromFile($Path)
    try {
        return ("{0}x{1} {2} bytes" -f $image.Width, $image.Height, $item.Length)
    } finally {
        $image.Dispose()
    }
}

function Wait-ForWindow {
    param([int]$TimeoutSec)
    $deadline = (Get-Date).AddSeconds($TimeoutSec)
    while ((Get-Date) -lt $deadline) {
        if ($script:GameProcess -and $script:GameProcess.HasExited) { return [IntPtr]::Zero }
        $hwnd = [OjbsNative]::FindGameWindow($WindowTitlePart, $WindowClassPart, $script:GamePid)
        if ($hwnd -ne [IntPtr]::Zero) {
            Write-Host ("window      found hwnd 0x{0:X} for java pid {1}" -f $hwnd.ToInt64(), $script:GamePid)
            return $hwnd
        }
        Start-Sleep -Milliseconds 500
    }
    return [IntPtr]::Zero
}

function Wait-ForLogMatch {
    param([string]$Pattern, [int]$TimeoutSec)
    $deadline = (Get-Date).AddSeconds($TimeoutSec)
    while ((Get-Date) -lt $deadline) {
        $text = Get-OwnLogText
        if ($text -match $Pattern) { return $true }
        if ($script:GameProcess -and $script:GameProcess.HasExited) { return $false }
        Start-Sleep -Milliseconds 500
    }
    return $false
}

function Wait-ForWorld {
    param([int]$TimeoutSec, [bool]$Multiplayer)
    $deadline = (Get-Date).AddSeconds($TimeoutSec)
    while ((Get-Date) -lt $deadline) {
        if ($script:GameProcess -and $script:GameProcess.HasExited) {
            return [pscustomobject]@{ Ok = $false; Reason = "launcher exited with code $($script:GameProcess.ExitCode)" }
        }
        $text = Get-CombinedLogText
        if ($Multiplayer) {
            if ($text -match 'Connecting to ') {
                $failure = Find-MarkerLine $text '(?i)(Disconnected|Connection refused|ConnectException|Connection reset|Failed to connect|Could not connect)'
                if ($failure) { return [pscustomobject]@{ Ok = $false; Reason = "connect failed: $failure" } }
                $joined = Find-MarkerLine $text '(\[CHAT\]|joined the game|Sending join game)'
                if ($joined) { return [pscustomobject]@{ Ok = $true; Reason = "join marker: $joined" } }
                if (Test-StateInGame) { return [pscustomobject]@{ Ok = $true; Reason = 'state snapshot: in_game=true' } }
            }
        } else {
            $line = Find-MarkerLine $text 'Starting integrated minecraft server'
            if ($line) { return [pscustomobject]@{ Ok = $true; Reason = $line } }
            if (Test-StateInGame) { return [pscustomobject]@{ Ok = $true; Reason = 'state snapshot: in_game=true' } }
        }
        Start-Sleep -Milliseconds 500
    }
    return [pscustomobject]@{ Ok = $false; Reason = "timeout after ${TimeoutSec}s" }
}

function Get-LauncherChildJava {
    param([int]$LauncherPid)
    if ($LauncherPid -le 0) { return 0 }
    $children = Get-CimInstance Win32_Process -Filter "ParentProcessId = $LauncherPid" -ErrorAction SilentlyContinue
    foreach ($child in $children) {
        if ($child.Name -eq 'java.exe') { return [int]$child.ProcessId }
    }
    return 0
}

function Stop-VerifiedProcess {
    <#
    Kill a process object only when it is provably still the process that was
    captured at launch. Pids get recycled on Windows, so an id alone is never
    identity: the caller passes the start time (and optionally the image path)
    recorded while the process was alive. Returns killed | already-exited |
    refused | absent.
    #>
    param(
        [System.Diagnostics.Process]$Process,
        [datetime]$ExpectedStartTime = [datetime]::MinValue,
        [string]$ExpectedPath = '',
        [string]$Label = 'process'
    )
    if (-not $Process) { return 'absent' }
    try {
        if ($Process.HasExited) { return 'already-exited' }
        if ($ExpectedStartTime -ne [datetime]::MinValue) {
            $actualStart = $Process.StartTime
            if ($actualStart -ne $ExpectedStartTime) {
                Write-Host "cleanup     refused $Label pid $($Process.Id): start time $actualStart != recorded $ExpectedStartTime"
                return 'refused'
            }
        }
        if ($ExpectedPath) {
            $actualPath = $Process.MainModule.FileName
            if ($actualPath -ne $ExpectedPath) {
                Write-Host "cleanup     refused $Label pid $($Process.Id): image $actualPath != recorded $ExpectedPath"
                return 'refused'
            }
        }
        $Process.Kill()
        [void]$Process.WaitForExit(5000)
        return 'killed'
    } catch {
        # A stale handle throws; never fall back to the pid.
        return 'refused'
    }
}

function Stop-GameProcesses {
    param($LauncherProcess)
    # Only this run's game, and only through the captured process objects.
    $result = Stop-VerifiedProcess -Process $script:GameJavaProcess -ExpectedStartTime $script:GameJavaStartTime -ExpectedPath $script:GameJavaPath -Label 'java'
    if ($result -eq 'killed') { Write-Host "cleanup     killed java pid $($script:GameJavaProcess.Id)" }
    $result = Stop-VerifiedProcess -Process $LauncherProcess -ExpectedStartTime $script:LauncherStartTime -ExpectedPath $script:LauncherPath -Label 'ojbs-launch'
    if ($result -eq 'killed') { Write-Host "cleanup     killed ojbs-launch pid $($LauncherProcess.Id)" }
}

function Invoke-KillGuardSelfTest {
    Write-Host 'self-test: kill guard refuses a recycled pid'
    $checks = New-Object System.Collections.Generic.List[object]

    # A: short-lived process, recorded while alive, then gone.
    $a = Start-Process powershell -ArgumentList @('-NoProfile', '-Command', 'Start-Sleep -Seconds 1') -PassThru -WindowStyle Hidden
    Start-Sleep -Milliseconds 800
    $aStart = $a.StartTime
    $aPath = $a.MainModule.FileName
    [void]$a.WaitForExit(15000)
    Write-Host "  recorded   pid $($a.Id) start $aStart (exited: $($a.HasExited))"

    # B: a live process standing in for a new process that reused the id.
    $b = Start-Process powershell -ArgumentList @('-NoProfile', '-Command', 'Start-Sleep -Seconds 20') -PassThru -WindowStyle Hidden
    Start-Sleep -Milliseconds 800
    try {
        $bStart = $b.StartTime
        $bPath = $b.MainModule.FileName
        $result = Stop-VerifiedProcess -Process $b -ExpectedStartTime $aStart -ExpectedPath $aPath -Label 'simulated-reuse'
        $alive = -not $b.HasExited
        $checks.Add([pscustomobject]@{ Name = 'recycled pid refused'; Pass = ($result -eq 'refused' -and $alive); Detail = "guard=$result alive=$alive" })
        $result = Stop-VerifiedProcess -Process $b -ExpectedStartTime $bStart -ExpectedPath $bPath -Label 'self-test-child'
        $dead = $b.HasExited
        $checks.Add([pscustomobject]@{ Name = 'matching identity killed'; Pass = ($result -eq 'killed' -and $dead); Detail = "guard=$result exited=$dead" })
    } finally {
        if (-not $b.HasExited) { $b.Kill(); [void]$b.WaitForExit(5000) }
    }

    $failed = 0
    foreach ($check in $checks) {
        $tag = if ($check.Pass) { 'PASS' } else { 'FAIL' }
        if (-not $check.Pass) { $failed++ }
        Write-Host ("[{0}] {1} - {2}" -f $tag, $check.Name, $check.Detail)
    }
    Write-Host ("self-test: {0} passed, {1} failed" -f ($checks.Count - $failed), $failed)
    return ($failed -eq 0)
}

if ($SelfTestKillGuard) {
    $ok = Invoke-KillGuardSelfTest
    if ($ok) { exit 0 }
    exit 1
}

function Invoke-InputSelfTest {
    Write-Host 'self-test: key lParam builder'
    $checks = New-Object System.Collections.Generic.List[object]
    $cases = @(
        @{ Name = 'A key-down'; Vk = [byte]0x41; Up = $false; Prev = $false },
        @{ Name = 'A key-up'; Vk = [byte]0x41; Up = $true; Prev = $false },
        @{ Name = 'A autorepeat'; Vk = [byte]0x41; Up = $false; Prev = $true },
        @{ Name = 'RSHIFT key-down'; Vk = [byte]0xA1; Up = $false; Prev = $false },
        @{ Name = 'RSHIFT key-up'; Vk = [byte]0xA1; Up = $true; Prev = $false },
        @{ Name = 'LEFT key-down (extended)'; Vk = [byte]0x25; Up = $false; Prev = $false },
        @{ Name = 'LEFT key-up (extended)'; Vk = [byte]0x25; Up = $true; Prev = $false }
    )
    foreach ($case in $cases) {
        $lp = [int64]([OjbsNative]::BuildKeyLParam($case.Vk, $case.Up, $case.Prev)).ToInt64() -band 0xFFFFFFFFL
        $scan = ([OjbsNative]::MapVirtualKey($case.Vk, [OjbsNative]::MAPVK_VK_TO_VSC_EX)) -band 0xFF
        $expectedExtended = if ($case.Vk -eq 0x25) { 1 } else { 0 }
        $repeat = $lp -band 0xFFFF
        $scanByte = ($lp -shr 16) -band 0xFF
        $extended = ($lp -shr 24) -band 1
        $prevBit = ($lp -shr 30) -band 1
        $upBit = ($lp -shr 31) -band 1
        $ok = ($repeat -eq 1) -and ($scanByte -eq $scan) -and ($extended -eq $expectedExtended) -and
            ($upBit -eq $(if ($case.Up) { 1 } else { 0 })) -and
            ($prevBit -eq $(if ($case.Up -or $case.Prev) { 1 } else { 0 }))
        $checks.Add([pscustomobject]@{
            Name = $case.Name
            Pass = $ok
            Detail = ("lParam 0x{0:X8} repeat {1} scan 0x{2:X2} extended {3} prev {4} up {5}" -f $lp, $repeat, $scanByte, $extended, $prevBit, $upBit)
        })
    }
    $failed = 0
    foreach ($check in $checks) {
        $tag = if ($check.Pass) { 'PASS' } else { 'FAIL' }
        if (-not $check.Pass) { $failed++ }
        Write-Host ("[{0}] {1} - {2}" -f $tag, $check.Name, $check.Detail)
    }
    Write-Host ("self-test: {0} passed, {1} failed" -f ($checks.Count - $failed), $failed)
    return ($failed -eq 0)
}

if ($SelfTestInput) {
    $ok = Invoke-InputSelfTest
    if ($ok) { exit 0 }
    exit 1
}

function Invoke-HudAssertSelfTest {
    Write-Host 'self-test: HUD assertion (changed pixels + text cluster against a HUD-free reference)'
    $checks = New-Object System.Collections.Generic.List[object]

    # Blank frame: a world with no HUD is pixel-identical to its reference, so
    # both gates - changed pixels and text cluster - have to fail here.
    $blankBase = $null
    $blankHud = $null
    try {
        $blankBase = New-Object System.Drawing.Bitmap 854, 480
        $graphics = [System.Drawing.Graphics]::FromImage($blankBase)
        try {
            $graphics.Clear([System.Drawing.Color]::FromArgb(135, 206, 235))
            $brush = New-Object System.Drawing.SolidBrush ([System.Drawing.Color]::FromArgb(58, 125, 44))
            try { $graphics.FillRectangle($brush, 0, 240, 854, 240) } finally { $brush.Dispose() }
        } finally {
            $graphics.Dispose()
        }
        $blankHud = [System.Drawing.Bitmap]::new($blankBase)
        $blankBasePixels = Get-BitmapPixels $blankBase
        $result = Test-HudAssert -HudBitmap $blankHud -ReferencePixels $blankBasePixels -ReferenceSource 'blank'
        $checks.Add([pscustomobject]@{ Name = 'blank image fails'; Pass = (-not $result.Pass); Detail = $result.Detail })
    } catch {
        $checks.Add([pscustomobject]@{ Name = 'blank image fails'; Pass = $false; Detail = "self-test error: $_" })
    } finally {
        if ($blankHud) { $blankHud.Dispose() }
        if ($blankBase) { $blankBase.Dispose() }
    }

    # Real capture from -OutDir against every HUD-free reference candidate it
    # holds: baseline.png when it was captured with F1 (or menu.png as the
    # fallback). At least one candidate must accept the real HUD.
    $hudPath = Join-Path $OutDir 'hud.png'
    $hudBitmap = $null
    try {
        if (-not (Test-Path -LiteralPath $hudPath)) { throw "no real sample: need $hudPath" }
        $hudBitmap = [System.Drawing.Bitmap]::new($hudPath)
        $candidates = @('baseline.png', 'menu.png') | Where-Object { Test-Path -LiteralPath (Join-Path $OutDir $_) }
        if (-not $candidates) { throw 'no reference candidate: need baseline.png or menu.png next to hud.png' }
        $passed = $false
        $details = New-Object System.Collections.Generic.List[string]
        foreach ($candidate in $candidates) {
            $refBitmap = $null
            try {
                $refBitmap = [System.Drawing.Bitmap]::new((Join-Path $OutDir $candidate))
                $refPixels = Get-BitmapPixels $refBitmap
                $result = Test-HudAssert -HudBitmap $hudBitmap -ReferencePixels $refPixels -ReferenceSource $candidate
                $details.Add(("{0}: {1} ({2})" -f $candidate, $(if ($result.Pass) { 'PASS' } else { 'FAIL' }), $result.Detail))
                if ($result.Pass) { $passed = $true }
            } catch {
                $details.Add(("{0}: error {1}" -f $candidate, $_))
            } finally {
                if ($refBitmap) { $refBitmap.Dispose() }
            }
        }
        $checks.Add([pscustomobject]@{ Name = 'real hud.png passes'; Pass = $passed; Detail = ($details -join ' | ') })
    } catch {
        $checks.Add([pscustomobject]@{ Name = 'real hud.png passes'; Pass = $false; Detail = "$_" })
    } finally {
        if ($hudBitmap) { $hudBitmap.Dispose() }
    }

    $failed = 0
    foreach ($check in $checks) {
        $tag = if ($check.Pass) { 'PASS' } else { 'FAIL' }
        if (-not $check.Pass) { $failed++ }
        Write-Host ("[{0}] {1} - {2}" -f $tag, $check.Name, $check.Detail)
    }
    Write-Host ("self-test: {0} passed, {1} failed" -f ($checks.Count - $failed), $failed)
    return ($failed -eq 0)
}

if ($SelfTestHudAssert) {
    $ok = Invoke-HudAssertSelfTest
    if ($ok) { exit 0 }
    exit 1
}

# --- plan --------------------------------------------------------------------
$frequency = 0L
if (-not [OjbsNative]::QueryPerformanceFrequency([ref]$frequency)) { throw 'QueryPerformanceFrequency failed' }
$script:QpcFrequency = $frequency
Write-Host "timing      QPF $frequency Hz; QPC deltas for every capture and key send"
$ResolvedOptions = Build-AgentOptions $AgentOptions
$LaunchArgs = New-LaunchArgs $ResolvedOptions
$NewestSource = Get-NewestSourceTime
$NeedsBuild = (-not (Test-Path -LiteralPath $AgentDll)) -or
    ($NewestSource -ne [datetime]::MinValue -and (Get-Item -LiteralPath $AgentDll).LastWriteTime -lt $NewestSource)

Write-Host 'live-test: ojbs agent + helper in-game rig'
Write-Host "repo        $RepoRoot"
Write-Host "launcher    $LaunchExe"
Write-Host "agent dll   $AgentDll"
$JavaMajor = Get-JavaMajorVersion $JavaExe
Write-Host "java        $JavaExe (major $JavaMajor)"
Write-Host "lunar-menu  $([bool]$LunarMenu)"
Write-Host "latest.log  $LatestLog"
Write-Host "out dir     $OutDir"
Write-Host "server      $(if ($Server) { $Server } else { 'singleplayer (waits for an integrated server)' })"
Write-Host "timeout     ${TimeoutSec}s"
Write-Host "headless    $([bool]$Headless)"
Write-Host "no-refresh  $([bool]$NoRefresh)"
Write-Host "build       $(if ($NeedsBuild) { 'stale: cargo build -p ojbs-agent --offline' } else { 'fresh' })"
Write-Host "command     $LaunchExe $LaunchArgs"
Write-Host ("asserts     markers (3), world, {0}no onFrame failure, {1}" -f $(if ($Headless) { '' } else { 'HUD pixels, menu diff, ' }), $(if ($Headless) { 'headless: no screenshots' } else { 'screenshots' }))

if ($DryRun) {
    Write-Host 'dry-run: nothing built, nothing launched.'
    exit 0
}

if (-not (Test-Path -LiteralPath $LaunchExe)) {
    throw "missing $LaunchExe - build it first: cargo build -p ojbs-launch --offline"
}
if (-not (Test-Path -LiteralPath $JavaExe)) {
    throw "missing Java at $JavaExe"
}

# One game per .minecraft: a running instance keeps the natives DLLs and the
# client jar locked, so a second launch fails with a sharing violation.
$busy = Get-CimInstance Win32_Process -Filter "Name = 'java.exe'" -ErrorAction SilentlyContinue |
    Where-Object { $_.CommandLine -and $_.CommandLine.Contains($AgentDll) }
if ($busy) {
    $pids = ($busy | ForEach-Object { $_.ProcessId }) -join ', '
    throw "another game instance is already running (java pid $pids); it locks the shared natives dir. Close it and rerun."
}

if ($NeedsBuild) {
    Write-Host 'build       cargo build -p ojbs-agent --offline'
    Push-Location $RepoRoot
    try {
        & cargo build -p ojbs-agent --offline
        if ($LASTEXITCODE -ne 0) { throw "cargo build -p ojbs-agent failed with exit code $LASTEXITCODE" }
    } finally {
        Pop-Location
    }
}

if (-not (Test-Path -LiteralPath $OutDir)) { New-Item -ItemType Directory -Path $OutDir | Out-Null }foreach ($stale in @('menu.png', 'hud.png', 'baseline.png', 'game-out.log', 'game-err.log', 'latest.log', 'summary.txt')) {
    $path = Join-Path $OutDir $stale
    if (Test-Path -LiteralPath $path) { Remove-Item -LiteralPath $path -Force }
}
# Only this run's state snapshot: a concurrent rig run may own another state-*.json.
$ownState = Join-Path $OutDir "state-$PID.json"
if (Test-Path -LiteralPath $ownState) { Remove-Item -LiteralPath $ownState -Force }

# --- run ---------------------------------------------------------------------
$gameProcess = $null
$menuBitmap = $null
$hudBitmap = $null

$script:Deadline = (Get-Date).AddSeconds($TimeoutSec)
$script:StartTime = Get-Date

try {
    # 1 ms timer resolution for the sleep-heavy parts (key holds, settles), scoped
    # to this run and always matched in the finally below.
    if ([OjbsNative]::timeBeginPeriod(1) -eq 0) {
        $script:TimerPeriodRaised = $true
        Write-Host 'timing      timeBeginPeriod(1) raised for this run'
    }
    # The Lunar account file is shared with any other launcher on the machine; a
    # concurrent refresh can lock it for a moment, so an early io failure retries.
    $launchAttempts = 3
    for ($launchTry = 1; $launchTry -le $launchAttempts; $launchTry++) {
        foreach ($redirect in @($script:OutLog, $script:ErrLog)) {
            if (Test-Path -LiteralPath $redirect) { Remove-Item -LiteralPath $redirect -Force -ErrorAction SilentlyContinue }
        }
        $script:GamePid = 0
        $script:GameJavaProcess = $null
        $script:GameJavaStartTime = [datetime]::MinValue
        $gameProcess = Start-Process -FilePath $LaunchExe -ArgumentList $LaunchArgs `
            -RedirectStandardOutput $script:OutLog -RedirectStandardError $script:ErrLog `
            -PassThru -WindowStyle Hidden
        $script:GameProcess = $gameProcess
        $script:LauncherStartTime = $gameProcess.StartTime
        try { $script:LauncherPath = $gameProcess.MainModule.FileName } catch { $script:LauncherPath = '' }
        Write-Host "launch      try $launchTry pid $($gameProcess.Id)"

        # Record the java child while the launcher is alive: cleanup then kills only
        # this run's game, never another instance that shares the DLL path. The
        # Process OBJECT and its start time are kept; the pid alone is not identity.
        $childDeadline = (Get-Date).AddSeconds(20)
        while ((Get-Date) -lt $childDeadline) {
            $child = Get-LauncherChildJava -LauncherPid $gameProcess.Id
            if ($child -gt 0) {
                $script:GamePid = $child
                $childProcess = Get-Process -Id $child -ErrorAction SilentlyContinue
                # Re-confirm the parent right before recording identity: a recycled
                # pid would not be a child of this launcher.
                $parent = (Get-CimInstance Win32_Process -Filter "ProcessId = $child" -ErrorAction SilentlyContinue).ParentProcessId
                if ($childProcess -and $parent -eq $gameProcess.Id) {
                    $script:GameJavaProcess = $childProcess
                    $script:GameJavaStartTime = $childProcess.StartTime
                    try {
                        $childPath = $childProcess.MainModule.FileName
                        if ($childPath -like '*java.exe') { $script:GameJavaPath = $childPath }
                    } catch {
                        $script:GameJavaPath = ''
                    }
                }
                break
            }
            if ($gameProcess.HasExited) { break }
            Start-Sleep -Milliseconds 300
        }
        if ($script:GamePid -gt 0) { Write-Host "game java   pid $($script:GamePid)" }

        if ($gameProcess.HasExited) {
            $errText = ''
            if (Test-Path -LiteralPath $script:ErrLog) { $errText = Read-TextShared $script:ErrLog }
            Write-Host "launcher    exited with code $($gameProcess.ExitCode)"
            if ($launchTry -lt $launchAttempts -and $errText -match 'being used by another process|os error 32') {
                Write-Host 'launch      shared game files locked by another instance; retrying in 3s'
                Start-Sleep -Seconds 3
                continue
            }
            Write-LogTail -Label 'game stderr' -Path $script:ErrLog
        }
        break
    }

    $markers = @(
        @{ Name = 'marker hook frame armed'; Pattern = '\[ojbs-agent\] hook frame armed at h\(\)V#\d+' },
        @{ Name = 'marker Boot ready'; Pattern = '\[ojbs-helper\] Boot ready \(helper=OjbsHelper, screen=OjbsScreen, world=true\)' },
        @{ Name = 'marker frame helper ready'; Pattern = '\[ojbs-agent\] frame helper ready' }
    )
    foreach ($marker in $markers) {
        $ok = Wait-ForLogMatch -Pattern $marker.Pattern -TimeoutSec (Get-RemainingSeconds)
        $line = ''
        if ($ok) { $line = Find-MarkerLine (Get-OwnLogText) $marker.Pattern }
        Add-Check -Name $marker.Name -Pass $ok -Detail $(if ($ok) { $line } else { 'not seen before timeout' })
    }
    if ($gameProcess.HasExited) {
        Write-Host "launcher    exited with code $($gameProcess.ExitCode)"
        Write-LogTail -Label 'game stderr' -Path $script:ErrLog
    }

    $world = Wait-ForWorld -TimeoutSec (Get-RemainingSeconds) -Multiplayer ([bool]$Server)
    Add-Check -Name 'world loaded' -Pass $world.Ok -Detail $world.Reason
    if (-not $world.Ok) {
        Write-LogTail -Label 'game stdout' -Path $script:OutLog
        Write-LogTail -Label 'game stderr' -Path $script:ErrLog
        Write-LogTail -Label 'latest.log' -Path $LatestLog
    }

    $hwnd = Wait-ForWindow -TimeoutSec (Get-RemainingSeconds)
    $windowOk = $hwnd -ne [IntPtr]::Zero
    Add-Check -Name 'game window found' -Pass $windowOk -Detail $(if ($windowOk) { "title '$WindowTitlePart' class '$WindowClassPart'" } else { 'not seen before timeout' })

    $target = $null
    if ($windowOk) {
        # Identity, not the handle: (hwnd, pid, image path, creation time), kept in
        # $script:WindowTarget and revalidated before every focus and capture.
        $target = Resolve-WindowTarget -Target $null -TimeoutSec 15
        if ($target) {
            $hwnd = As-Hwnd $target.Hwnd
            Write-Host ("window      target {0}" -f (Format-WindowTarget $target))
            $focusStart = Get-QpcTicks
            $focusMethod = Invoke-FocusAcquire -Target $target
            $focused = ($focusMethod -ne 'none' -and $focusMethod -ne 'no-window')
            Write-Host ("focus       {0} via {1} ({2} ms)" -f $(if ($focused) { 'game window is foreground' } else { 'could not confirm foreground; sending keys anyway' }), $focusMethod, (Get-ElapsedMs $focusStart))
        } else {
            Write-Host 'window      no identity-checked target; skipping focus and captures'
            $hwnd = [IntPtr]::Zero
        }
    }

    # A dead game explains every capture failure that follows; say it out loud.
    $script:GameExitReason = ''
    if (-not (Test-GameProcessAlive)) {
        $script:GameExitReason = Get-CrashLine
        $codeText = ''
        try {
            if ($script:GameJavaProcess -and $script:GameJavaProcess.HasExited -and $null -ne $script:GameJavaProcess.ExitCode) {
                $codeText = " (exit code $($script:GameJavaProcess.ExitCode))"
            }
        } catch {
            $codeText = ''
        }
        Write-Host "game        java exited${codeText}: $(if ($script:GameExitReason) { $script:GameExitReason } else { 'no crash line in the log' })"
    }

    $captured = $false
    $menuOpen = $false
    $menuSource = 'none'
    $menuPixels = $null
    $baselinePixels = $null
    $hudDrop = 0
    if (-not $Headless -and $target) {
        $diag = Get-WindowDiagnostics $hwnd
        $script:LastCaptureDiag = Format-WindowDiagnostics $diag
        Write-Host "window      $($script:LastCaptureDiag)"
        $menuPath = Join-Path $OutDir 'menu.png'
        $hudPath = Join-Path $OutDir 'hud.png'
        $baselinePath = Join-Path $OutDir 'baseline.png'
        $baselineBitmap = $null
        $baselineMean = 0.0
        try {
            # A screen can already be open at capture time (a Lunar screen left by
            # the join flow). The menu is a RSHIFT toggle, so one press closes what
            # is open; normalise to the world before the baseline. Bounded, and only
            # when the helper's own marker says a menu screen is up.
            if ((Get-MenuMarkerState).Open) {
                Write-Host 'capture     a menu screen is already open before the baseline; toggling it closed'
                Press-Key -Hwnd (As-Hwnd $target.Hwnd) -Vk ([byte]$VkRShift) -HoldMs 160
                $closeWait = (Get-Date).AddSeconds(2)
                while ((Get-Date) -lt $closeWait -and (Get-MenuMarkerState).Open) { Start-Sleep -Milliseconds 150 }
                Start-Sleep -Milliseconds 400
            }
            # Baseline first: the menu backdrop can then be told apart from ordinary
            # world motion between two captures.
            # The window can still resize right after the world loads (a saved size
            # applied late), so the baseline is only taken once the client size holds
            # for two reads.
            $stableGeometry = $null
            $geometryDeadline = (Get-Date).AddSeconds(5)
            while ((Get-Date) -lt $geometryDeadline) {
                $geometryNow = Get-ClientScreenRect (As-Hwnd $target.Hwnd)
                if ($stableGeometry -and $geometryNow.Width -eq $stableGeometry.Width -and $geometryNow.Height -eq $stableGeometry.Height) { break }
                $stableGeometry = $geometryNow
                Start-Sleep -Milliseconds 400
            }
            if ($stableGeometry) {
                Write-Host ("capture     client geometry stable at {0}x{1} (origin {2},{3})" -f $stableGeometry.Width, $stableGeometry.Height, $stableGeometry.X, $stableGeometry.Y)
            }
            # The HUD reference must be HUD-free. The 2026-12-19 investigation
            # proved the old baseline was captured with the HUD already drawn, so
            # "region changed vs baseline" could never fire (0 changed pixels).
            # F1 is the vanilla HUD toggle: hide, capture, then restore. The text
            # count is measured on each frame to arm the restore check below; the
            # baseline is only used as a reference when the HUD assertion actually
            # accepts it (menu.png is the always-HUD-free fallback candidate).
            $anchorBitmap = Get-CaptureBitmap $target
            try {
                $anchorPixels = Get-BitmapPixels $anchorBitmap
                $anchorText = ([OjbsPixel]::ChangedTextStats($anchorPixels.Bytes, $null, $anchorPixels.Stride, $anchorPixels.Width, $anchorPixels.Height,
                    0, 0, $HudRegionWidth, $HudRegionHeight, $HudRegionChannelTolerance, $HudTextMinChannel, $HudTextMaxSpread, $HudTextMinContrast))[1]
            } finally {
                $anchorBitmap.Dispose()
            }
            Press-Key -Hwnd (As-Hwnd $target.Hwnd) -Vk ([byte]$VkF1) -HoldMs 120
            Start-Sleep -Milliseconds 600
            $baselineBitmap = Get-CaptureBitmap $target
            $baselineBitmap.Save($baselinePath, [System.Drawing.Imaging.ImageFormat]::Png)
            Write-Host ("capture     baseline.png ({0}; mode {1} hwnd 0x{2:X})" -f (Get-ImageInfo $baselinePath), $script:LastCaptureMode, $script:LastCaptureHwnd.ToInt64())
            $baselinePixels = Get-BitmapPixels $baselineBitmap
            $baselineMean = [OjbsPixel]::MeanLuma($baselinePixels.Bytes, $baselinePixels.Stride, $baselinePixels.Width, $baselinePixels.Height, $MenuCenterMargin)
            $baselineText = ([OjbsPixel]::ChangedTextStats($baselinePixels.Bytes, $null, $baselinePixels.Stride, $baselinePixels.Width, $baselinePixels.Height,
                0, 0, $HudRegionWidth, $HudRegionHeight, $HudRegionChannelTolerance, $HudTextMinChannel, $HudTextMaxSpread, $HudTextMinContrast))[1]
            $hiddenChanged = [OjbsPixel]::RegionDiffCount($baselinePixels.Bytes, $anchorPixels.Bytes, $baselinePixels.Stride, $baselinePixels.Width, $baselinePixels.Height,
                0, 0, $HudRegionWidth, $HudRegionHeight, $HudRegionChannelTolerance)
            $hudDrop = $anchorText - $baselineText
            Write-Host ("capture     HUD reference candidate: F1 changed {0} px, text {1} -> {2} px ({3}); scored against the HUD at assert time" -f `
                $hiddenChanged, $anchorText, $baselineText, $(if ($hudDrop -ge $HudHideDropMin) { 'HUD text dropped' } else { 'no clear text drop' }))
            # Restore the HUD right away; the motion probe below checks the text came back.
            Press-Key -Hwnd (As-Hwnd $target.Hwnd) -Vk ([byte]$VkF1) -HoldMs 120
            Start-Sleep -Milliseconds 600

            # A centre diff alone cannot tell a menu from the world moving: the
            # camera animates between any two captures. Measure the no-input
            # motion over the same interval so the pixel fallback can require the
            # menu capture to clear it.
            $motionFrac = 0.0
            $motionBitmap = $null
            try {
                Start-Sleep -Milliseconds 1200
                $motionBitmap = Get-CaptureBitmap $target
                $motionPixels = Get-BitmapPixels $motionBitmap
                # A lost F1 restore would leave the HUD hidden for the rest of the
                # run, so when the hide clearly dropped text the restore must
                # bring it back to at least halfway to the anchor level; a miss
                # gets another bounded F1 press and capture.
                if ($hudDrop -ge $HudHideDropMin) {
                    $restoreTextMin = $baselineText + [int]($hudDrop / 2)
                    $probeText = ([OjbsPixel]::ChangedTextStats($motionPixels.Bytes, $null, $motionPixels.Stride, $motionPixels.Width, $motionPixels.Height,
                        0, 0, $HudRegionWidth, $HudRegionHeight, $HudRegionChannelTolerance, $HudTextMinChannel, $HudTextMaxSpread, $HudTextMinContrast))[1]
                    for ($restoreTry = 1; $restoreTry -le 2 -and $probeText -lt $restoreTextMin; $restoreTry++) {
                        Write-Host ("capture     HUD restore check {0}: text {1} px, want >= {2} px; pressing F1 again" -f $restoreTry, $probeText, $restoreTextMin)
                        Press-Key -Hwnd (As-Hwnd $target.Hwnd) -Vk ([byte]$VkF1) -HoldMs 120
                        Start-Sleep -Milliseconds 600
                        $motionBitmap.Dispose()
                        $motionBitmap = Get-CaptureBitmap $target
                        $motionPixels = Get-BitmapPixels $motionBitmap
                        $probeText = ([OjbsPixel]::ChangedTextStats($motionPixels.Bytes, $null, $motionPixels.Stride, $motionPixels.Width, $motionPixels.Height,
                            0, 0, $HudRegionWidth, $HudRegionHeight, $HudRegionChannelTolerance, $HudTextMinChannel, $HudTextMaxSpread, $HudTextMinContrast))[1]
                    }
                    if ($probeText -ge $restoreTextMin) {
                        Write-Host ("capture     HUD restore confirmed: text {0} px >= {1} px" -f $probeText, $restoreTextMin)
                    } else {
                        Write-Host ("capture     HUD restore NOT confirmed: text {0} px < {1} px; hud.png will show it" -f $probeText, $restoreTextMin)
                    }
                }
                if ($motionPixels.Width -eq $baselinePixels.Width -and $motionPixels.Height -eq $baselinePixels.Height) {
                    $motionFrac = [OjbsPixel]::DiffFraction($motionPixels.Bytes, $baselinePixels.Bytes, $motionPixels.Stride, $motionPixels.Width, $motionPixels.Height, $MenuCenterMargin, $MenuChannelTolerance)
                    Write-Host ("capture     motion probe (no input, 1.2 s): centre diff vs baseline {0:P1}; pixel threshold {1:P1}" -f $motionFrac, [Math]::Max($MenuDiffMin, $motionFrac * 1.5))
                } else {
                    Write-Host 'capture     motion probe dimensions differ from baseline; pixel threshold stays 5.0 %'
                }
            } catch {
                Write-Host "capture     motion probe failed ($_); pixel threshold stays 5.0 %"
            } finally {
                if ($motionBitmap) { $motionBitmap.Dispose() }
            }

            # RSHIFT opens the helper menu. The key is held for several frames
            # (160 ms, 300 ms on the retry) so a keydown between two game polls is
            # not lost, and the whole press is retried once when nothing changed.
            for ($attempt = 1; $attempt -le 2; $attempt++) {
                $holdMs = if ($attempt -eq 1) { 160 } else { 300 }
                $markersBefore = Get-MenuMarkerState
                Press-Key -Hwnd (As-Hwnd $target.Hwnd) -Vk ([byte]$VkRShift) -HoldMs $holdMs
                Start-Sleep -Milliseconds 1200
                if ($menuBitmap) { $menuBitmap.Dispose(); $menuBitmap = $null }
                $menuBitmap = Get-CaptureBitmap $target
                $menuBitmap.Save($menuPath, [System.Drawing.Imaging.ImageFormat]::Png)
                $menuPixels = Get-BitmapPixels $menuBitmap
                $menuMean = [OjbsPixel]::MeanLuma($menuPixels.Bytes, $menuPixels.Stride, $menuPixels.Width, $menuPixels.Height, $MenuCenterMargin)
                $frac = 0.0
                if ($menuPixels.Width -eq $baselinePixels.Width -and $menuPixels.Height -eq $baselinePixels.Height) {
                    $frac = [OjbsPixel]::DiffFraction($menuPixels.Bytes, $baselinePixels.Bytes, $menuPixels.Stride, $menuPixels.Width, $menuPixels.Height, $MenuCenterMargin, $MenuChannelTolerance)
                }
                # Detection: the helper's log marker first, pixels as the fallback.
                # Pixel fallback: clear 1.5x the measured camera motion, OR a large
                # brightness drop with any real change (a dark menu backdrop).
                $markersAfter = Get-MenuMarkerState
                $pixelThreshold = [Math]::Max($MenuDiffMin, $motionFrac * 1.5)
                $brightnessDrop = ($baselineMean -gt 0) -and ($menuMean -lt ($baselineMean * 0.7))
                $pixelOpen = ($frac -gt $pixelThreshold) -or ($brightnessDrop -and $frac -gt $MenuDiffMin)
                $menuOpen = $markersAfter.Open -or $pixelOpen
                $menuSource = if ($markersAfter.Open) { 'log marker' } elseif ($pixelOpen) { 'pixels' } else { 'none' }
                Write-Host ("capture     menu.png attempt {0} hold {1} ms ({2}; mode {3})" -f $attempt, $holdMs, (Get-ImageInfo $menuPath), $script:LastCaptureMode)
                Write-Host ("detect      markers opened {0} closed {1} (before {2}/{3}); centre diff vs baseline {4:P1} (pixel threshold {5:P1}), mean {6:N1} vs baseline {7:N1} (drop {8}) -> {9} via {10}" -f `
                    $markersAfter.Opened, $markersAfter.Closed, $markersBefore.Opened, $markersBefore.Closed, $frac, $pixelThreshold, $menuMean, $baselineMean, $brightnessDrop, $(if ($menuOpen) { 'MENU OPEN' } else { 'not open' }), $menuSource)
                if ($menuOpen) { break }
                if ($attempt -lt 2) { Write-Host 'capture     RSHIFT changed nothing; retrying with a longer hold' }
            }
        } catch {
            Write-Warning "menu capture failed: $_"
        } finally {
            if ($baselineBitmap) { $baselineBitmap.Dispose() }
        }

        # Close the menu, then guarantee hud.png is the HUD, not a screen.
        $hudValid = $false
        $hudFailureReason = ''
        $escSent = 0
        if ($menuOpen) {
            $closedBefore = (Get-MenuMarkerState).Closed
            Press-Key -Hwnd (As-Hwnd $target.Hwnd) -Vk ([byte]$VkEscape) -HoldMs 160
            $escSent++
            # The helper logs "[ojbs] menu closed" when it returns; wait for it,
            # bounded, so the next capture is not taken mid-transition.
            $closeDeadline = (Get-Date).AddSeconds(2)
            while ((Get-Date) -lt $closeDeadline -and (Get-MenuMarkerState).Closed -le $closedBefore) {
                Start-Sleep -Milliseconds 150
            }
            Start-Sleep -Milliseconds 400
        } else {
            Write-Host 'capture     menu did not open after RSHIFT (held >= 150 ms, retried once); known input-delivery limit, not a menu bug'
        }

        try {
            # The ESC that closes the helper menu can also reach the game and open
            # the pause screen (one keystroke, two handlers), so a frame that still
            # matches the menu or a dark backdrop gets another ESC, bounded to 3
            # captures and at most 2 ESCs total.
            for ($hudTry = 1; $hudTry -le 3; $hudTry++) {
                if ($hudBitmap) { $hudBitmap.Dispose() }
                $hudBitmap = Get-CaptureBitmap $target
                $hudBitmap.Save($hudPath, [System.Drawing.Imaging.ImageFormat]::Png)
                $probePixels = Get-BitmapPixels $hudBitmap
                $hudMean = [OjbsPixel]::MeanLuma($probePixels.Bytes, $probePixels.Stride, $probePixels.Width, $probePixels.Height, $MenuCenterMargin)
                $hudVsMenu = -1.0
                $menuComparable = $menuPixels -and $probePixels.Width -eq $menuPixels.Width -and $probePixels.Height -eq $menuPixels.Height
                if ($menuComparable) {
                    $hudVsMenu = [OjbsPixel]::DiffFraction($probePixels.Bytes, $menuPixels.Bytes, $probePixels.Stride, $probePixels.Width, $probePixels.Height, $MenuCenterMargin, $MenuChannelTolerance)
                }
                $hudVsBaseline = 0.0
                if ($baselinePixels -and $probePixels.Width -eq $baselinePixels.Width -and $probePixels.Height -eq $baselinePixels.Height) {
                    $hudVsBaseline = [OjbsPixel]::DiffFraction($probePixels.Bytes, $baselinePixels.Bytes, $probePixels.Stride, $probePixels.Width, $probePixels.Height, $MenuCenterMargin, $MenuChannelTolerance)
                }
                $stillMenu = $menuOpen -and $menuComparable -and ($hudVsMenu -le $MenuDiffMin)
                $stillScreen = ($baselineMean -gt 0) -and ($hudMean -lt ($baselineMean * 0.75))
                $menuDiffText = if ($menuComparable) { '{0:P1}' -f $hudVsMenu } else { 'n/a (dimensions differ)' }
                Write-Host ("capture     hud.png try {0} ({1}; mode {2}; mean {3:N1}; centre diff vs menu {4}, vs baseline {5:P1})" -f $hudTry, (Get-ImageInfo $hudPath), $script:LastCaptureMode, $hudMean, $menuDiffText, $hudVsBaseline)
                if (-not $stillMenu -and -not $stillScreen) { $hudValid = $true; break }
                if ($escSent -ge 2) { break }
                Write-Host ("capture     hud.png still looks like a screen ({0}); pressing ESC ({1}/2)" -f $(if ($stillMenu) { 'matches menu.png' } else { 'dark backdrop' }), ($escSent + 1))
                Press-Key -Hwnd (As-Hwnd $target.Hwnd) -Vk ([byte]$VkEscape) -HoldMs 160
                $escSent++
                Start-Sleep -Milliseconds 1000
            }
            if (-not $hudValid) {
                $hudFailureReason = 'hud capture still showed a screen after 2 ESCs'
                Write-Host "capture     hud capture FAILED: $hudFailureReason"
            }
            $captured = $hudValid
        } catch {
            $hudFailureReason = "hud capture failed: $_"
            Write-Warning $hudFailureReason
        }

        # --- assertion (b): HUD in the top-left region -------------------------------
        # Two gates against a HUD-free reference: enough changed pixels that a
        # static world cannot explain them, and at least one changed text-coloured
        # cluster. Two reference candidates exist - baseline.png (captured with
        # F1 hiding the HUD) and menu.png (the helper skips the HUD while a screen
        # is open) - and the HUD evidence has to hold against at least one of
        # them; every candidate's numbers are logged. The family count is info.
        if ($captured -and $hudBitmap) {
            $references = New-Object System.Collections.Generic.List[object]
            if ($baselinePixels) { $references.Add([pscustomobject]@{ Source = 'baseline.png (F1-hidden attempt)'; Pixels = $baselinePixels }) }
            if ($menuPixels) { $references.Add([pscustomobject]@{ Source = 'menu.png (HUD skipped while a screen is open)'; Pixels = $menuPixels }) }
            if ($references.Count -eq 0) {
                $hudAssert = Test-HudAssert -HudBitmap $hudBitmap -ReferencePixels $null
                Add-Check -Name 'hud palette pixels' -Pass $false -Detail $hudAssert.Detail
            } else {
                $hudPass = $false
                $details = New-Object System.Collections.Generic.List[string]
                foreach ($reference in $references) {
                    $result = Test-HudAssert -HudBitmap $hudBitmap -ReferencePixels $reference.Pixels -ReferenceSource $reference.Source
                    $details.Add(("{0}: {1} ({2})" -f $reference.Source, $(if ($result.Pass) { 'PASS' } else { 'FAIL' }), $result.Detail))
                    if ($result.Pass) { $hudPass = $true }
                }
                Add-Check -Name 'hud palette pixels' -Pass $hudPass -Detail ($details -join ' | ')
            }
        } else {
            $why = if ($hudFailureReason) { $hudFailureReason } else { 'hud.png not captured' }
            Add-Check -Name 'hud palette pixels' -Pass $false -Detail $why
        }

        # --- assertion (c): the menu changed the centre of the frame -----------------
        if ($captured -and $menuBitmap -and $hudBitmap -and $menuPixels) {
            $hudPixels = Get-BitmapPixels $hudBitmap
            if ($menuPixels.Width -eq $hudPixels.Width -and $menuPixels.Height -eq $hudPixels.Height) {
                $menuVsHud = [OjbsPixel]::DiffFraction($menuPixels.Bytes, $hudPixels.Bytes, $menuPixels.Stride, $menuPixels.Width, $menuPixels.Height, $MenuCenterMargin, $MenuChannelTolerance)
                $baselineVsHud = 0.0
                if ($baselinePixels -and $baselinePixels.Width -eq $hudPixels.Width -and $baselinePixels.Height -eq $hudPixels.Height) {
                    $baselineVsHud = [OjbsPixel]::DiffFraction($baselinePixels.Bytes, $hudPixels.Bytes, $baselinePixels.Stride, $baselinePixels.Width, $baselinePixels.Height, $MenuCenterMargin, $MenuChannelTolerance)
                }
                Add-Check -Name 'menu opened (centre diff)' -Pass ($menuOpen -and $menuVsHud -gt $MenuDiffMin) `
                    -Detail ("menu detected: {0} via {1}; {2:P1} of centre-60% pixels differ menu vs hud (need > {3:P0}); baseline vs hud {4:P1}" -f $menuOpen, $menuSource, $menuVsHud, $MenuDiffMin, $baselineVsHud)
            } else {
                Add-Check -Name 'menu opened (centre diff)' -Pass $false -Detail 'menu.png and hud.png dimensions differ'
            }
        } else {
            $why = if ($hudFailureReason) {
                $hudFailureReason
            } elseif (-not $menuOpen) {
                'menu not detected open (RSHIFT input not delivered; known input-delivery limit)'
            } else {
                'screenshots not captured'
            }
            Add-Check -Name 'menu opened (centre diff)' -Pass $false -Detail $why
        }
    } elseif (-not $Headless) {
        Add-Check -Name 'hud palette pixels' -Pass $false -Detail 'no game window'
        Add-Check -Name 'menu opened (centre diff)' -Pass $false -Detail 'no game window'
    }

    # --- assertion (d): the helper never failed a frame ---------------------------
    $finalText = Get-OwnLogText
    $frameFailure = Find-MarkerLine $finalText '\[ojbs\] onFrame (failed|disabled after)'
    Add-Check -Name 'no onFrame failure' -Pass (-not [bool]$frameFailure) -Detail $(if ($frameFailure) { $frameFailure } else { 'no "[ojbs] onFrame failed" / "disabled after" line' })

    # --- Lunar menu / real HUD evidence (Java 17+ with -LunarMenu) ---------------
    # The launcher logs which Lunar menu jars it added; the helper logs the screen
    # class it displayed and whether the real HUD path (-Dojbs.lunarHud) initialised.
    # A Lunar menu that falls back to the ojbs screen shows up as an Ojbs* class.
    if ($LunarMenu -and $JavaMajor -ge 17) {
        $lunarText = (Get-OwnLogText) + "`n" + (Get-FreshLatestLogText)

        $jarsLine = Find-MarkerLine $lunarText 'lunar-menu: added \d+ jar\(s\)'
        Add-Check -Name 'lunar menu jars loaded' -Pass ([bool]$jarsLine) `
            -Detail $(if ($jarsLine) { $jarsLine } else { 'no "lunar-menu: added N jar(s)" line from the launcher' })

        $menuClass = ''
        $menuLine = ''
        foreach ($match in [regex]::Matches($lunarText, '\[ojbs\] menu opened (\S+)')) {
            $menuClass = $match.Groups[1].Value
            $menuLine = $match.Value
        }
        $menuIsLunar = [bool]$menuClass -and ($menuClass -notmatch '^Ojbs')
        Add-Check -Name 'lunar menu opened' -Pass $menuIsLunar `
            -Detail $(if ($menuLine) { "$menuLine (Lunar class: $menuIsLunar)" } else { 'no "[ojbs] menu opened <screen>" line' })

        $hudReady = Find-MarkerLine $lunarText '\[ojbs-helper\] Lunar HUD ready \(renderer='
        $hudOff = Find-MarkerLine $lunarText '\[ojbs-helper\] Lunar HUD off '
        $hudDisabled = Find-MarkerLine $lunarText '\[ojbs-helper\] Lunar HUD disabled after'
        $hudFailed = Find-MarkerLine $lunarText '\[ojbs-helper\] Boot lunar HUD failed'
        $hudPass = [bool]$hudReady -and -not $hudOff -and -not $hudDisabled
        $hudDetail = if ($hudReady) {
            $hudReady + $(if ($hudDisabled) { " | $hudDisabled" } elseif ($hudFailed) { " | $hudFailed" } else { '' })
        } elseif ($hudOff) {
            $hudOff
        } elseif ($hudDisabled) {
            $hudDisabled
        } elseif ($hudFailed) {
            $hudFailed
        } else {
            'no "Lunar HUD ready" / "Lunar HUD off" line: -Dojbs.lunarHud never initialised'
        }
        Add-Check -Name 'lunar hud path (ojbs.lunarHud)' -Pass $hudPass -Detail $hudDetail
    }

    # --- evidence: copy the game log alongside the captures -----------------------
    try {
        if (Test-Path -LiteralPath $LatestLog) {
            $copy = Read-TextShared $LatestLog
            [System.IO.File]::WriteAllText((Join-Path $OutDir 'latest.log'), $copy)
        }
    } catch {
        Write-Warning "could not copy latest.log: $_"
    }
} finally {
    if ($menuBitmap) { $menuBitmap.Dispose() }
    if ($hudBitmap) { $hudBitmap.Dispose() }
    if (-not $KeepOpen) {
        Stop-GameProcesses -LauncherProcess $gameProcess
    } elseif ($gameProcess) {
        Write-Host "keep-open   game left running (launcher pid $($gameProcess.Id))"
    }
    if ($script:TimerPeriodRaised) {
        [void][OjbsNative]::timeEndPeriod(1)
        $script:TimerPeriodRaised = $false
    }
}

# --- summary -----------------------------------------------------------------
$passed = @($script:Checks | Where-Object { $_.Pass }).Count
$failed = @($script:Checks | Where-Object { -not $_.Pass }).Count
Write-Host ''
Write-Host "assertions  $passed passed, $failed failed"
foreach ($check in $script:Checks) {
    $tag = if ($check.Pass) { 'PASS' } else { 'FAIL' }
    Write-Host ("  [{0}] {1}{2}" -f $tag, $check.Name, $(if ($check.Detail) { " - $($check.Detail)" } else { '' }))
}
if (-not $Headless) {
    Write-Host "baseline.png $(Get-ImageInfo (Join-Path $OutDir 'baseline.png'))"
    Write-Host "menu.png    $(Get-ImageInfo (Join-Path $OutDir 'menu.png'))"
    Write-Host "hud.png     $(Get-ImageInfo (Join-Path $OutDir 'hud.png'))"
    if ($script:LastCaptureDiag) {
        Write-Host "capture     mode $($script:LastCaptureMode); $($script:LastCaptureDiag) (at capture time)"
    }
    if ($script:GameExitReason) { Write-Host "game        exited: $($script:GameExitReason)" }
}
Write-Host "artifacts   $OutDir"

$summary = New-Object System.Collections.Generic.List[string]
$summary.Add(("assertions  {0} passed, {1} failed" -f $passed, $failed))
foreach ($check in $script:Checks) {
    $tag = if ($check.Pass) { 'PASS' } else { 'FAIL' }
    $summary.Add(("  [{0}] {1}{2}" -f $tag, $check.Name, $(if ($check.Detail) { " - $($check.Detail)" } else { '' })))
}
if (-not $Headless) {
    $summary.Add("baseline.png $(Get-ImageInfo (Join-Path $OutDir 'baseline.png'))")
    $summary.Add("menu.png    $(Get-ImageInfo (Join-Path $OutDir 'menu.png'))")
    $summary.Add("hud.png     $(Get-ImageInfo (Join-Path $OutDir 'hud.png'))")
    if ($script:LastCaptureDiag) {
        $summary.Add("capture     mode $($script:LastCaptureMode); $($script:LastCaptureDiag) (at capture time)")
    }
    if ($script:GameExitReason) { $summary.Add("game        exited: $($script:GameExitReason)") }
}
[System.IO.File]::WriteAllText((Join-Path $OutDir 'summary.txt'), (($summary -join "`r`n") + "`r`n"))

if ($failed -gt 0) { exit 1 }
exit 0
