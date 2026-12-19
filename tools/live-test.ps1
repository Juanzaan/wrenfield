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
      (b) hud.png has helper-palette pixels in the top-left 300x120 (accent #4E96FF or
          the panel dark tone #101216, tolerance 40, more than 200 px),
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

.PARAMETER Headless
    Skip the window/screenshot half: launch, wait for the world, assert logs only.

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
    [switch]$SelfTestKillGuard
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

$WindowTitlePart = 'Minecraft 1.8.9'
$WindowClassPart = 'LWJGL'
$VkRShift = 0xA1
$VkEscape = 0x1B

# Assertion tuning (see README: never weaken (d) or the marker asserts; b/c are
# calibrated against real captures).
$HudRegionWidth = 300
$HudRegionHeight = 120
$HudCoverageMin = 200
$HudAccentMin = 80
$AccentTolerance = 30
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

    [DllImport("user32.dll")] public static extern bool SetProcessDPIAware();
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
    [DllImport("user32.dll")] public static extern void keybd_event(byte bVk, byte bScan, uint dwFlags, UIntPtr dwExtraInfo);
    [DllImport("user32.dll")] public static extern uint MapVirtualKey(uint uCode, uint uMapType);
    [DllImport("user32.dll")] public static extern bool BringWindowToTop(IntPtr hWnd);
    [DllImport("user32.dll")] public static extern bool SetWindowPos(IntPtr hWnd, IntPtr hWndInsertAfter, int x, int y, int cx, int cy, uint flags);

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

    public static bool ForceForeground(IntPtr hWnd) {
        if (hWnd == IntPtr.Zero) return false;
        if (IsIconic(hWnd)) ShowWindow(hWnd, 9);   // SW_RESTORE
        ShowWindow(hWnd, 5);                        // SW_SHOW
        BringWindowToTop(hWnd);
        SetWindowPos(hWnd, IntPtr.Zero, 0, 0, 0, 0, 0x0040 | 0x0001 | 0x0002); // SWP_SHOWWINDOW, NOSIZE, NOMOVE
        // Tapping ALT makes the shell treat this as user input, which releases the
        // foreground lock that keeps a background console from stealing focus.
        keybd_event(0x12, 0, 0, UIntPtr.Zero);
        bool ok = SetForegroundWindow(hWnd);
        keybd_event(0x12, 0, 2, UIntPtr.Zero);
        if (!ok) {
            uint fgPid;
            uint fgThread = GetWindowThreadProcessId(GetForegroundWindow(), out fgPid);
            uint thisThread = GetCurrentThreadId();
            if (fgThread != 0 && fgThread != thisThread) {
                AttachThreadInput(thisThread, fgThread, true);
                ok = SetForegroundWindow(hWnd);
                BringWindowToTop(hWnd);
                SetFocus(hWnd);
                AttachThreadInput(thisThread, fgThread, false);
            } else {
                SetFocus(hWnd);
            }
        } else {
            SetFocus(hWnd);
        }
        return ok;
    }

    public static void PressKey(byte vk, int holdMs) {
        // The scan code comes from the vk, not from the caller: LWJGL's keyboard
        // state is indexed by the message's scan code, and a zero scan makes
        // keybd_event input invisible to Keyboard.isKeyDown even though the
        // window message reaches the game (ESC via vanilla still works).
        byte scan = (byte)MapVirtualKey(vk, 0);
        keybd_event(vk, scan, 0, UIntPtr.Zero);       // key down
        System.Threading.Thread.Sleep(holdMs);
        keybd_event(vk, scan, 2, UIntPtr.Zero);       // KEYEVENTF_KEYUP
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
[void][OjbsNative]::SetProcessDPIAware()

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

function New-LaunchArgs {
    param([string]$Options)
    $parts = @('launch', '--account', 'lunar', '--agent', (Format-Arg $AgentDll), '--agent-options', (Format-Arg $Options))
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

# The handle found at world load is not identity: the game recreates its window
# on a display-mode change and can hide or minimise it, so it is re-resolved
# right before every capture. Order: the old handle while it is still a window,
# a fresh enum by process id + title/class, a title/class enum without the pid
# filter, then the process MainWindowHandle.
function Resolve-GameHwnd {
    param([IntPtr]$Hwnd = [IntPtr]::Zero, [int]$TimeoutSec = 10)
    $Hwnd = As-Hwnd $Hwnd
    $deadline = (Get-Date).AddSeconds($TimeoutSec)
    $candidate = [IntPtr]::Zero
    $lastReason = ''
    while ((Get-Date) -lt $deadline) {
        if ($Hwnd -ne [IntPtr]::Zero -and [OjbsNative]::IsWindow($Hwnd)) {
            $candidate = $Hwnd
            $lastReason = 'stored hwnd still valid'
            break
        }
        $lastReason = 'stored hwnd is not a window'
        $found = As-Hwnd ([OjbsNative]::FindGameWindow($WindowTitlePart, $WindowClassPart, $script:GamePid))
        if ($found -ne [IntPtr]::Zero) {
            $candidate = $found
            $lastReason = 'enum match by title/class/pid'
            break
        }
        $found = As-Hwnd ([OjbsNative]::FindGameWindow($WindowTitlePart, $WindowClassPart, 0))
        if ($found -ne [IntPtr]::Zero) {
            $candidate = $found
            $lastReason = 'enum match by title/class (pid filter dropped)'
            break
        }
        $lastReason = 'no window matches title/class'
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
            $candidate = $main
            $lastReason = 'process MainWindowHandle'
            break
        }
        $lastReason = "$lastReason and no MainWindowHandle"
        if ($script:GameProcess -and $script:GameProcess.HasExited) { break }
        Start-Sleep -Milliseconds 300
    }
    if ($candidate -eq [IntPtr]::Zero) {
        Write-Host "window      unresolved after ${TimeoutSec}s ($lastReason)"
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
        return [IntPtr]::Zero
    }
    if ($candidate -ne $Hwnd) {
        Write-Host ("window      re-resolved hwnd 0x{0:X} (was 0x{1:X}; {2})" -f $candidate.ToInt64(), $Hwnd.ToInt64(), $lastReason)
    }
    # A hidden or minimised window has no drawable client area; bring it back.
    if ([OjbsNative]::IsIconic($candidate)) {
        [void][OjbsNative]::ShowWindow($candidate, 9)   # SW_RESTORE
        Start-Sleep -Milliseconds 300
    }
    if (-not [OjbsNative]::IsWindowVisible($candidate)) {
        [void][OjbsNative]::ShowWindow($candidate, 5)   # SW_SHOW
        Start-Sleep -Milliseconds 300
    }
    return $candidate
}

function New-PrintWindowBitmap {
    param($Hwnd)
    $Hwnd = As-Hwnd $Hwnd
    $wr = New-Object OjbsRect
    if (-not [OjbsNative]::GetWindowRect($Hwnd, [ref]$wr)) { throw 'GetWindowRect failed for PrintWindow fallback' }
    $width = $wr.Right - $wr.Left
    $height = $wr.Bottom - $wr.Top
    if ($width -le 0 -or $height -le 0) { throw 'game window rect is empty for PrintWindow fallback' }
    $bitmap = New-Object System.Drawing.Bitmap $width, $height
    try {
        $graphics = [System.Drawing.Graphics]::FromImage($bitmap)
        try {
            $hdc = $graphics.GetHdc()
            try {
                # flags 2 = PW_RENDERFULLCONTENT: renders DWM-composited windows,
                # including ones that CopyFromScreen cannot see.
                $ok = [OjbsNative]::PrintWindow($Hwnd, $hdc, 2)
            } finally {
                $graphics.ReleaseHdc($hdc)
            }
        } finally {
            $graphics.Dispose()
        }
        if (-not $ok) { throw 'PrintWindow returned false' }
    } catch {
        $bitmap.Dispose()
        throw
    }
    $script:LastCaptureMode = 'PrintWindow'
    # PrintWindow renders the whole window (border and title bar included); the
    # palette and menu checks assume the client area, so crop it back out when the
    # offsets line up.
    try {
        $client = Get-ClientScreenRect $Hwnd
        $offsetX = $client.X - $wr.Left
        $offsetY = $client.Y - $wr.Top
        if ($offsetX -ge 0 -and $offsetY -ge 0 -and
            $offsetX + $client.Width -le $bitmap.Width -and
            $offsetY + $client.Height -le $bitmap.Height -and
            $client.Width -gt 0 -and $client.Height -gt 0) {
            $cropRect = New-Object System.Drawing.Rectangle $offsetX, $offsetY, $client.Width, $client.Height
            $cropped = $bitmap.Clone($cropRect, $bitmap.PixelFormat)
            $bitmap.Dispose()
            return $cropped
        }
        Write-Host ("capture     PrintWindow kept the full window bitmap; client offset {0},{1} size {2}x{3} does not fit {4}x{5}" -f $offsetX, $offsetY, $client.Width, $client.Height, $bitmap.Width, $bitmap.Height)
    } catch {
        Write-Host "capture     PrintWindow kept the full window bitmap; client rect unavailable ($_)"
    }
    return $bitmap
}

function New-WindowBitmap {
    param($Hwnd)
    $Hwnd = As-Hwnd $Hwnd
    $resolved = Resolve-GameHwnd -Hwnd $Hwnd -TimeoutSec 15
    if ($resolved -eq [IntPtr]::Zero) { throw 'game window not resolvable (not a window, no enum match, no MainWindowHandle)' }
    $script:LastCaptureHwnd = $resolved
    $script:LastCaptureMode = 'CopyFromScreen'
    try {
        $rect = Get-ClientScreenRect $resolved
        if ($rect.Width -le 0 -or $rect.Height -le 0) { throw 'game window client rect is empty' }
        $bitmap = New-Object System.Drawing.Bitmap $rect.Width, $rect.Height
        try {
            $graphics = [System.Drawing.Graphics]::FromImage($bitmap)
            try {
                $size = New-Object System.Drawing.Size $rect.Width, $rect.Height
                $graphics.CopyFromScreen($rect.X, $rect.Y, 0, 0, $size)
            } finally {
                $graphics.Dispose()
            }
        } catch {
            $bitmap.Dispose()
            throw
        }
        return $bitmap
    } catch {
        Write-Host "capture     CopyFromScreen path failed ($_); capturing with PrintWindow(hwnd, hdc, 2) at the window rect"
        return New-PrintWindowBitmap $resolved
    }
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

# --- plan --------------------------------------------------------------------
$ResolvedOptions = Build-AgentOptions $AgentOptions
$LaunchArgs = New-LaunchArgs $ResolvedOptions
$NewestSource = Get-NewestSourceTime
$NeedsBuild = (-not (Test-Path -LiteralPath $AgentDll)) -or
    ($NewestSource -ne [datetime]::MinValue -and (Get-Item -LiteralPath $AgentDll).LastWriteTime -lt $NewestSource)

Write-Host 'live-test: ojbs agent + helper in-game rig'
Write-Host "repo        $RepoRoot"
Write-Host "launcher    $LaunchExe"
Write-Host "agent dll   $AgentDll"
Write-Host "java        $JavaExe"
Write-Host "latest.log  $LatestLog"
Write-Host "out dir     $OutDir"
Write-Host "server      $(if ($Server) { $Server } else { 'singleplayer (waits for an integrated server)' })"
Write-Host "timeout     ${TimeoutSec}s"
Write-Host "headless    $([bool]$Headless)"
Write-Host "no-refresh  $([bool]$NoRefresh)"
Write-Host "build       $(if ($NeedsBuild) { 'stale: cargo build -p ojbs-agent --offline' } else { 'fresh' })"
Write-Host "command     $LaunchExe $LaunchArgs"
Write-Host ("asserts     markers (3), world, {0}no onFrame failure, {1}" -f $(if ($Headless) { '' } else { 'HUD palette, menu diff, ' }), $(if ($Headless) { 'headless: no screenshots' } else { 'screenshots' }))

if ($DryRun) {
    Write-Host 'dry-run: nothing built, nothing launched.'
    exit 0
}

if (-not (Test-Path -LiteralPath $LaunchExe)) {
    throw "missing $LaunchExe - build it first: cargo build -p ojbs-launch --offline"
}
if (-not (Test-Path -LiteralPath $JavaExe)) {
    throw "missing bundled Java 8 at $JavaExe"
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

    if ($hwnd -ne [IntPtr]::Zero) {
        # The handle from world load may be stale by now (window recreated on a
        # display-mode change, hidden or minimised); re-resolve before touching it.
        $hwnd = Resolve-GameHwnd -Hwnd $hwnd -TimeoutSec 15
        $focused = $false
        if ($hwnd -ne [IntPtr]::Zero) {
            for ($i = 0; $i -lt 6 -and -not $focused; $i++) {
                [void][OjbsNative]::ForceForeground($hwnd)
                Start-Sleep -Milliseconds 400
                $focused = ([OjbsNative]::GetForegroundWindow() -eq $hwnd)
            }
        }
        $focusText = if ($focused) { 'game window is foreground' } else { 'could not confirm foreground; sending keys anyway' }
        Write-Host "focus       $focusText"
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
    $menuPixels = $null
    $baselinePixels = $null
    if (-not $Headless -and $hwnd -ne [IntPtr]::Zero) {
        $diag = Get-WindowDiagnostics $hwnd
        $script:LastCaptureDiag = Format-WindowDiagnostics $diag
        Write-Host "window      $($script:LastCaptureDiag)"
        $menuPath = Join-Path $OutDir 'menu.png'
        $hudPath = Join-Path $OutDir 'hud.png'
        $baselinePath = Join-Path $OutDir 'baseline.png'
        $baselineBitmap = $null
        $baselineMean = 0.0
        try {
            # Baseline first: the menu backdrop can then be told apart from ordinary
            # world motion between two captures.
            $baselineBitmap = New-WindowBitmap $hwnd
            $baselineBitmap.Save($baselinePath, [System.Drawing.Imaging.ImageFormat]::Png)
            Write-Host ("capture     baseline.png ({0}; mode {1} hwnd 0x{2:X})" -f (Get-ImageInfo $baselinePath), $script:LastCaptureMode, $script:LastCaptureHwnd.ToInt64())
            $baselinePixels = Get-BitmapPixels $baselineBitmap
            $baselineMean = [OjbsPixel]::MeanLuma($baselinePixels.Bytes, $baselinePixels.Stride, $baselinePixels.Width, $baselinePixels.Height, $MenuCenterMargin)

            # A centre diff alone cannot tell a menu from the world moving: the
            # camera animates between any two captures. Measure the no-input
            # motion over the same interval first, and require the menu capture to
            # clear it by a margin before calling the menu open.
            $menuThreshold = $MenuDiffMin
            $motionBitmap = $null
            try {
                Start-Sleep -Milliseconds 1200
                $motionBitmap = New-WindowBitmap $hwnd
                $motionPixels = Get-BitmapPixels $motionBitmap
                if ($motionPixels.Width -eq $baselinePixels.Width -and $motionPixels.Height -eq $baselinePixels.Height) {
                    $motionFrac = [OjbsPixel]::DiffFraction($motionPixels.Bytes, $baselinePixels.Bytes, $motionPixels.Stride, $motionPixels.Width, $motionPixels.Height, $MenuCenterMargin, $MenuChannelTolerance)
                    $menuThreshold = [Math]::Max($MenuDiffMin, $motionFrac * 2)
                    Write-Host ("capture     motion probe (no input, 1.2 s): centre diff vs baseline {0:P1}; menu threshold {1:P1}" -f $motionFrac, $menuThreshold)
                } else {
                    Write-Host 'capture     motion probe dimensions differ from baseline; menu threshold stays 5.0 %'
                }
            } catch {
                Write-Host "capture     motion probe failed ($_); menu threshold stays 5.0 %"
            } finally {
                if ($motionBitmap) { $motionBitmap.Dispose() }
            }

            # RSHIFT opens the helper menu. The key is held for several frames
            # (160 ms, 300 ms on the retry) so a keydown between two game polls is
            # not lost, and the whole press is retried once when the screen did not
            # change at all.
            for ($attempt = 1; $attempt -le 2; $attempt++) {
                $holdMs = if ($attempt -eq 1) { 160 } else { 300 }
                [OjbsNative]::PressKey([byte]$VkRShift, $holdMs)
                Start-Sleep -Milliseconds 1200
                if ($menuBitmap) { $menuBitmap.Dispose(); $menuBitmap = $null }
                $menuBitmap = New-WindowBitmap $hwnd
                $menuBitmap.Save($menuPath, [System.Drawing.Imaging.ImageFormat]::Png)
                $menuPixels = Get-BitmapPixels $menuBitmap
                $menuMean = [OjbsPixel]::MeanLuma($menuPixels.Bytes, $menuPixels.Stride, $menuPixels.Width, $menuPixels.Height, $MenuCenterMargin)
                $frac = 0.0
                if ($menuPixels.Width -eq $baselinePixels.Width -and $menuPixels.Height -eq $baselinePixels.Height) {
                    $frac = [OjbsPixel]::DiffFraction($menuPixels.Bytes, $baselinePixels.Bytes, $menuPixels.Stride, $menuPixels.Width, $menuPixels.Height, $MenuCenterMargin, $MenuChannelTolerance)
                }
                # The menu draws a panel and a backdrop over the world, so the centre
                # changes far more than camera motion can explain. Brightness is not
                # part of the test: the observed menu is brighter than the world.
                Write-Host ("capture     menu.png attempt {0} hold {1} ms ({2}; mode {3}; centre diff vs baseline {4:P1} (threshold {5:P1}), mean {6:N1} vs baseline {7:N1})" -f $attempt, $holdMs, (Get-ImageInfo $menuPath), $script:LastCaptureMode, $frac, $menuThreshold, $menuMean, $baselineMean)
                if ($frac -gt $menuThreshold) { $menuOpen = $true; break }
                if ($attempt -lt 2) { Write-Host 'capture     RSHIFT changed nothing; retrying with a longer hold' }
            }
        } catch {
            Write-Warning "menu capture failed: $_"
        } finally {
            if ($baselineBitmap) { $baselineBitmap.Dispose() }
        }

        # ESC only when the menu is actually open: with no screen open, ESC opens
        # the pause menu and hud.png would no longer be the HUD.
        if ($menuOpen) {
            [OjbsNative]::PressKey([byte]$VkEscape, 160)
            Start-Sleep -Milliseconds 1200
        } else {
            Write-Host 'capture     menu did not open after RSHIFT (held >= 150 ms, retried once); known input-delivery limit, not a menu bug'
        }

        try {
            # Capture the HUD. The ESC that closes the helper menu can also reach
            # the game and open the pause screen (one keystroke, two handlers), so a
            # frame that is still a dark screen gets another ESC and another capture,
            # bounded. A HUD frame is the one that looks like the baseline again.
            for ($hudTry = 1; $hudTry -le 3; $hudTry++) {
                if ($hudBitmap) { $hudBitmap.Dispose() }
                $hudBitmap = New-WindowBitmap $hwnd
                $hudBitmap.Save($hudPath, [System.Drawing.Imaging.ImageFormat]::Png)
                $probePixels = Get-BitmapPixels $hudBitmap
                $hudMean = [OjbsPixel]::MeanLuma($probePixels.Bytes, $probePixels.Stride, $probePixels.Width, $probePixels.Height, $MenuCenterMargin)
                $hudVsMenu = 0.0
                if ($menuPixels -and $probePixels.Width -eq $menuPixels.Width -and $probePixels.Height -eq $menuPixels.Height) {
                    $hudVsMenu = [OjbsPixel]::DiffFraction($probePixels.Bytes, $menuPixels.Bytes, $probePixels.Stride, $probePixels.Width, $probePixels.Height, $MenuCenterMargin, $MenuChannelTolerance)
                }
                $hudVsBaseline = 0.0
                if ($baselinePixels -and $probePixels.Width -eq $baselinePixels.Width -and $probePixels.Height -eq $baselinePixels.Height) {
                    $hudVsBaseline = [OjbsPixel]::DiffFraction($probePixels.Bytes, $baselinePixels.Bytes, $probePixels.Stride, $probePixels.Width, $probePixels.Height, $MenuCenterMargin, $MenuChannelTolerance)
                }
                # A screen backdrop is far darker than the world; the HUD over the
                # world is not. This decides only whether to send one more ESC.
                $stillScreen = ($baselineMean -gt 0) -and ($hudMean -lt ($baselineMean * 0.75))
                Write-Host ("capture     hud.png try {0} ({1}; mode {2}; mean {3:N1}; centre diff vs menu {4:P1}, vs baseline {5:P1})" -f $hudTry, (Get-ImageInfo $hudPath), $script:LastCaptureMode, $hudMean, $hudVsMenu, $hudVsBaseline)
                if (-not $menuOpen -or -not $stillScreen -or $hudTry -eq 3) { break }
                Write-Host 'capture     frame still looks like a screen; pressing ESC again'
                [OjbsNative]::PressKey([byte]$VkEscape, 160)
                Start-Sleep -Milliseconds 1000
            }
            $captured = $true
        } catch {
            Write-Warning "hud capture failed: $_"
        }

        # --- assertion (b): HUD palette coverage in the top-left region -------------
        # Two counts: the opaque accent (#4E96FF) must appear on its own (a strict
        # signal), and the accent+panel family at the documented tolerance must cover
        # the region (the broad signal). A dark forest backdrop can satisfy the broad
        # one alone, so both are required.
        if ($captured -and $hudBitmap) {
            $hudPixels = Get-BitmapPixels $hudBitmap
            $accentPixels = [OjbsPixel]::CountPalette($hudPixels.Bytes, $hudPixels.Stride, 0, 0, $HudRegionWidth, $HudRegionHeight,
                $AccentR, $AccentG, $AccentB, $AccentR, $AccentG, $AccentB, $AccentTolerance)
            $familyPixels = [OjbsPixel]::CountPalette($hudPixels.Bytes, $hudPixels.Stride, 0, 0, $HudRegionWidth, $HudRegionHeight,
                $AccentR, $AccentG, $AccentB, $PanelR, $PanelG, $PanelB, $PaletteTolerance)
            Add-Check -Name 'hud palette pixels' -Pass ($accentPixels -ge $HudAccentMin -and $familyPixels -gt $HudCoverageMin) `
                -Detail ("accent {0} px (need >= {1}), family {2} px (need > {3}) in {4}x{5}; accent #4E96FF tol {6}, panel #101216 tol {7}" -f $accentPixels, $HudAccentMin, $familyPixels, $HudCoverageMin, $HudRegionWidth, $HudRegionHeight, $AccentTolerance, $PaletteTolerance)
        } else {
            Add-Check -Name 'hud palette pixels' -Pass $false -Detail 'hud.png not captured'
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
                    -Detail ("menu detected: {0}; {1:P1} of centre-60% pixels differ menu vs hud (need > {2:P0}); baseline vs hud {3:P1}" -f $menuOpen, $menuVsHud, $MenuDiffMin, $baselineVsHud)
            } else {
                Add-Check -Name 'menu opened (centre diff)' -Pass $false -Detail 'menu.png and hud.png dimensions differ'
            }
        } else {
            $why = if (-not $menuOpen) { 'menu not detected open (RSHIFT input not delivered; known input-delivery limit)' } else { 'screenshots not captured' }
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
