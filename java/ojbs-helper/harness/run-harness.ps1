<#
.SYNOPSIS
    Compiles and runs the headless HUD harness against the real 1.8.9 jar.

.DESCRIPTION
    The helper classes must already be built (build.ps1). The harness compiles its
    recording stubs (GL11, EXTFramebufferObject, BufferUtils, Keyboard, Mouse, avn) and
    HudHarness.java, then runs with the stub directory FIRST on the classpath so the
    stubs shadow the real LWJGL/game classes at runtime. Extra positional arguments are
    forwarded to HudHarness (e.g. `--dump <dir>`).

.EXAMPLE
    powershell -ExecutionPolicy Bypass -File harness/run-harness.ps1
    powershell -ExecutionPolicy Bypass -File harness/run-harness.ps1 --dump out/dump
#>
param(
    [string]$Javac = "C:\Users\jpzan\tools\jdk-21.0.12.1+1\bin\javac.exe",
    [string]$Java = "C:\Users\jpzan\tools\jdk-21.0.12.1+1\bin\java.exe",
    [string]$ClientJar = (Join-Path $env:APPDATA ".minecraft\versions\1.8.9\1.8.9.jar"),
    [string]$LwjglJar = (Join-Path $env:APPDATA ".minecraft\libraries\org\lwjgl\lwjgl\lwjgl\2.9.4-nightly-20150209\lwjgl-2.9.4-nightly-20150209.jar"),
    [string]$GuavaJar = (Join-Path $env:APPDATA ".minecraft\libraries\com\google\guava\guava\17.0\guava-17.0.jar"),
    [Parameter(ValueFromRemainingArguments = $true)]
    [string[]]$HarnessArgs = @()
)

Set-StrictMode -Version Latest
$ErrorActionPreference = "Stop"

$root = Split-Path -Parent $PSScriptRoot
$out = Join-Path $PSScriptRoot "out"
$stubOut = Join-Path $out "stub"
$classOut = Join-Path $out "classes"
$helperOut = Join-Path $root "out"

if (-not (Test-Path -LiteralPath (Join-Path $helperOut "OjbsHelper.class"))) {
    throw "helper classes missing: run java/ojbs-helper/build.ps1 first"
}
foreach ($p in @($ClientJar, $LwjglJar, $GuavaJar)) {
    if (-not (Test-Path -LiteralPath $p)) { throw "Required jar not found: $p" }
}

Remove-Item -LiteralPath $out -Recurse -Force -ErrorAction SilentlyContinue
New-Item -ItemType Directory -Path $stubOut, $classOut -Force | Out-Null

# The helper and the harness mix unsigned classes with the signed client jar in the
# default package, and the JVM refuses a package with two signer sets. LWJGL also seals
# org.lwjgl.*, which blocks the recording stubs. Run against copies with META-INF
# (signatures, digests and sealing) dropped and every class kept.
Add-Type -AssemblyName System.IO.Compression.FileSystem
function Copy-JarWithoutMetaInf([string] $sourcePath, [string] $targetPath) {
    $source = [System.IO.Compression.ZipFile]::OpenRead($sourcePath)
    try {
        $target = [System.IO.Compression.ZipFile]::Open($targetPath, [System.IO.Compression.ZipArchiveMode]::Create)
        try {
            foreach ($entry in $source.Entries) {
                if ($entry.FullName.StartsWith("META-INF/")) { continue }
                $dest = $target.CreateEntry($entry.FullName)
                $in = $entry.Open()
                try {
                    $outStream = $dest.Open()
                    try { $in.CopyTo($outStream) } finally { $outStream.Dispose() }
                } finally { $in.Dispose() }
            }
        } finally { $target.Dispose() }
    } finally { $source.Dispose() }
}
$unsignedJar = Join-Path $out "1.8.9-unsigned.jar"
Copy-JarWithoutMetaInf $ClientJar $unsignedJar
$unsealedLwjgl = Join-Path $out "lwjgl-unsealed.jar"
Copy-JarWithoutMetaInf $LwjglJar $unsealedLwjgl

$stubs = @(Get-ChildItem -LiteralPath (Join-Path $PSScriptRoot "stub") -Recurse -Filter "*.java" -File |
    Sort-Object FullName | ForEach-Object { $_.FullName })
# Vanilla 1.8.9 runtime dependencies the fake Minecraft/World classes link against.
$libRoot = Join-Path $env:APPDATA ".minecraft\libraries"
$deps = @(
    (Join-Path $libRoot "com\google\code\gson\gson\2.2.4\gson-2.2.4.jar"),
    (Join-Path $libRoot "com\mojang\authlib\1.5.21\authlib-1.5.21.jar"),
    (Join-Path $libRoot "org\apache\commons\commons-lang3\3.3.2\commons-lang3-3.3.2.jar"),
    (Join-Path $libRoot "org\apache\commons\commons-compress\1.8.1\commons-compress-1.8.1.jar"),
    (Join-Path $libRoot "commons-io\commons-io\2.4\commons-io-2.4.jar"),
    (Join-Path $libRoot "commons-codec\commons-codec\1.9\commons-codec-1.9.jar"),
    (Join-Path $libRoot "org\apache\httpcomponents\httpclient\4.3.3\httpclient-4.3.3.jar"),
    (Join-Path $libRoot "org\apache\httpcomponents\httpcore\4.3.2\httpcore-4.3.2.jar"),
    (Join-Path $libRoot "org\apache\logging\log4j\log4j-api\2.0-beta9\log4j-api-2.0-beta9.jar"),
    (Join-Path $libRoot "org\apache\logging\log4j\log4j-core\2.0-beta9\log4j-core-2.0-beta9.jar"),
    (Join-Path $libRoot "com\ibm\icu\icu4j-core-mojang\51.2\icu4j-core-mojang-51.2.jar"),
    (Join-Path $libRoot "io\netty\netty-all\4.0.23.Final\netty-all-4.0.23.Final.jar"),
    $GuavaJar
)
$deps = @($deps | Where-Object { Test-Path -LiteralPath $_ })
$runtime = "$stubOut;$classOut;$helperOut;$unsignedJar;$unsealedLwjgl;" + ($deps -join ";")

# Stubs compile alone against the client classes with only the JDK.
& $Javac --release 8 -encoding UTF-8 -Xlint:-options -cp $unsignedJar -d $stubOut @stubs
if ($LASTEXITCODE -ne 0) { throw "stub javac failed with exit code $LASTEXITCODE" }

# The harness compiles with the stub classes first so org.lwjgl resolves to the stubs.
$harness = @(Get-ChildItem -LiteralPath $PSScriptRoot -Filter "*.java" -File |
    Sort-Object FullName | ForEach-Object { $_.FullName })
& $Javac --release 8 -encoding UTF-8 -Xlint:-options -cp $runtime -d $classOut @harness
if ($LASTEXITCODE -ne 0) { throw "harness javac failed with exit code $LASTEXITCODE" }

& $Java -cp $runtime HudHarness @HarnessArgs
exit $LASTEXITCODE
