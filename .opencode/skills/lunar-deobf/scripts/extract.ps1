param(
    [string]$Jar = "$env:USERPROFILE\.lunarclient\offline\multiver\lunar.jar",
    [string]$Dest = "$env:TEMP\lunar-re",
    [switch]$AllEntries
)
$ErrorActionPreference = 'Stop'
if (-not (Test-Path $Jar)) {
    $found = Get-ChildItem "$env:USERPROFILE\.lunarclient" -Recurse -Filter lunar.jar -ErrorAction SilentlyContinue | Select-Object -First 1
    if (-not $found) { throw "lunar.jar not found (pass -Jar <path>)" }
    $Jar = $found.FullName
}
if (Test-Path $Dest) { Remove-Item -Recurse -Force $Dest }
New-Item -ItemType Directory -Force $Dest | Out-Null
Add-Type -AssemblyName System.IO.Compression.FileSystem
$zip = [IO.Compression.ZipFile]::OpenRead($Jar)
$count = 0
foreach ($e in $zip.Entries) {
    if ($e.FullName.EndsWith('/')) { continue }
    if (-not $AllEntries -and -not $e.FullName.EndsWith('.class')) { continue }
    $target = Join-Path $Dest $e.FullName
    New-Item -ItemType Directory -Force (Split-Path $target) | Out-Null
    [IO.Compression.ZipFileExtensions]::ExtractToFile($e, $target, $true)
    $count++
}
$zip.Dispose()
Write-Output "extracted $count entries from $Jar to $Dest"
