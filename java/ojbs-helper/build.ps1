<#
.SYNOPSIS
    Compiles the ojbs in-game Java helper (default package plus ojbs.*, Java 8 target /
    major 52) against the real 1.8.9 obfuscated client jar, LWJGL 2.9.4 and Netty, then
    verifies every emitted class file is major version 52.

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
    # ojbs.Hooks declares the Netty ChannelHandlerContext parameter of ek#channelActive.
    [string]$NettyJar = (Join-Path $env:APPDATA ".minecraft\libraries\io\netty\netty-all\4.0.23.Final\netty-all-4.0.23.Final.jar"),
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

foreach ($p in @($ClientJar, $LwjglJar, $GuavaJar, $NettyJar)) {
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

$classpath = "$ClientJar;$LwjglJar;$GuavaJar;$NettyJar"
$javacArgs = @("--release", "8", "-encoding", "UTF-8", "-Xlint:-options", "-cp", $classpath, "-d", $Out) + ($sources | ForEach-Object { $_.FullName })

Write-Host "javac $($javacArgs -join ' ')"
& $Javac @javacArgs
if ($LASTEXITCODE -ne 0) { throw "javac failed with exit code $LASTEXITCODE" }

# Hooks.java lives in the unnamed package (Java forbids a named package from referencing
# 1.8.9's unnamed-package classes), so its class file is relocated to ojbs/Hooks.class:
# append a Utf8 "ojbs/Hooks" entry, point this_class at it and keep every descriptor, which
# already names the 1.8.9 types by their unchanged internal names.
$hooksSource = Join-Path $Out "Hooks.class"
if (Test-Path -LiteralPath $hooksSource) {
    $hooksDir = Join-Path $Out "ojbs"
    New-Item -ItemType Directory -Path $hooksDir -Force | Out-Null
    $bytes = [System.IO.File]::ReadAllBytes($hooksSource)
    $cpCount = ([int]$bytes[8] -shl 8) -bor [int]$bytes[9]
    $pos = 10
    for ($i = 1; $i -lt $cpCount; $i++) {
        $tag = [int]$bytes[$pos]
        $pos++
        switch ($tag) {
            1  { $len = ([int]$bytes[$pos] -shl 8) -bor [int]$bytes[$pos + 1]; $pos += 2 + $len }
            3  { $pos += 4 }
            4  { $pos += 4 }
            5  { $pos += 8; $i++ }
            6  { $pos += 8; $i++ }
            7  { $pos += 2 }
            8  { $pos += 2 }
            9  { $pos += 4 }
            10 { $pos += 4 }
            11 { $pos += 4 }
            12 { $pos += 4 }
            15 { $pos += 3 }
            16 { $pos += 2 }
            17 { $pos += 4 }
            18 { $pos += 4 }
            19 { $pos += 2 }
            20 { $pos += 2 }
            default { throw "Hooks.class: unsupported constant pool tag $tag at entry $i" }
        }
    }
    $nameBytes = [System.Text.Encoding]::UTF8.GetBytes("ojbs/Hooks")
    # Two entries: Utf8 "ojbs/Hooks" at $cpCount, Class pointing at it at $cpCount + 1.
    $extra = New-Object byte[] (6 + $nameBytes.Length)
    $extra[0] = 1
    $extra[1] = [byte](($nameBytes.Length -shr 8) -band 0xFF)
    $extra[2] = [byte]($nameBytes.Length -band 0xFF)
    [Array]::Copy($nameBytes, 0, $extra, 3, $nameBytes.Length)
    $extra[3 + $nameBytes.Length] = 7
    $extra[4 + $nameBytes.Length] = [byte](($cpCount -shr 8) -band 0xFF)
    $extra[5 + $nameBytes.Length] = [byte]($cpCount -band 0xFF)
    $tail = $bytes.Length - $pos
    $patched = New-Object byte[] ($pos + $extra.Length + $tail)
    [Array]::Copy($bytes, 0, $patched, 0, $pos)
    [Array]::Copy($extra, 0, $patched, $pos, $extra.Length)
    [Array]::Copy($bytes, $pos, $patched, $pos + $extra.Length, $tail)
    $newCount = $cpCount + 2
    $patched[8] = [byte](($newCount -shr 8) -band 0xFF)
    $patched[9] = [byte]($newCount -band 0xFF)
    # The old pool end ($pos) now starts after the appended entries; this_class follows
    # access_flags and points at the new Class entry.
    $thisClassAt = $pos + $extra.Length + 2
    $thisClass = $cpCount + 1
    $patched[$thisClassAt] = [byte](($thisClass -shr 8) -band 0xFF)
    $patched[$thisClassAt + 1] = [byte]($thisClass -band 0xFF)
    [System.IO.File]::WriteAllBytes((Join-Path $hooksDir "Hooks.class"), $patched)
    Remove-Item -LiteralPath $hooksSource -Force
}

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

# The embedded set the agent and packaging lists expect: the helper trio, the boot shim pair
# and the Lunar patch-rule callback host.
$expected = @(
    "OjbsHelper.class",
    "OjbsScreen.class",
    "OjbsWorld.class",
    "ojbs\ingame\Boot.class",
    "ojbs\ingame\Boot`$ByteLoader.class",
    "ojbs\Hooks.class"
)
$produced = @($classes | ForEach-Object { $_.FullName.Substring($outPrefixLen) })
$missing = @($expected | Where-Object { $produced -notcontains $_ })
if ($missing.Count -gt 0) { throw "expected class file(s) missing: $($missing -join ', ')" }

if ($Signatures) {
    $inline = @($classes | Where-Object { $_.Name -eq "OjbsHelper.class" -or $_.Name -eq "OjbsWorld.class" } | ForEach-Object { $_.FullName })
    if ($inline.Count -gt 0) {
        & $Javap -p -cp $Out @inline
        if ($LASTEXITCODE -ne 0) { throw "javap failed with exit code $LASTEXITCODE" }
    }
}

Write-Host "OK: $($classes.Count) class file(s), all major 52 (Java 8). Output: $Out"
