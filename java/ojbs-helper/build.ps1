<#
.SYNOPSIS
    Compiles the ojbs in-game Java helper (default package, Java 8 target / major 52)
    against the real 1.8.9 obfuscated client jar and LWJGL 2.9.4, then verifies every
    emitted class file is major version 52.

.EXAMPLE
    powershell -ExecutionPolicy Bypass -File build.ps1
    powershell -ExecutionPolicy Bypass -File build.ps1 -Signatures
#>
param(
    [string]$Javac = "",
    [string]$Javap = "",
    [string]$ClientJar = (Join-Path $env:APPDATA ".minecraft\versions\1.8.9\1.8.9.jar"),
    [string]$LwjglJar = (Join-Path $env:APPDATA ".minecraft\libraries\org\lwjgl\lwjgl\lwjgl\2.9.4-nightly-20150209\lwjgl-2.9.4-nightly-20150209.jar"),
    # Required only for javac's type resolution (ave implements od,os whose supertypes reference Guava);
    # the helper never references Guava at runtime.
    [string]$GuavaJar = (Join-Path $env:APPDATA ".minecraft\libraries\com\google\guava\guava\17.0\guava-17.0.jar"),
    [string]$Out = (Join-Path $PSScriptRoot "out"),
    [switch]$Signatures
)

Set-StrictMode -Version Latest
$ErrorActionPreference = "Stop"

if (-not $Javac) {
    $known = "C:\Users\jpzan\tools\jdk-21.0.12.1+1\bin\javac.exe"
    if (Test-Path -LiteralPath $known) { $Javac = $known } else { $Javac = "javac" }
}
if (-not $Javap) {
    $sibling = Join-Path (Split-Path -Parent $Javac) "javap.exe"
    if (Test-Path -LiteralPath $sibling) { $Javap = $sibling } else { $Javap = "javap" }
}

foreach ($p in @($ClientJar, $LwjglJar, $GuavaJar)) {
    if (-not (Test-Path -LiteralPath $p)) { throw "Required jar not found: $p" }
}
if (-not (Get-Command $Javac -ErrorAction SilentlyContinue)) { throw "javac not found: $Javac" }

if (-not (Test-Path -LiteralPath $Out)) {
    New-Item -ItemType Directory -Path $Out | Out-Null
} else {
    Get-ChildItem -LiteralPath $Out -Recurse -Filter "*.class" -File | Remove-Item -Force
}

$sources = @(Get-ChildItem -LiteralPath (Join-Path $PSScriptRoot "src") -Recurse -Filter "*.java" -File | Sort-Object FullName)
if ($sources.Count -eq 0) { throw "No sources under $(Join-Path $PSScriptRoot 'src')" }

$classpath = "$ClientJar;$LwjglJar;$GuavaJar"
$javacArgs = @("--release", "8", "-encoding", "UTF-8", "-Xlint:-options", "-cp", $classpath, "-d", $Out) + ($sources | ForEach-Object { $_.FullName })

Write-Host "javac $($javacArgs -join ' ')"
& $Javac @javacArgs
if ($LASTEXITCODE -ne 0) { throw "javac failed with exit code $LASTEXITCODE" }

$classes = @(Get-ChildItem -LiteralPath $Out -Recurse -Filter "*.class" -File | Sort-Object FullName)
if ($classes.Count -eq 0) { throw "javac produced no class files" }

$bad = 0
$outPrefixLen = (Resolve-Path -LiteralPath $Out).Path.Length + 1
foreach ($c in $classes) {
    $bytes = [System.IO.File]::ReadAllBytes($c.FullName)
    $major = ([int]$bytes[6] -shl 8) -bor [int]$bytes[7]
    $minor = ([int]$bytes[4] -shl 8) -bor [int]$bytes[5]
    $verdict = if ($major -eq 52) { "OK" } else { "BAD"; $bad++ }
    $rel = $c.FullName.Substring($outPrefixLen)
    Write-Host ("{0,-34} {1,6} bytes  major {2} (minor {3})  {4}" -f $rel, $c.Length, $major, $minor, $verdict)
}
if ($bad -gt 0) { throw "$bad class file(s) are not major version 52" }

if ($Signatures) {
    $inline = @($classes | Where-Object { $_.Name -eq "OjbsHelper.class" -or $_.Name -eq "OjbsScreen.class" } | ForEach-Object { $_.FullName })
    if ($inline.Count -gt 0) {
        & $Javap -p -cp $Out @inline
        if ($LASTEXITCODE -ne 0) { throw "javap failed with exit code $LASTEXITCODE" }
    }
}

Write-Host "OK: $($classes.Count) class file(s), all major 52 (Java 8). Output: $Out"
