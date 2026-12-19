<#
.SYNOPSIS
    Bounded window client-area capture to timestamped PNGs.

.DESCRIPTION
    Resolves a top-level window by title/class/process name, revalidates its
    identity (hwnd + pid + image path + creation time) before every frame,
    and captures the client area with the same ladder proven in live-test.ps1:

      rung 1  PrintWindow flags 0x2 (PW_RENDERFULLCONTENT), then 0x3
              (PW_CLIENTONLY | PW_RENDERFULLCONTENT), each pixel-validated
      rung 2  screen BitBlt of the client rect (includes anything on top)

    Every frame is saved as capture-<timestamp>-<index>.png in OutDir and
    printed with the rung that validated and its QPC timing. The loop stops
    after -Count frames, on -Once, or on Ctrl+C; the target process is never
    killed, restored, resized or otherwise modified.

    -SelfTest launches its own notepad, captures it, verifies the PNG is not
    black/uniform, and closes only that notepad.

.PARAMETER TitlePart
    Case-insensitive substring of the window title. Default '' (match all).

.PARAMETER ClassPart
    Case-insensitive substring of the window class name. Default '' (match all).

.PARAMETER ProcessName
    Optional process-name filter, with or without .exe (lunarclient.exe,
    javaw.exe, ...). The window's owning pid must belong to that process name.

.PARAMETER OutDir
    PNG output directory. Default %TEMP%\lunar-ref.

.PARAMETER IntervalMs
    Delay between frames in milliseconds. Default 1000.

.PARAMETER Count
    Number of frames to capture. Default 10.

.PARAMETER Once
    Capture exactly one frame (overrides -Count).

.PARAMETER SelfTest
    Launch notepad, capture it, verify the PNG has content, close only that
    notepad. Exit code 0 on pass, 1 on fail.

.EXAMPLE
    powershell -NoProfile -ExecutionPolicy Bypass -File tools\capture-window.ps1 -TitlePart "Lunar Client" -ClassPart "LWJGL"

.EXAMPLE
    powershell -NoProfile -ExecutionPolicy Bypass -File tools\capture-window.ps1 -TitlePart "Minecraft 1.8.9" -ProcessName javaw.exe -IntervalMs 500 -Count 20

.EXAMPLE
    powershell -NoProfile -ExecutionPolicy Bypass -File tools\capture-window.ps1 -SelfTest
#>
[CmdletBinding()]
param(
    [string]$TitlePart = '',
    [string]$ClassPart = '',
    [string]$ProcessName = '',
    [string]$OutDir = (Join-Path $env:TEMP 'lunar-ref'),
    [int]$IntervalMs = 1000,
    [int]$Count = 10,
    [switch]$Once,
    [switch]$SelfTest
)

$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest

$script:ProcessNameBase = ($ProcessName -replace '\.exe$', '')
$script:QpcFrequency = 0L

# --- native + pixel helpers --------------------------------------------------
Add-Type -AssemblyName System.Drawing

$NativeSource = @'
using System;
using System.Runtime.InteropServices;
using System.Text;

public struct OjbsCapRect { public int Left; public int Top; public int Right; public int Bottom; }
public struct OjbsCapPoint { public int X; public int Y; }

public static class OjbsCaptureNative {
    public delegate bool EnumWindowsProc(IntPtr hWnd, IntPtr lParam);

