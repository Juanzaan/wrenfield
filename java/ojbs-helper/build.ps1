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
# 1.8.9's unnamed-package classes), so its class file is relocated to ojbs/Hooks.class.
# The relocation rewrites the class's own name inside the constant pool: the Utf8 named by
# this_class's Class entry becomes "ojbs/Hooks" (this_class and every self field/method
# reference share that Class entry, so all of them resolve after relocation), and any Utf8
# descriptor that embeds the old name ("LHooks;") is rewritten too. Rewriting in place keeps
# every constant-pool index stable; only the pool's byte length changes, so the file is
# re-emitted from the parsed entries instead of patched at fixed offsets.
$hooksSource = Join-Path $Out "Hooks.class"
if (Test-Path -LiteralPath $hooksSource) {
    $hooksDir = Join-Path $Out "ojbs"
    New-Item -ItemType Directory -Path $hooksDir -Force | Out-Null

    $bytes = [System.IO.File]::ReadAllBytes($hooksSource)
    $cpCount = ([int]$bytes[8] -shl 8) -bor [int]$bytes[9]
    $fixedSizes = @{ 3 = 4; 4 = 4; 7 = 2; 8 = 2; 9 = 4; 10 = 4; 11 = 4; 12 = 4; 15 = 3; 16 = 2; 17 = 4; 18 = 4; 19 = 2; 20 = 2 }

    # One list element per constant-pool slot: Utf8 keeps its content, every other entry its
    # raw bytes, and the second slot of a long/double is a Tag = 0 placeholder.
    $entries = New-Object System.Collections.Generic.List[hashtable]
    $pos = 10
    $i = 1
    while ($i -lt $cpCount) {
        $start = $pos
        $tag = [int]$bytes[$pos]
        $pos++
        if ($tag -eq 1) {
            $len = ([int]$bytes[$pos] -shl 8) -bor [int]$bytes[$pos + 1]
            $pos += 2
            $content = New-Object byte[] $len
            [Array]::Copy($bytes, $pos, $content, 0, $len)
            $pos += $len
            $entries.Add(@{ Tag = 1; Content = $content })
        } elseif ($tag -eq 5 -or $tag -eq 6) {
            $raw = New-Object byte[] 9
            [Array]::Copy($bytes, $start, $raw, 0, 9)
            $pos += 8
            $entries.Add(@{ Tag = $tag; Raw = $raw })
            $entries.Add(@{ Tag = 0 })
            $i++
        } elseif ($fixedSizes.ContainsKey($tag)) {
            $rawLen = 1 + [int]$fixedSizes[$tag]
            $raw = New-Object byte[] $rawLen
            [Array]::Copy($bytes, $start, $raw, 0, $rawLen)
            $pos += $rawLen - 1
            $entries.Add(@{ Tag = $tag; Raw = $raw })
        } else {
            throw "Hooks.class: unsupported constant pool tag $tag at entry $i"
        }
        $i++
    }

    # this_class is a Class entry; its name_index is the Utf8 we relocate.
    $thisClass = ([int]$bytes[$pos + 2] -shl 8) -bor [int]$bytes[$pos + 3]
    $thisEntry = $entries[$thisClass - 1]
    if ($thisEntry.Tag -ne 7) { throw "Hooks.class: this_class $thisClass is not a Class entry" }
    $nameIndex = ([int]$thisEntry.Raw[1] -shl 8) -bor [int]$thisEntry.Raw[2]
    $nameEntry = $entries[$nameIndex - 1]
    if ($nameEntry.Tag -ne 1) { throw "Hooks.class: this_class name_index $nameIndex is not Utf8" }
    for ($e = 0; $e -lt $entries.Count; $e++) {
        $entry = $entries[$e]
        if ($entry.Tag -eq 8 -and ((([int]$entry.Raw[1] -shl 8) -bor [int]$entry.Raw[2]) -eq $nameIndex)) {
            throw "Hooks.class: Utf8 $nameIndex is also a String constant; refusing to rewrite it"
        }
    }
    $nameEntry.Content = [System.Text.Encoding]::UTF8.GetBytes("ojbs/Hooks")

    # Descriptor Utf8s that embed the old class name, e.g. (LHooks;)V or [LHooks;.
    for ($e = 0; $e -lt $entries.Count; $e++) {
        $entry = $entries[$e]
        if ($entry.Tag -ne 1 -or ($e + 1) -eq $nameIndex) { continue }
        $text = [System.Text.Encoding]::UTF8.GetString($entry.Content)
        if ($text.Contains("LHooks;")) {
            $entry.Content = [System.Text.Encoding]::UTF8.GetBytes($text.Replace("LHooks;", "Lojbs/Hooks;"))
        }
    }

    $pool = New-Object System.Collections.Generic.List[byte]
    foreach ($entry in $entries) {
        if ($entry.Tag -eq 1) {
            $pool.Add([byte]1)
            $pool.Add([byte](($entry.Content.Length -shr 8) -band 0xFF))
            $pool.Add([byte]($entry.Content.Length -band 0xFF))
            $pool.AddRange($entry.Content)
        } elseif ($entry.Tag -ne 0) {
            $pool.AddRange($entry.Raw)
        }
    }

    $tailLength = $bytes.Length - $pos
    $patched = New-Object byte[] (10 + $pool.Count + $tailLength)
    # magic, minor/major version, constant_pool_count are unchanged: same slots, same count.
    [Array]::Copy($bytes, 0, $patched, 0, 10)
    [Array]::Copy($pool.ToArray(), 0, $patched, 10, $pool.Count)
    [Array]::Copy($bytes, $pos, $patched, 10 + $pool.Count, $tailLength)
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
