<#
.SYNOPSIS
    Live Genesis rig: run Lunar Client's own Genesis runtime with the ojbs agent
    attached, wait for the game window, capture it, and stop only what it started.

.DESCRIPTION
    The most literal route to the real Lunar HUD: instead of hosting Lunar's
    classes inside our 1.8.9 client, this runs Lunar's own boot pipeline
    (com.moonsworth.lunar.genesis.Genesis, see research/137 section 3.2) from the
    installed ~/.lunarclient artifacts, with our JVMTI agent attached as a
    -agentpath option. Lunar's real mixins patch the game; our agent hooks the
    frame and HUD on top.

    Steps:
      1. rebuilds target\debug\ojbs-launch.exe (and ojbs_agent.dll unless
         -NoAgent) when they are older than their sources
         (cargo build -p ojbs-launch [-p ojbs-agent] --offline),
      2. launches `ojbs-launch genesis --agent <dll> --agent-options <opts>
         --java <javaw> [--server <host>]` in the background, capturing
         stdout/stderr to log files,
      3. waits for the LWJGL game window of the Genesis javaw child
         (identity-checked: hwnd + pid + image path + creation time),
      4. captures the window every few seconds with the proven PrintWindow
         ladder until the timeout, saving capture-NN.png + final.png,
      5. stops ONLY the processes it started (identity-checked
         Stop-VerifiedProcess) unless -KeepOpen.

    Artifacts in -OutDir: capture-NN.png, final.png, game-out.log, game-err.log,
    summary.txt (plus the fresh Lunar ichor-boot.log copied in when present).

.PARAMETER Server
    host[:port] quickplay target handed to Genesis as --server. Empty (default)
    starts at the Lunar main menu.

.PARAMETER TimeoutSec
    Overall budget for window wait + captures. Default 240.

.PARAMETER KeepOpen
    Leave the game and launcher running when the script ends (skips cleanup).

.PARAMETER NoAgent
    Launch Genesis without the ojbs agent (-agentpath omitted).

.PARAMETER KeepAccounts
    Launch against the real ~/.lunarclient accounts.json instead of swapping the
    offline entry in. Passes --keep-accounts plus a non-offline sentinel access
    token: --keep-accounts alone only keeps the swapped entry after exit, while
    a non-"0" token makes Genesis skip the swap entirely.

.PARAMETER AgentOptions
    Value for --agent-options. Default "hooks=frame|hud".

.PARAMETER OutDir
    Artifact directory. Default %TEMP%\ojbs-genesis-live.

.PARAMETER Java
    javaw.exe (or JRE home) passed to Genesis as --java. Empty (default) picks
    Lunar's own zulu17 JRE under ~/.lunarclient/jre.

.PARAMETER DryRun
    Print the genesis argv and the launcher's own resolved JVM argv
    (ojbs-launch genesis --dry-run), build nothing, launch nothing.

.EXAMPLE
    powershell -NoProfile -ExecutionPolicy Bypass -File tools\genesis-live.ps1 -DryRun

.EXAMPLE
    powershell -NoProfile -ExecutionPolicy Bypass -File tools\genesis-live.ps1 -TimeoutSec 240

.EXAMPLE
    powershell -NoProfile -ExecutionPolicy Bypass -File tools\genesis-live.ps1 -Server astralmc.cc -NoAgent
#>
[CmdletBinding()]
param(
    [string]$Server = '',
    [int]$TimeoutSec = 240,
    [switch]$KeepOpen,
    [switch]$NoAgent,
    [switch]$KeepAccounts,
    [string]$AgentOptions = 'hooks=frame|hud',
    [string]$OutDir = (Join-Path $env:TEMP 'ojbs-genesis-live'),
    [switch]$DryRun,
    [string]$Java = ''
)

$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest

# --- paths -------------------------------------------------------------------
$RepoRoot = Split-Path -Parent $PSScriptRoot
$LaunchExe = Join-Path $RepoRoot 'target\debug\ojbs-launch.exe'
$AgentDll = Join-Path $RepoRoot 'target\debug\ojbs_agent.dll'
$CargoExe = Join-Path $env:USERPROFILE '.cargo\bin\cargo.exe'
if (-not (Test-Path -LiteralPath $CargoExe)) { $CargoExe = 'cargo' }
$LunarDir = Join-Path $env:USERPROFILE '.lunarclient'
$IchorLog = Join-Path $LunarDir 'profiles\1.8\logs\ichor-boot.log'

