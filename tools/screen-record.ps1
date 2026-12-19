<#
.SYNOPSIS
    Bounded full-screen recorder that writes timestamped JPEG frames.

.DESCRIPTION
    Captures the whole desktop (virtual screen) with GDI into numbered, timestamped
    JPEG files so the footage can be checked frame by frame later. It stops when
    -StopFile appears, after -MaxMinutes, or on Ctrl+C. It never touches other
    processes and keeps its own PID file so a later stop can be identity-checked.

.PARAMETER OutDir
    Destination folder. Default: %TEMP%\screen-rec.

.PARAMETER Fps
    Target frames per second (0.5-10). Default 2.

.PARAMETER Quality
    JPEG quality 20-95. Default 55.

.PARAMETER MaxWidth
    Downscale frames wider than this. Default 1280 (0 = full resolution).

.PARAMETER MaxMinutes
    Hard safety stop. Default 120.

.PARAMETER StopFile
    Path watched each frame; when it exists the recorder stops.
    Default: <OutDir>\STOP.
#>
param(
    [string]$OutDir = (Join-Path $env:TEMP 'screen-rec'),
    [double]$Fps = 2,
    [int]$Quality = 55,
    [int]$MaxWidth = 1280,
    [int]$MaxMinutes = 120,
    [string]$StopFile = ''
)

$ErrorActionPreference = 'Stop'
if (-not $StopFile) { $StopFile = Join-Path $OutDir 'STOP' }
if ($Fps -lt 0.5) { $Fps = 0.5 }
if ($Fps -gt 10) { $Fps = 10 }
if ($Quality -lt 20) { $Quality = 20 }
if ($Quality -gt 95) { $Quality = 95 }
New-Item -ItemType Directory -Force -Path $OutDir | Out-Null

Add-Type -AssemblyName System.Drawing
Add-Type @'
using System;
using System.Runtime.InteropServices;
public static class OjbsScreen {
    [StructLayout(LayoutKind.Sequential)] public struct RECT { public int left, top, right, bottom; }
    [DllImport("user32.dll")] public static extern int GetSystemMetrics(int index);
    [DllImport("user32.dll")] public static extern IntPtr GetDC(IntPtr hwnd);
    [DllImport("user32.dll")] public static extern int ReleaseDC(IntPtr hwnd, IntPtr dc);
    [DllImport("gdi32.dll")] public static extern bool BitBlt(IntPtr dst, int x, int y, int w, int h, IntPtr src, int sx, int sy, int rop);
    public const int SM_XVIRTUALSCREEN = 76, SM_YVIRTUALSCREEN = 77, SM_CXVIRTUALSCREEN = 78, SM_CYVIRTUALSCREEN = 79;
    public const int SRCCOPY = 0x00CC0020, CAPTUREBLT = 0x40000000;
}
'@

$pidPath = Join-Path $OutDir 'recorder.pid'
$indexPath = Join-Path $OutDir 'frames.txt'
Set-Content -Path $pidPath -Value ("{0}|{1}|{2}" -f $PID, (Get-Process -Id $PID).StartTime.Ticks, (Get-Process -Id $PID).Path)
$started = Get-Date
$interval = [TimeSpan]::FromSeconds(1.0 / $Fps)
$deadline = $started.AddMinutes($MaxMinutes)
$index = 0
Write-Host ("screen-record: pid {0} -> {1} at {2} fps, q{3}, max {4} min" -f $PID, $OutDir, $Fps, $Quality, $MaxMinutes)

# This process owns exactly one loop; it stops on the marker, the deadline or a signal.
while (-not (Test-Path -LiteralPath $StopFile) -and (Get-Date) -lt $deadline) {
    $frameStart = Get-Date
    try {
        $x = [OjbsScreen]::GetSystemMetrics([OjbsScreen]::SM_XVIRTUALSCREEN)
        $y = [OjbsScreen]::GetSystemMetrics([OjbsScreen]::SM_YVIRTUALSCREEN)
        $w = [OjbsScreen]::GetSystemMetrics([OjbsScreen]::SM_CXVIRTUALSCREEN)
        $h = [OjbsScreen]::GetSystemMetrics([OjbsScreen]::SM_CYVIRTUALSCREEN)
        if ($w -le 0 -or $h -le 0) { throw 'no screen metrics' }
        $outW = $w; $outH = $h
        if ($MaxWidth -gt 0 -and $w -gt $MaxWidth) {
            $outW = $MaxWidth
            $outH = [int][Math]::Round($h * ($MaxWidth / [double]$w))
        }
        $bmp = New-Object System.Drawing.Bitmap $w, $h, ([System.Drawing.Imaging.PixelFormat]::Format32bppArgb)
        $g = [System.Drawing.Graphics]::FromImage($bmp)
        $dst = $g.GetHdc()
        $src = [OjbsScreen]::GetDC([IntPtr]::Zero)
        try {
            [void][OjbsScreen]::BitBlt($dst, 0, 0, $w, $h, $src, $x, $y, ([OjbsScreen]::SRCCOPY -bor [OjbsScreen]::CAPTUREBLT))
        } finally {
            [void][OjbsScreen]::ReleaseDC([IntPtr]::Zero, $src)
            $g.ReleaseHdc($dst)
        }
        $scaled = if ($outW -ne $w) {
            $s = New-Object System.Drawing.Bitmap $outW, $outH, ([System.Drawing.Imaging.PixelFormat]::Format24bppRgb)
            $sg = [System.Drawing.Graphics]::FromImage($s)
            $sg.InterpolationMode = [System.Drawing.Drawing2D.InterpolationMode]::HighQualityBilinear
            $sg.DrawImage($bmp, 0, 0, $outW, $outH)
            $sg.Dispose(); $bmp.Dispose(); $g.Dispose(); $s
        } else { $g.Dispose(); $bmp }
        $codec = [System.Drawing.Imaging.ImageCodecInfo]::GetImageEncoders() | Where-Object { $_.MimeType -eq 'image/jpeg' }
        $params = New-Object System.Drawing.Imaging.EncoderParameters 1
        $params.Param[0] = New-Object System.Drawing.Imaging.EncoderParameter ([System.Drawing.Imaging.Encoder]::Quality), ([long]$Quality)
        $name = 'frame-{0:D6}-{1:yyyyMMdd-HHmmss-fff}.jpg' -f $index, (Get-Date)
        $path = Join-Path $OutDir $name
        $scaled.Save($path, $codec, $params)
        $params.Dispose(); $scaled.Dispose()
        Add-Content -Path $indexPath -Value ("{0}|{1}|{2}|{3}" -f $name, (Get-Date).ToString('o'), $outW, $outH)
        $index++
    } catch {
        Write-Warning ("frame {0} failed: {1}" -f $index, $_.Exception.Message)
    }
    $elapsed = (Get-Date) - $frameStart
    $wait = $interval - $elapsed
    if ($wait.TotalMilliseconds -gt 0) { Start-Sleep -Milliseconds ([int]$wait.TotalMilliseconds) }
}
Write-Host ("screen-record: stopped after {0} frames, {1:N1} min" -f $index, ((Get-Date) - $started).TotalMinutes)