    [DllImport("user32.dll")] public static extern IntPtr SetThreadDpiAwarenessContext(IntPtr value);
    [DllImport("user32.dll")] public static extern bool EnumWindows(EnumWindowsProc lpEnumFunc, IntPtr lParam);
    [DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern int GetWindowText(IntPtr hWnd, StringBuilder text, int count);
    [DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern int GetClassName(IntPtr hWnd, StringBuilder text, int count);
    [DllImport("user32.dll")] public static extern bool GetClientRect(IntPtr hWnd, out OjbsCapRect rect);
    [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr hWnd, out OjbsCapRect rect);
    [DllImport("user32.dll")] public static extern bool IsWindow(IntPtr hWnd);
    [DllImport("user32.dll")] public static extern bool IsWindowVisible(IntPtr hWnd);
    [DllImport("user32.dll")] public static extern bool IsIconic(IntPtr hWnd);
    [DllImport("user32.dll")] public static extern bool PrintWindow(IntPtr hWnd, IntPtr hdc, uint flags);
    [DllImport("user32.dll")] public static extern bool ClientToScreen(IntPtr hWnd, ref OjbsCapPoint point);
    [DllImport("user32.dll")] public static extern uint GetWindowThreadProcessId(IntPtr hWnd, out uint pid);
    [DllImport("user32.dll")] public static extern IntPtr GetDC(IntPtr hWnd);
    [DllImport("user32.dll")] public static extern int ReleaseDC(IntPtr hWnd, IntPtr hDC);
    [DllImport("gdi32.dll")] public static extern bool BitBlt(IntPtr hdcDest, int xDest, int yDest, int w, int h, IntPtr hdcSrc, int xSrc, int ySrc, uint rop);
    [DllImport("kernel32.dll")] public static extern bool QueryPerformanceFrequency(out long frequency);
    [DllImport("kernel32.dll")] public static extern bool QueryPerformanceCounter(out long counter);

    public const uint SRCCOPY_CAPTUREBLT = 0x00CC0020u | 0x40000000u;

    // Every top-level window whose title (and class, when given) contains the
    // parts, case-insensitively. The caller filters pids and visibility.
    public static IntPtr[] FindWindows(string titlePart, string classPart, int max) {
        System.Collections.Generic.List<IntPtr> rows = new System.Collections.Generic.List<IntPtr>();
        EnumWindows(delegate(IntPtr hWnd, IntPtr lParam) {
            StringBuilder title = new StringBuilder(256);
            GetWindowText(hWnd, title, title.Capacity);
            if (title.ToString().IndexOf(titlePart, StringComparison.OrdinalIgnoreCase) < 0) return true;
            StringBuilder cls = new StringBuilder(256);
            GetClassName(hWnd, cls, cls.Capacity);
            if (classPart.Length > 0 && cls.ToString().IndexOf(classPart, StringComparison.OrdinalIgnoreCase) < 0) return true;
            rows.Add(hWnd);
            return rows.Count < max;
        }, IntPtr.Zero);
        return rows.ToArray();
    }

    // Every titled top-level window as "hwnd|pid|visible|iconic|class|title",
    // for the failure dump when no window matches.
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
}
'@

$PixelSource = @'
using System;

public static class OjbsCapturePixel {
    // data is 32bpp BGRA from Bitmap.LockBits(Format32bppArgb).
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

if (-not ('OjbsCaptureNative' -as [type])) { Add-Type -TypeDefinition $NativeSource }
if (-not ('OjbsCapturePixel' -as [type])) { Add-Type -TypeDefinition $PixelSource }

# --- small helpers -----------------------------------------------------------
function As-Hwnd {
    param($Value)
    if ($null -eq $Value) { return [IntPtr]::Zero }
    if ($Value -is [IntPtr]) { return $Value }
    return [IntPtr]$Value
}

function Get-QpcTicks {
    $counter = 0L
    if (-not [OjbsCaptureNative]::QueryPerformanceCounter([ref]$counter)) { throw 'QueryPerformanceCounter failed' }
    return $counter
}

function Get-ElapsedMs {
    param([long]$StartTicks)
    if ($script:QpcFrequency -le 0) { return 0.0 }
    $now = Get-QpcTicks
    return [Math]::Round(1000.0 * ($now - $StartTicks) / $script:QpcFrequency, 1)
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
    return [OjbsCapturePixel]::HasContent($pixels.Bytes, $pixels.Stride, 8, 12)
}

function Save-BitmapPng {
    param([System.Drawing.Bitmap]$Bitmap, [string]$Path)
    $dir = Split-Path -Parent $Path
    if ($dir -and -not (Test-Path -LiteralPath $dir)) {
        [void](New-Item -ItemType Directory -Path $dir -Force)
    }
    $Bitmap.Save($Path, [System.Drawing.Imaging.ImageFormat]::Png)
}

# --- window identity ---------------------------------------------------------
# A bare hwnd or pid is never identity: the window can be recreated and the pid
# recycled. The target tuple is (hwnd, pid, image path, creation time), captured
# once and revalidated before every capture.
function New-WindowTarget {
    param($Hwnd)
    $Hwnd = As-Hwnd $Hwnd
    if ($Hwnd -eq [IntPtr]::Zero -or -not [OjbsCaptureNative]::IsWindow($Hwnd)) { return $null }
    $procId = 0
    [void][OjbsCaptureNative]::GetWindowThreadProcessId($Hwnd, [ref]$procId)
    if ($procId -le 0) { return $null }
    $proc = Get-Process -Id $procId -ErrorAction SilentlyContinue
    if (-not $proc) { return $null }
    $path = ''
    try { $path = $proc.MainModule.FileName } catch { $path = '' }
    $created = [datetime]::MinValue
    try { $created = $proc.StartTime } catch { return $null }
    return [pscustomobject]@{
        Hwnd         = $Hwnd
        Pid          = [int]$procId
        ImagePath    = $path
        CreationTime = $created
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
    if ($hwnd -eq [IntPtr]::Zero -or -not [OjbsCaptureNative]::IsWindow($hwnd)) { return $false }
    $procId = 0
    [void][OjbsCaptureNative]::GetWindowThreadProcessId($hwnd, [ref]$procId)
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

function Find-MatchingWindow {
    $handles = @([OjbsCaptureNative]::FindWindows($TitlePart, $ClassPart, 64))
    $hidden = [IntPtr]::Zero
    foreach ($handle in $handles) {
        $hwnd = As-Hwnd $handle
        $procId = 0
        [void][OjbsCaptureNative]::GetWindowThreadProcessId($hwnd, [ref]$procId)
        if ($script:ProcessNameBase) {
            $proc = Get-Process -Id $procId -ErrorAction SilentlyContinue
            if (-not $proc) { continue }
            if (-not [string]::Equals($proc.ProcessName, $script:ProcessNameBase, [System.StringComparison]::OrdinalIgnoreCase)) { continue }
        }
        if ([OjbsCaptureNative]::IsWindowVisible($hwnd)) { return $hwnd }
        if ($hidden -eq [IntPtr]::Zero) { $hidden = $hwnd }
    }
    return $hidden
}

# Bounded retry: the window may not exist yet when the tool starts.
function Resolve-CaptureTarget {
    param([int]$TimeoutSec = 5)
    $deadline = (Get-Date).AddSeconds([Math]::Max(1, $TimeoutSec))
    do {
        $hwnd = Find-MatchingWindow
        if ($hwnd -ne [IntPtr]::Zero) {
            $target = New-WindowTarget $hwnd
            if ($target) { return $target }
        }
        Start-Sleep -Milliseconds 250
    } while ((Get-Date) -lt $deadline)
    return $null
}

function Write-WindowDump {
    param([string]$Reason)
    Write-Host ("window      unresolved: {0}" -f $Reason)
    $rows = @([OjbsCaptureNative]::ListWindows(200))
    $matches = @($rows | Where-Object { $_ -match 'Lunar|Minecraft|LWJGL|Notepad' })
    Write-Host ("window      titled windows matching Lunar/Minecraft/LWJGL/Notepad: {0}" -f $(if ($matches.Count) { '' } else { 'none' }))
    foreach ($row in $matches) { Write-Host "              $row" }
    Write-Host 'window      first titled windows on the desktop:'
    foreach ($row in ($rows | Select-Object -First 15)) { Write-Host "              $row" }
}

# --- geometry ----------------------------------------------------------------
function Get-ClientScreenRect {
    param($Hwnd)
    $Hwnd = As-Hwnd $Hwnd
    $rect = New-Object OjbsCapRect
    if (-not [OjbsCaptureNative]::GetClientRect($Hwnd, [ref]$rect)) { throw 'GetClientRect failed' }
    $point = New-Object OjbsCapPoint
    $point.X = 0
    $point.Y = 0
    if (-not [OjbsCaptureNative]::ClientToScreen($Hwnd, [ref]$point)) { throw 'ClientToScreen failed' }
    return [pscustomobject]@{
        X      = $point.X
        Y      = $point.Y
        Width  = $rect.Right - $rect.Left
        Height = $rect.Bottom - $rect.Top
    }
}

# --- capture ladder ----------------------------------------------------------
function New-PrintWindowBitmap {
    param($Hwnd, $Geometry, [uint32]$Flags)
    $Hwnd = As-Hwnd $Hwnd
    if ($Geometry.Width -le 0 -or $Geometry.Height -le 0) { throw 'window client rect is empty' }
    $bitmap = New-Object System.Drawing.Bitmap $Geometry.Width, $Geometry.Height
    try {
        $graphics = [System.Drawing.Graphics]::FromImage($bitmap)
        try {
            $hdc = $graphics.GetHdc()
            try {
                $ok = [OjbsCaptureNative]::PrintWindow($Hwnd, $hdc, $Flags)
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
    if ($Geometry.Width -le 0 -or $Geometry.Height -le 0) { throw 'window client rect is empty' }
    $bitmap = New-Object System.Drawing.Bitmap $Geometry.Width, $Geometry.Height
    try {
        $graphics = [System.Drawing.Graphics]::FromImage($bitmap)
        try {
            $hdcDest = $graphics.GetHdc()
            try {
                $hdcScreen = [OjbsCaptureNative]::GetDC([IntPtr]::Zero)
                try {
                    if ($hdcScreen -eq [IntPtr]::Zero) { throw 'GetDC(NULL) failed' }
                    $ok = [OjbsCaptureNative]::BitBlt($hdcDest, 0, 0, $Geometry.Width, $Geometry.Height, $hdcScreen, $Geometry.X, $Geometry.Y, [OjbsCaptureNative]::SRCCOPY_CAPTUREBLT)
                } finally {
                    [void][OjbsCaptureNative]::ReleaseDC([IntPtr]::Zero, $hdcScreen)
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

# One entry point: geometry from the client rect, then walk the ladder until a
# rung validates. Identity is revalidated by the caller before every frame.
function Invoke-CaptureFrame {
    param($Target)
    $start = Get-QpcTicks
    $hwnd = As-Hwnd $Target.Hwnd
    $geometry = Get-ClientScreenRect $hwnd
    if ($geometry.Width -le 0 -or $geometry.Height -le 0) {
        throw ("window client rect is empty ({0}x{1}); minimised or zero-sized" -f $geometry.Width, $geometry.Height)
    }

    # Rung 1: PrintWindow, PW_RENDERFULLCONTENT first, client-only variant second.
    foreach ($flags in @([uint32]2, [uint32]3)) {
        try {
            $bitmap = New-PrintWindowBitmap $hwnd $geometry $flags
            if (Test-BitmapContent $bitmap) {
                Write-Host ("capture     rung 1 PrintWindow flags 0x{0}: content ok" -f $flags.ToString('X'))
                return [pscustomobject]@{
                    Bitmap    = $bitmap
                    Mode      = "printwindow(0x$($flags.ToString('X')))"
                    Geometry  = $geometry
                    ElapsedMs = (Get-ElapsedMs $start)
                }
            }
            Write-Host ("capture     rung 1 PrintWindow flags 0x{0}: rejected, uniform or black bitmap" -f $flags.ToString('X'))
            $bitmap.Dispose()
        } catch {
            Write-Host ("capture     rung 1 PrintWindow flags 0x{0}: {1}" -f $flags.ToString('X'), $_.Exception.Message)
        }
    }

    # Rung 2: screen BitBlt of the client rect; includes anything on top.
    $bitmap = New-ScreenBitBltBitmap $geometry
    if (-not (Test-BitmapContent $bitmap)) {
        $bitmap.Dispose()
        throw 'all capture rungs returned an empty image'
    }
    Write-Host 'capture     rung 2 screen BitBlt: content ok (includes anything over the client area)'
    return [pscustomobject]@{
        Bitmap    = $bitmap
        Mode      = 'screen-bitblt'
        Geometry  = $geometry
        ElapsedMs = (Get-ElapsedMs $start)
    }
}

# --- run loop ----------------------------------------------------------------
function Invoke-CaptureRun {
    $frameCount = if ($Once) { 1 } else { [Math]::Max(1, $Count) }
    $interval = [Math]::Max(0, $IntervalMs)
    $captured = 0
    $failed = 0
    $consecutiveFailures = 0
    $runStart = Get-QpcTicks
    $completed = $false
    try {
        $target = Resolve-CaptureTarget -TimeoutSec 5
        if (-not $target) {
            Write-WindowDump ("title '{0}' class '{1}' process '{2}'" -f $TitlePart, $ClassPart, $script:ProcessNameBase)
            throw 'no window matches the selectors'
        }
        Write-Host ("target      {0}" -f (Format-WindowTarget $target))
        Write-Host ("outdir      {0}" -f $OutDir)
        Write-Host ("plan        {0} frame(s), interval {1} ms" -f $frameCount, $interval)

        while ($captured -lt $frameCount) {
            if (-not (Test-WindowTarget $target)) {
                $target = Resolve-CaptureTarget -TimeoutSec 3
                if (-not $target) { throw 'window target is gone (identity invalid and no enum match)' }
                Write-Host ("target      {0} (re-resolved)" -f (Format-WindowTarget $target))
            }
            try {
                $frame = Invoke-CaptureFrame -Target $target
                try {
                    $stamp = Get-Date -Format 'yyyyMMdd-HHmmss-fff'
                    $name = 'capture-{0}-{1:D3}.png' -f $stamp, ($captured + 1)
                    $path = Join-Path $OutDir $name
                    Save-BitmapPng -Bitmap $frame.Bitmap -Path $path
                    Write-Host ("frame       {0}/{1} {2} {3}x{4} {5} ms -> {6}" -f `
                        ($captured + 1), $frameCount, $frame.Mode, $frame.Geometry.Width, $frame.Geometry.Height, $frame.ElapsedMs, $path)
                } finally {
                    $frame.Bitmap.Dispose()
                }
                $captured++
                $consecutiveFailures = 0
            } catch {
                $failed++
                $consecutiveFailures++
                Write-Host ("frame       {0} failed: {1}" -f ($captured + 1), $_.Exception.Message)
                if ($consecutiveFailures -ge 3) { throw ("3 consecutive capture failures; last: {0}" -f $_.Exception.Message) }
            }
            if ($captured -lt $frameCount -and $interval -gt 0) { Start-Sleep -Milliseconds $interval }
        }
        $completed = $true
    } finally {
        try {
            # Not completed means Ctrl+C or an aborting error; both stop cleanly.
            $state = if ($completed) { 'count reached' } else { 'stopped early' }
            Write-Host ("summary     {0}: {1} captured, {2} failed, {3} ms, out {4}" -f `
                $state, $captured, $failed, (Get-ElapsedMs $runStart), $OutDir)
        } catch {
            # Ctrl+C can stop the pipeline mid-write; the summary is best-effort.
        }
    }
}

# --- self test ---------------------------------------------------------------
# Closes only the process it launched, and only after re-verifying identity.
function Stop-VerifiedProcess {
    param(
        [System.Diagnostics.Process]$Process,
        [datetime]$ExpectedStartTime = [datetime]::MinValue,
        [string]$Label = 'process'
    )
    if (-not $Process) { return 'absent' }
    try {
        if ($Process.HasExited) { return 'already-exited' }
        if ($ExpectedStartTime -ne [datetime]::MinValue -and $Process.StartTime -ne $ExpectedStartTime) {
            return 'refused (start time changed)'
        }
        if (-not $Process.CloseMainWindow()) {
            $Process.Kill()
            [void]$Process.WaitForExit(3000)
            return 'killed (no main window)'
        }
        if ($Process.WaitForExit(5000)) { return 'closed' }
        $Process.Kill()
        [void]$Process.WaitForExit(3000)
        return 'killed (close timed out)'
    } catch {
        # A stale handle throws; never fall back to the pid.
        return "refused ($($_.Exception.Message))"
    }
}

function Invoke-SelfTest {
    Write-Host 'selftest    launching notepad'
    $notepad = Start-Process -FilePath 'notepad.exe' -PassThru
    $startTime = [datetime]::MinValue
    try { $startTime = $notepad.StartTime } catch { }
    try {
        $hwnd = [IntPtr]::Zero
        $deadline = (Get-Date).AddSeconds(15)
        while ((Get-Date) -lt $deadline) {
            $notepad.Refresh()
            if ($notepad.HasExited) { throw 'notepad exited before a window appeared' }
            $main = As-Hwnd $notepad.MainWindowHandle
            if ($main -ne [IntPtr]::Zero -and [OjbsCaptureNative]::IsWindow($main)) { $hwnd = $main; break }
            Start-Sleep -Milliseconds 250
        }
        if ($hwnd -eq [IntPtr]::Zero) { throw 'notepad window did not appear within 15s' }

        $target = New-WindowTarget $hwnd
        if (-not $target) { throw 'notepad window has no readable owning process' }
        if ([int]$target.Pid -ne [int]$notepad.Id) {
            throw ("window pid {0} is not the launched notepad pid {1}" -f $target.Pid, $notepad.Id)
        }
        Write-Host ("selftest    target {0}" -f (Format-WindowTarget $target))

        $frame = Invoke-CaptureFrame -Target $target
        $path = Join-Path $OutDir ('selftest-{0}.png' -f (Get-Date -Format 'yyyyMMdd-HHmmss-fff'))
        try {
            Save-BitmapPng -Bitmap $frame.Bitmap -Path $path
            Write-Host ("selftest    captured {0} {1}x{2} {3} ms -> {4}" -f `
                $frame.Mode, $frame.Geometry.Width, $frame.Geometry.Height, $frame.ElapsedMs, $path)
        } finally {
            $frame.Bitmap.Dispose()
        }

        $image = [System.Drawing.Bitmap]::new($path)
        try {
            $pixels = Get-BitmapPixels $image
            $hasContent = [OjbsCapturePixel]::HasContent($pixels.Bytes, $pixels.Stride, 8, 12)
        } finally {
            $image.Dispose()
        }
        if (-not $hasContent) { throw 'captured PNG is black or uniform (no content)' }
        Write-Host 'selftest    PNG verified non-black'
        Write-Host 'selftest    PASS'
        return 0
    } catch {
        Write-Host ("selftest    FAIL: {0}" -f $_.Exception.Message)
        return 1
    } finally {
        Write-Host ("selftest    notepad cleanup: {0}" -f (Stop-VerifiedProcess -Process $notepad -ExpectedStartTime $startTime -Label 'notepad'))
    }
}

# --- main --------------------------------------------------------------------
$exitCode = 0
try {
    if (-not $SelfTest -and -not $TitlePart -and -not $ClassPart -and -not $ProcessName) {
        throw 'no window selector: pass -TitlePart and/or -ClassPart and/or -ProcessName (or -SelfTest)'
    }

    # PerMonitorV2 on this thread before any HWND is touched: every coordinate
    # read is then a physical desktop pixel.
    $previousDpi = [OjbsCaptureNative]::SetThreadDpiAwarenessContext([IntPtr](-4))
    Write-Host ("dpi         thread context PerMonitorV2 (previous {0})" -f $previousDpi)

    $frequency = 0L
    if (-not [OjbsCaptureNative]::QueryPerformanceFrequency([ref]$frequency) -or $frequency -le 0) {
        throw 'QueryPerformanceFrequency failed'
    }
    $script:QpcFrequency = $frequency

    if (-not (Test-Path -LiteralPath $OutDir)) {
        [void](New-Item -ItemType Directory -Path $OutDir -Force)
    }

    if ($SelfTest) {
        $exitCode = Invoke-SelfTest
    } else {
        Invoke-CaptureRun
    }
} catch {
    Write-Host ("error       {0}" -f $_.Exception.Message)
    $exitCode = 1
}
exit $exitCode
