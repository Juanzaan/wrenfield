<#
.SYNOPSIS
    Convert Lunar launcher/GUI PNGs to 24-bpp BMPs, preserving relative paths.

.DESCRIPTION
    GDI's LoadImageW only reads BMP/ICO/CUR/DIB, not PNG, so asset trees that the
    launcher loads through GDI have to be rasterised first. This walks -Source,
    converts every file matching -Filter into -Dest with the same relative
    layout and a .bmp extension, and prints a table of input size -> output size.

    Alpha is composited over -Background (default black) because a 24-bpp BMP
    has no alpha channel. Files whose BMP already exists and is at least as new
    as the PNG are skipped, so re-running after adding a few assets only does
    the new work.

.PARAMETER Source
    Root of the PNG tree, e.g. research\16\lunar-ui.

.PARAMETER Dest
    Root of the BMP tree. Created if missing.

.PARAMETER Filter
    Get-ChildItem file filter. Default *.png.

.PARAMETER Background
    Colour transparent pixels composite onto. Default Black.

.PARAMETER DryRun
    Print the table with predicted output sizes; write nothing.

.EXAMPLE
    powershell -ExecutionPolicy Bypass -File tools\convert-ui-assets.ps1 -Source research\16\lunar-ui -Dest "$env:TEMP\ojbs-bmp" -DryRun

.EXAMPLE
    powershell -ExecutionPolicy Bypass -File tools\convert-ui-assets.ps1 -Source crates\ojbs-launch\assets\lunar-ui -Dest "$env:TEMP\ojbs-bmp"
#>
[CmdletBinding()]
param(
    [Parameter(Mandatory = $true)]
    [string]$Source,
    [Parameter(Mandatory = $true)]
    [string]$Dest,
    [string]$Filter = '*.png',
    [string]$Background = 'Black',
    [switch]$DryRun
)

$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest

Add-Type -AssemblyName System.Drawing
# Parsed after Add-Type: a [System.Drawing.Color] param would bind before the assembly loads.
$BackgroundColor = [System.Drawing.ColorTranslator]::FromHtml($Background)

function Step([string]$Message) {
    Write-Host "==> $Message" -ForegroundColor Cyan
}

function Info([string]$Message) {
    Write-Host "    $Message"
}

function Fail([string]$Message) {
    throw "convert-ui-assets: $Message"
}

# Exact BMP file size for a 24-bpp bottom-up DIB: 14-byte file header,
# 40-byte info header, rows padded to 4 bytes.
function Get-BmpSize([int]$Width, [int]$Height) {
    $stride = [int](($Width * 3 + 3) -band (-bnot 3))
    return 54 + $stride * $Height
}

function Convert-Png([System.IO.FileInfo]$File, [string]$OutPath) {
    $bytes = [System.IO.File]::ReadAllBytes($File.FullName)
    $stream = New-Object System.IO.MemoryStream(, $bytes)
    $image = $null
    $bitmap = $null
    $graphics = $null
    try {
        $image = [System.Drawing.Image]::FromStream($stream)
        $bitmap = New-Object System.Drawing.Bitmap($image.Width, $image.Height, [System.Drawing.Imaging.PixelFormat]::Format24bppRgb)
        $graphics = [System.Drawing.Graphics]::FromImage($bitmap)
        $graphics.Clear($BackgroundColor)
        $graphics.DrawImage($image, 0, 0, $image.Width, $image.Height)
        $dir = Split-Path -Parent $OutPath
        if (-not (Test-Path -LiteralPath $dir)) { New-Item -ItemType Directory -Path $dir -Force | Out-Null }
        $bitmap.Save($OutPath, [System.Drawing.Imaging.ImageFormat]::Bmp)
        return [pscustomobject]@{ Width = $image.Width; Height = $image.Height; Bytes = (Get-Item -LiteralPath $OutPath).Length }
    } finally {
        if ($graphics) { $graphics.Dispose() }
        if ($bitmap) { $bitmap.Dispose() }
        if ($image) { $image.Dispose() }
        $stream.Dispose()
    }
}

if (-not (Test-Path -LiteralPath $Source)) { Fail "source not found: $Source" }
$SourceRoot = (Resolve-Path -LiteralPath $Source).Path.TrimEnd('\', '/')

Step "converting $Filter from $SourceRoot"
Info "dest      $Dest"
Info "background $Background"
if ($DryRun) { Info 'dry run: nothing written' }

$files = @(Get-ChildItem -LiteralPath $SourceRoot -Recurse -File -Filter $Filter | Sort-Object FullName)
if ($files.Count -eq 0) {
    Info "no files matching $Filter"
    return
}

$converted = 0
$skipped = 0
$failed = 0
$totalIn = [int64]0
$totalOut = [int64]0

Write-Host ("{0,6}  {1,18}  {2,18}  {3}" -f 'state', 'input', 'output', 'file')
foreach ($file in $files) {
    $relative = $file.FullName.Substring($SourceRoot.Length).TrimStart('\', '/')
    $outRelative = [System.IO.Path]::ChangeExtension($relative, '.bmp')
    $outPath = Join-Path $Dest $outRelative

    if (Test-Path -LiteralPath $outPath) {
        $existing = Get-Item -LiteralPath $outPath
        if ($existing.LastWriteTimeUtc -ge $file.LastWriteTimeUtc) {
            $skipped++
            Write-Host ("{0,6}  {1,18}  {2,18}  {3}" -f 'skip', ("{0} B" -f $file.Length), ("{0} B" -f $existing.Length), $relative)
            continue
        }
    }

    try {
        if ($DryRun) {
            $bytes = [System.IO.File]::ReadAllBytes($file.FullName)
            $stream = New-Object System.IO.MemoryStream(, $bytes)
            $image = $null
            try {
                $image = [System.Drawing.Image]::FromStream($stream)
                $outBytes = Get-BmpSize $image.Width $image.Height
                $dims = "{0}x{1}" -f $image.Width, $image.Height
            } finally {
                if ($image) { $image.Dispose() }
                $stream.Dispose()
            }
            $converted++
            $totalIn += $file.Length
            $totalOut += $outBytes
            Write-Host ("{0,6}  {1,18}  {2,18}  {3}" -f 'plan', ("{0} B {1}" -f $file.Length, $dims), ("{0} B" -f $outBytes), $relative)
        } else {
            $result = Convert-Png $file $outPath
            $converted++
            $totalIn += $file.Length
            $totalOut += $result.Bytes
            Write-Host ("{0,6}  {1,18}  {2,18}  {3}" -f 'ok', ("{0} B {1}x{2}" -f $file.Length, $result.Width, $result.Height), ("{0} B" -f $result.Bytes), $relative)
        }
    } catch {
        $failed++
        Write-Host ("{0,6}  {1,18}  {2,18}  {3}" -f 'FAIL', ("{0} B" -f $file.Length), '-', "$relative -- $($_.Exception.Message)")
    }
}

Step ("{0} {1}, {2} skipped, {3} failed; {4} B -> {5} B" -f ($(if ($DryRun) { 'planned' } else { 'converted' })), $converted, $skipped, $failed, $totalIn, $totalOut)
if ($failed -gt 0) { Fail "$failed file(s) failed to convert" }