$WindowClassPart = 'LWJGL'
$WindowTitlePart = ''

$script:StartTime = Get-Date
$script:Deadline = $script:StartTime
$script:OutLog = Join-Path $OutDir 'game-out.log'
$script:ErrLog = Join-Path $OutDir 'game-err.log'
$script:WgcHelperPath = Join-Path $PSScriptRoot 'wgc-capture.exe'
$script:LastCaptureMode = ''
$script:LastCaptureHwnd = [IntPtr]::Zero
$script:WindowTarget = $null
$script:GameProcess = $null
$script:GamePid = 0
$script:GameJavaProcess = $null
$script:GameJavaStartTime = [datetime]::MinValue
$script:GameJavaPath = ''
$script:LauncherStartTime = [datetime]::MinValue
$script:LauncherPath = ''
$script:CaptureCount = 0
$script:ContentCaptures = New-Object System.Collections.Generic.List[string]
$script:CrashLine = ''
# Set when the rig itself stops the game at the end: the resulting "exit code
# 0xffffffff" in the log is our kill, not a crash, and is reported as such.
$script:StoppedByRig = $false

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
    [DllImport("user32.dll")] public static extern IntPtr GetDC(IntPtr hWnd);
    [DllImport("user32.dll")] public static extern int ReleaseDC(IntPtr hWnd, IntPtr hDC);
    [DllImport("gdi32.dll")] public static extern bool BitBlt(IntPtr hdcDest, int xDest, int yDest, int w, int h, IntPtr hdcSrc, int xSrc, int ySrc, uint rop);
    [DllImport("user32.dll")] public static extern bool BringWindowToTop(IntPtr hWnd);

    public const uint SRCCOPY_CAPTUREBLT = 0x00CC0020u | 0x40000000u;

    public static IntPtr FindGameWindow(string titlePart, string classPart, int processId) {
        IntPtr found = IntPtr.Zero;
        EnumWindows(delegate(IntPtr hWnd, IntPtr lParam) {
            StringBuilder title = new StringBuilder(256);
            GetWindowText(hWnd, title, title.Capacity);
            if (titlePart.Length > 0 && title.ToString().IndexOf(titlePart, StringComparison.OrdinalIgnoreCase) < 0) return true;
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

    public static string WindowTitle(IntPtr hWnd) {
        StringBuilder title = new StringBuilder(512);
        GetWindowText(hWnd, title, title.Capacity);
        return title.ToString();
    }

    public static string WindowClass(IntPtr hWnd) {
        StringBuilder cls = new StringBuilder(256);
        GetClassName(hWnd, cls, cls.Capacity);
        return cls.ToString();
    }

    // Every top-level window of one process, titled or not, for the failure dump.
    public static string[] ListProcessWindows(int processId, int max) {
        System.Collections.Generic.List<string> rows = new System.Collections.Generic.List<string>();
        EnumWindows(delegate(IntPtr hWnd, IntPtr lParam) {
            uint pid;
            GetWindowThreadProcessId(hWnd, out pid);
            if ((int)pid != processId) return true;
            rows.Add(string.Format("0x{0:X}|visible {1}|iconic {2}|{3}|\"{4}\"",
                hWnd.ToInt64(), IsWindowVisible(hWnd), IsIconic(hWnd), WindowClass(hWnd), WindowTitle(hWnd)));
            return rows.Count < max;
        }, IntPtr.Zero);
        return rows.ToArray();
    }
}
'@

$PixelSource = @'
using System;

public static class OjbsPixel {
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
}
'@

if (-not ('OjbsNative' -as [type])) { Add-Type -TypeDefinition $NativeSource }
if (-not ('OjbsPixel' -as [type])) { Add-Type -TypeDefinition $PixelSource }
# PerMonitorV2 before any HWND is touched: coordinates are physical desktop pixels.
$script:DpiContext = [OjbsNative]::SetThreadDpiAwarenessContext([IntPtr](-4))
Write-Host ("dpi         thread context PerMonitorV2 (previous {0})" -f $script:DpiContext)

# --- small helpers -----------------------------------------------------------
function Format-Arg {
    param([string]$Value)
    if ($Value -match '[\s"]') { return '"' + $Value.Replace('"', '\"') + '"' }
    return $Value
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

function Get-CrashLine {
    $text = Get-OwnLogText
    $line = Find-MarkerLine $text '^\s*java\.(lang|util)\.[A-Za-z0-9_$]+(Error|Exception):'
    if ($line) { return $line }
    $line = Find-MarkerLine $text 'Description: '
    if ($line) { return $line }
    $line = Find-MarkerLine $text '(?i)\b(fatal|crash(ed)?)\b'
    if ($line) { return $line }
    $line = Find-MarkerLine $text '^\s*exit\s+exit code:'
    return $line
}

function Write-LogTail {
    param([string]$Label, [string]$Path, [int]$Lines = 25)
    if (-not (Test-Path -LiteralPath $Path)) { return }
    Write-Host "--- $Label (last $Lines lines) ---"
    Get-Content -LiteralPath $Path -Tail $Lines -ErrorAction SilentlyContinue | ForEach-Object { Write-Host "  $_" }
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

# --- java selection ----------------------------------------------------------
# The official launcher runs 1.8.9 on jre17; Lunar installs it under
# ~/.lunarclient/jre/<hash>/zulu17.../bin/javaw.exe (research/137 section 3.4).
function Find-GenesisJava {
    param([string]$Root, [string]$Explicit)
    if ($Explicit) {
        $candidate = $Explicit
        if (Test-Path -LiteralPath $candidate -PathType Container) {
            $candidate = Join-Path $candidate 'bin\javaw.exe'
        }
        if (-not (Test-Path -LiteralPath $candidate)) {
            throw "-Java path does not exist: $candidate"
        }
        return $candidate
    }
    $jreRoot = Join-Path $Root 'jre'
    if (Test-Path -LiteralPath $jreRoot) {
        $found = @(Get-ChildItem -LiteralPath $jreRoot -Recurse -File -Filter 'javaw.exe' -ErrorAction SilentlyContinue |
            Select-Object -ExpandProperty FullName)
        if ($found.Count -gt 0) {
            $ranked = $found | Sort-Object -Property @{ Expression = {
                if ($_ -match 'zulu17|jre17') { 0 } elseif ($_ -match 'zulu21|jre21') { 1 } else { 2 }
            } }, @{ Expression = { $_ } }
            return @($ranked)[0]
        }
    }
    throw "no javaw.exe under $jreRoot; pass -Java <javaw path>"
}

# --- window identity ---------------------------------------------------------
# A bare hwnd or pid is never identity: the window can be recreated and the pid
# recycled. The target tuple is (hwnd, pid, image path, creation time), captured
# once and revalidated before every capture.
function As-Hwnd {
    param($Value)
    if ($null -eq $Value) { return [IntPtr]::Zero }
    if ($Value -is [IntPtr]) { return $Value }
    return [IntPtr]$Value
}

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
}

function Resolve-WindowTarget {
    param($Target = $null, [int]$TimeoutSec = 15)
    $deadline = (Get-Date).AddSeconds($TimeoutSec)
    $lastReason = ''
    while ((Get-Date) -lt $deadline) {
        if (Test-WindowTarget $Target) {
            $script:WindowTarget = $Target
            return $Target
        }
        $hwnd = [IntPtr]::Zero
        $reason = 'stored target invalid or absent'
        $found = As-Hwnd ([OjbsNative]::FindGameWindow($WindowTitlePart, $WindowClassPart, $script:GamePid))
        if ($found -ne [IntPtr]::Zero) {
            $hwnd = $found
            $reason = 'enum match by class/pid'
        } elseif ($script:GameJavaProcess) {
            try {
                $script:GameJavaProcess.Refresh()
                $main = As-Hwnd $script:GameJavaProcess.MainWindowHandle
                if ($main -ne [IntPtr]::Zero -and [OjbsNative]::IsWindow($main)) {
                    $hwnd = $main
                    $reason = 'process MainWindowHandle'
                }
            } catch { }
        }
        if ($hwnd -eq [IntPtr]::Zero) {
            $lastReason = 'no LWJGL window and no MainWindowHandle'
            if (-not (Test-GameProcessAlive)) { break }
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
    Write-Host "window      unresolved after ${TimeoutSec}s ($lastReason)"
    Format-UnresolvedWindow
    return $null
}

function Wait-ForWindow {
    param([int]$TimeoutSec)
    $deadline = (Get-Date).AddSeconds($TimeoutSec)
    while ((Get-Date) -lt $deadline) {
        if (-not (Test-GameProcessAlive) -and (-not $script:GameProcess -or $script:GameProcess.HasExited)) { return [IntPtr]::Zero }
        $hwnd = As-Hwnd ([OjbsNative]::FindGameWindow($WindowTitlePart, $WindowClassPart, $script:GamePid))
        if ($hwnd -ne [IntPtr]::Zero) {
            Write-Host ("window      found hwnd 0x{0:X} for javaw pid {1}" -f $hwnd.ToInt64(), $script:GamePid)
            return $hwnd
        }
        Start-Sleep -Milliseconds 500
    }
    return [IntPtr]::Zero
}

# --- process identity --------------------------------------------------------
function Test-GameProcessAlive {
    if ($script:GameJavaProcess) {
        try {
            $script:GameJavaProcess.Refresh()
            return (-not $script:GameJavaProcess.HasExited)
        } catch { }
    }
    return $false
}

# Record the Genesis javaw child while the launcher is alive: the Process OBJECT
# and its start time are kept, the pid alone is never identity.
function Record-LauncherJavaChild {
    param([int]$LauncherPid)
    if ($LauncherPid -le 0) { return $false }
    $children = Get-CimInstance Win32_Process -Filter "ParentProcessId = $LauncherPid" -ErrorAction SilentlyContinue
    foreach ($child in $children) {
        if ($child.Name -ne 'javaw.exe' -and $child.Name -ne 'java.exe') { continue }
        $proc = Get-Process -Id $child.ProcessId -ErrorAction SilentlyContinue
        if (-not $proc) { continue }
        $parent = (Get-CimInstance Win32_Process -Filter "ProcessId = $($child.ProcessId)" -ErrorAction SilentlyContinue).ParentProcessId
        if ($parent -ne $LauncherPid) { continue }
        $script:GamePid = [int]$child.ProcessId
        $script:GameJavaProcess = $proc
        $script:GameJavaStartTime = $proc.StartTime
        try { $script:GameJavaPath = $proc.MainModule.FileName } catch { $script:GameJavaPath = '' }
        return $true
    }
    return $false
}

function Stop-VerifiedProcess {
    <#
    Kill a process object only when it is provably still the process captured at
    launch. Pids get recycled on Windows, so an id alone is never identity: the
    caller passes the start time (and optionally the image path) recorded while
    the process was alive. Returns killed | already-exited | refused | absent.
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
            if (-not [string]::Equals($actualPath, $ExpectedPath, [System.StringComparison]::OrdinalIgnoreCase)) {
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
    # javaw first: when the game dies the launcher's wait() returns and its
    # AccountsSwap Drop restores accounts.json before it exits on its own.
    $result = Stop-VerifiedProcess -Process $script:GameJavaProcess -ExpectedStartTime $script:GameJavaStartTime -ExpectedPath $script:GameJavaPath -Label 'javaw'
    if ($result -eq 'killed') {
        $script:StoppedByRig = $true
        Write-Host "cleanup     killed javaw pid $($script:GameJavaProcess.Id)"
    } elseif ($result -ne 'absent') {
        Write-Host "cleanup     javaw: $result"
    }
    try {
        if ($script:GameJavaProcess -and $script:GameJavaProcess.HasExited) { $script:JavaExitCode = $script:GameJavaProcess.ExitCode }
    } catch { }
    if ($LauncherProcess) {
        $exited = $false
        for ($i = 0; $i -lt 40; $i++) {
            try { if ($LauncherProcess.HasExited) { $exited = $true; break } } catch { $exited = $true; break }
            Start-Sleep -Milliseconds 250
        }
        if ($exited) {
            Write-Host 'cleanup     ojbs-launch exited after the game (accounts swap restored)'
        } else {
            $result = Stop-VerifiedProcess -Process $LauncherProcess -ExpectedStartTime $script:LauncherStartTime -ExpectedPath $script:LauncherPath -Label 'ojbs-launch'
            if ($result -eq 'killed') {
                $script:StoppedByRig = $true
                Write-Host "cleanup     killed ojbs-launch pid $($LauncherProcess.Id)"
            }
        }
    }
}

# --- focus -------------------------------------------------------------------
function Invoke-FocusAcquire {
    param($Target, [int]$TimeoutSec = 8)
    $Target = Resolve-WindowTarget -Target $Target -TimeoutSec $TimeoutSec
    if (-not $Target) { return 'no-window' }
    $hwnd = As-Hwnd $Target.Hwnd
    [void][OjbsNative]::SetForegroundWindow($hwnd)
    Start-Sleep -Milliseconds 150
    if ([OjbsNative]::GetForegroundWindow() -eq $hwnd) { return 'SetForegroundWindow' }

    $foreground = [OjbsNative]::GetForegroundWindow()
    $foregroundPid = 0
    $foregroundThread = [OjbsNative]::GetWindowThreadProcessId($foreground, [ref]$foregroundPid)
    $thisThread = [OjbsNative]::GetCurrentThreadId()
    $attached = $false
    try {
        if ($foregroundThread -ne 0 -and $foregroundThread -ne $thisThread) {
            $attached = [OjbsNative]::AttachThreadInput($thisThread, $foregroundThread, $true)
        }
        for ($i = 0; $i -lt 5; $i++) {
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

# One entry point: revalidate identity, then walk the ladder until a rung validates.
function Get-CaptureBitmap {
    param($Target)
    $Target = Resolve-WindowTarget -Target $Target -TimeoutSec 15
    if (-not $Target) { throw 'game window target is gone (identity invalid, no enum match, no MainWindowHandle)' }
    $hwnd = As-Hwnd $Target.Hwnd
    $script:LastCaptureHwnd = $hwnd
    $geometry = Get-ClientScreenRect $hwnd
    if ($geometry.Width -le 0 -or $geometry.Height -le 0) {
        # A window mid-recreate (server join, fullscreen toggle, a Lunar screen
        # transition) reports an empty client rect for a moment; restore/show
        # and re-read once before giving up.
        Write-Host 'capture     client rect empty; restoring the window and re-reading'
        [void][OjbsNative]::ShowWindow($hwnd, 9)   # SW_RESTORE
        Start-Sleep -Milliseconds 400
        $geometry = Get-ClientScreenRect $hwnd
    }
    if ($geometry.Width -le 0 -or $geometry.Height -le 0) { throw 'game window client rect is empty' }

    # Rung 1: PrintWindow, PW_RENDERFULLCONTENT first, client-only variant second.
    foreach ($flags in @([uint32]2, [uint32]3)) {
        try {
            $bitmap = New-PrintWindowBitmap $hwnd $geometry $flags
            if (Test-BitmapContent $bitmap) {
                $script:LastCaptureMode = "printwindow(0x$($flags.ToString('X')))"
                return $bitmap
            }
            Write-Host ("capture     rung 1 PrintWindow flags 0x{0}: rejected, uniform or black bitmap" -f $flags.ToString('X'))
            $bitmap.Dispose()
        } catch {
            Write-Host ("capture     rung 1 PrintWindow flags 0x{0}: {1}" -f $flags.ToString('X'), $_)
        }
    }

    # Rung 2: screen BitBlt of the client rect; includes anything on top.
    $bitmap = New-ScreenBitBltBitmap $geometry
    if (-not (Test-BitmapContent $bitmap)) {
        $bitmap.Dispose()
        throw 'all capture rungs returned an empty image'
    }
    $script:LastCaptureMode = 'screen-bitblt'
    return $bitmap
}

# --- plan --------------------------------------------------------------------
$JavaExe = Find-GenesisJava -Root $LunarDir -Explicit $Java

$GenesisTokens = @('genesis')
if (-not $NoAgent) {
    if ($AgentOptions) { $GenesisTokens += @('--agent-options', $AgentOptions) }
    $GenesisTokens += @('--agent', $AgentDll)
}
$GenesisTokens += @('--java', $JavaExe)
if ($KeepAccounts) { $GenesisTokens += @('--keep-accounts', '--access-token', '1') }
if ($Server) { $GenesisTokens += @('--server', $Server) }
$GenesisArgString = (($GenesisTokens | ForEach-Object { Format-Arg $_ }) -join ' ')

$NewestSource = Get-NewestSourceTime
$LaunchStale = (-not (Test-Path -LiteralPath $LaunchExe)) -or
    ($NewestSource -ne [datetime]::MinValue -and (Get-Item -LiteralPath $LaunchExe).LastWriteTime -lt $NewestSource)
$AgentStale = (-not $NoAgent) -and ((-not (Test-Path -LiteralPath $AgentDll)) -or
    ($NewestSource -ne [datetime]::MinValue -and (Get-Item -LiteralPath $AgentDll).LastWriteTime -lt $NewestSource))

Write-Host 'genesis-live: Lunar Genesis runtime + ojbs agent'
Write-Host "repo        $RepoRoot"
Write-Host "launcher    $LaunchExe"
Write-Host "agent dll   $(if ($NoAgent) { '(disabled by -NoAgent)' } else { $AgentDll })"
Write-Host "java        $JavaExe"
Write-Host "lunar dir   $LunarDir"
Write-Host "out dir     $OutDir"
Write-Host "server      $(if ($Server) { $Server } else { '(none: Lunar main menu)' })"
Write-Host "accounts    $(if ($KeepAccounts) { 'real store (no offline swap)' } else { 'offline entry swapped in for the run' })"
Write-Host "timeout     ${TimeoutSec}s"
Write-Host "keep open   $([bool]$KeepOpen)"
Write-Host "build       $(if ($LaunchStale -or $AgentStale) { 'stale: cargo build' } else { 'fresh' })"
Write-Host "command     $LaunchExe $GenesisArgString"

if ($DryRun) {
    Write-Host 'dry-run: nothing built, nothing launched.'
    if (Test-Path -LiteralPath $LaunchExe) {
        Write-Host 'genesis argv (ojbs-launch genesis --dry-run):'
        & $LaunchExe genesis --dry-run @($GenesisTokens | Select-Object -Skip 1) | ForEach-Object { Write-Host "  $_" }
        if ($LASTEXITCODE -ne 0) { Write-Host "  (dry run exited $LASTEXITCODE)" }
    } else {
        Write-Host "  launcher not built: $LaunchExe"
    }
    exit 0
}

# --- build -------------------------------------------------------------------
if ($LaunchStale -or $AgentStale) {
    $packages = @('-p', 'ojbs-launch')
    if (-not $NoAgent) { $packages += @('-p', 'ojbs-agent') }
    Write-Host "build       $CargoExe build $($packages -join ' ') --offline"
    Push-Location $RepoRoot
    try {
        & $CargoExe build @packages --offline
        if ($LASTEXITCODE -ne 0) { throw "cargo build failed with exit code $LASTEXITCODE" }
    } finally {
        Pop-Location
    }
}
if (-not (Test-Path -LiteralPath $LaunchExe)) { throw "missing $LaunchExe after build" }
if (-not $NoAgent -and -not (Test-Path -LiteralPath $AgentDll)) { throw "missing $AgentDll after build" }

# Another Genesis instance sharing the same agent/natives would lock the DLLs.
$busy = Get-CimInstance Win32_Process -Filter "Name = 'javaw.exe' OR Name = 'java.exe'" -ErrorAction SilentlyContinue |
    Where-Object { $_.CommandLine -and ($_.CommandLine.Contains($AgentDll) -or $_.CommandLine.Contains('com.moonsworth.lunar.genesis.Genesis')) }
if ($busy) {
    $pids = ($busy | ForEach-Object { $_.ProcessId }) -join ', '
    throw "another Genesis instance is already running (pid $pids); close it and rerun"
}

# --- out dir -----------------------------------------------------------------
if (-not (Test-Path -LiteralPath $OutDir)) { New-Item -ItemType Directory -Path $OutDir | Out-Null }
foreach ($stale in @(Get-ChildItem -LiteralPath $OutDir -File -ErrorAction SilentlyContinue |
        Where-Object { $_.Name -match '^(capture-\d+\.png|final\.png|game-out\.log|game-err\.log|summary\.txt|ichor-boot\.log)$' })) {
    Remove-Item -LiteralPath $stale.FullName -Force
}

# --- run ---------------------------------------------------------------------
$launcherProcess = $null
$target = $null
$windowTitle = ''
$launcherExit = $null
$javaExit = $null
$script:Deadline = (Get-Date).AddSeconds($TimeoutSec)
$script:StartTime = Get-Date

try {
    $launcherProcess = Start-Process -FilePath $LaunchExe -ArgumentList $GenesisArgString `
        -RedirectStandardOutput $script:OutLog -RedirectStandardError $script:ErrLog `
        -PassThru -WindowStyle Hidden
    $script:GameProcess = $launcherProcess
    $script:LauncherStartTime = $launcherProcess.StartTime
    try { $script:LauncherPath = $launcherProcess.MainModule.FileName } catch { $script:LauncherPath = '' }
    Write-Host "launch      ojbs-launch pid $($launcherProcess.Id)"

    # Record the Genesis javaw child while the launcher is alive.
    $childDeadline = (Get-Date).AddSeconds(30)
    while ((Get-Date) -lt $childDeadline) {
        if (Record-LauncherJavaChild -LauncherPid $launcherProcess.Id) { break }
        if ($launcherProcess.HasExited) { break }
        Start-Sleep -Milliseconds 300
    }
    if ($script:GamePid -gt 0) {
        Write-Host "game javaw  pid $($script:GamePid) ($(if ($script:GameJavaPath) { $script:GameJavaPath } else { 'path unreadable' }))"
    } else {
        Write-Host 'game javaw  not seen yet; waiting for the window by pid 0 is not allowed - continuing to poll'
    }

    $hwnd = Wait-ForWindow -TimeoutSec (Get-RemainingSeconds)
    if ($hwnd -eq [IntPtr]::Zero -and $script:GamePid -eq 0) {
        # The child appeared late (or the first CIM query raced): one more try.
        if (Record-LauncherJavaChild -LauncherPid $launcherProcess.Id) {
            Write-Host "game javaw  pid $($script:GamePid) (late)"
            $hwnd = Wait-ForWindow -TimeoutSec (Get-RemainingSeconds)
        }
    }
    if ($hwnd -ne [IntPtr]::Zero) {
        $target = Resolve-WindowTarget -Target $null -TimeoutSec 15
        if ($target) {
            $windowTitle = [OjbsNative]::WindowTitle((As-Hwnd $target.Hwnd))
            Write-Host ("window      title '{0}' class '{1}'" -f $windowTitle, [OjbsNative]::WindowClass((As-Hwnd $target.Hwnd)))
            $focusMethod = Invoke-FocusAcquire -Target $target
            Write-Host "focus       via $focusMethod"
        }
    } else {
        Write-Host 'window      not found before timeout'
        Format-UnresolvedWindow
    }

    # Capture loop: every 5 s until the deadline, the process dies or the cap.
    $maxCaptures = 60
    $nextCapture = (Get-Date)
    while ($target -and (Get-Date) -lt $script:Deadline -and $script:CaptureCount -lt $maxCaptures) {
        if (-not (Test-GameProcessAlive)) {
            Write-Host 'game        javaw exited during the capture loop'
            break
        }
        if ((Get-Date) -lt $nextCapture) {
            Start-Sleep -Milliseconds 250
            continue
        }
        $script:CaptureCount++
        $path = Join-Path $OutDir ("capture-{0:D2}.png" -f $script:CaptureCount)
        try {
            $bitmap = Get-CaptureBitmap $target
            try { $bitmap.Save($path, [System.Drawing.Imaging.ImageFormat]::Png) } finally { $bitmap.Dispose() }
            $script:ContentCaptures.Add($path)
            Write-Host ("capture     {0} ({1}; mode {2}; title '{3}')" -f $path, (Get-ImageInfo $path), $script:LastCaptureMode, [OjbsNative]::WindowTitle((As-Hwnd $target.Hwnd)))
        } catch {
            Write-Host "capture     $($script:CaptureCount) failed: $_"
        }
        $nextCapture = (Get-Date).AddSeconds(5)
    }

    if ($script:ContentCaptures.Count -gt 0) {
        $last = $script:ContentCaptures[$script:ContentCaptures.Count - 1]
        Copy-Item -LiteralPath $last -Destination (Join-Path $OutDir 'final.png') -Force
        Write-Host "capture     final.png <- $last"
    }
} finally {
    if (-not $KeepOpen) {
        Stop-GameProcesses -LauncherProcess $launcherProcess
    } elseif ($launcherProcess) {
        Write-Host "keep-open   left running: ojbs-launch pid $($launcherProcess.Id)$(if ($script:GamePid -gt 0) { ", javaw pid $($script:GamePid)" })"
    }
}

# --- evidence ----------------------------------------------------------------
$script:CrashLine = Get-CrashLine
# The rig's own kill at the end of the run shows up as exit code 0xffffffff in
# the launcher log; that is cleanup, not a crash.
if ($script:StoppedByRig -and $script:CrashLine -match 'exit code:\s*0xffffffff') { $script:CrashLine = '' }
$ichorFresh = (Test-Path -LiteralPath $IchorLog) -and ((Get-Item -LiteralPath $IchorLog).LastWriteTime -ge $script:StartTime.AddSeconds(-2))
if ($ichorFresh) {
    Copy-Item -LiteralPath $IchorLog -Destination (Join-Path $OutDir 'ichor-boot.log') -Force
}

$interesting = @()
$logText = Get-OwnLogText
foreach ($pattern in @(
        '(?i)\[[^\]]*(error|warn)[^\]]*\]',
        '(?i)\b(exception|error|failed|fatal)\b',
        '\[ojbs-agent\]',
        '(?i)(ichor|mixin|genesis|webosr|ultralight)')) {
    foreach ($line in ($logText -split "`r?`n")) {
        if ($line -match $pattern -and $interesting -notcontains $line.Trim()) { $interesting += $line.Trim() }
    }
}
$interesting = @($interesting | Select-Object -First 60)

# The launcher prints the game's exit status itself; the Process.ExitCode is not
# readable on a redirected Start-Process object in this host, so the log is the
# source of truth.
$exitLine = Find-MarkerLine $logText '^\s*exit\s+exit code:'
$gameExitText = if ($exitLine) { $exitLine } else { 'unknown' }

Write-Host ''
Write-Host "window      $(if ($windowTitle) { "'$windowTitle'" } else { '(none)' })"
Write-Host "captures    $($script:ContentCaptures.Count)"
foreach ($path in $script:ContentCaptures) { Write-Host ("  {0} {1}" -f (Split-Path -Leaf $path), (Get-ImageInfo $path)) }
Write-Host "game exit   $gameExitText$(if ($script:StoppedByRig) { ' (stopped by the rig)' })"
if ($script:CrashLine) { Write-Host "crash       $script:CrashLine" }
if ($interesting.Count -gt 0) {
    Write-Host '--- log lines (errors, agent, Lunar boot) ---'
    foreach ($line in $interesting) { Write-Host "  $line" }
}
Write-LogTail -Label 'game stderr' -Path $script:ErrLog -Lines 30
if ($ichorFresh) { Write-LogTail -Label 'ichor-boot.log' -Path $IchorLog -Lines 30 }
Write-Host "artifacts   $OutDir"

$summary = New-Object System.Collections.Generic.List[string]
$summary.Add("command     $LaunchExe $GenesisArgString")
$summary.Add("java        $JavaExe")
$summary.Add("window      $(if ($windowTitle) { $windowTitle } else { '(none)' })")
$summary.Add("game exit   $gameExitText$(if ($script:StoppedByRig) { ' (stopped by the rig)' })")
$summary.Add("crash       $(if ($script:CrashLine) { $script:CrashLine } else { 'none' })")
$summary.Add("captures    $($script:ContentCaptures.Count)")
foreach ($path in $script:ContentCaptures) { $summary.Add(("  {0} {1}" -f (Split-Path -Leaf $path), (Get-ImageInfo $path))) }
if ($interesting.Count -gt 0) {
    $summary.Add('--- log lines ---')
    foreach ($line in $interesting) { $summary.Add("  $line") }
}
[System.IO.File]::WriteAllText((Join-Path $OutDir 'summary.txt'), (($summary -join "`r`n") + "`r`n"))

if ($script:ContentCaptures.Count -gt 0 -and -not $script:CrashLine) { exit 0 }
exit 1
