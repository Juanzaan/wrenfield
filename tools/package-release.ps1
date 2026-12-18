<#
.SYNOPSIS
    Build a repeatable ojbs release artifact: payload, staged install tree, zip and update manifest.

.DESCRIPTION
    Builds the release workspace, stages the payload the installer expects
    (see crates/ojbs-launch/src/packaging.rs), runs `ojbs-launch install` into a
    staging install dir, zips the result and writes update-manifest.json with the
    schema from crates/ojbs-launch/src/updater.rs.

    Output (default %TEMP%\ojbs-release):
        <version>\payload\          installer payload root
        <version>\install\          staged install tree (the zip's contents)
        ojbs-<version>.zip          release artifact
        update-manifest.json        UpdateManifest { version, min_version, files[] }

.PARAMETER DryRun
    Print the plan and the files that would be staged; touch nothing.

.PARAMETER Version
    Release version. Defaults to [workspace.package] version in the root Cargo.toml.

.PARAMETER MinVersion
    Oldest install the manifest may update. Defaults to the release version.

.PARAMETER OutDir
    Output root. Defaults to $env:TEMP\ojbs-release.

.PARAMETER SkipBuild
    Reuse target\release as-is (the binaries must already exist).

.EXAMPLE
    powershell -ExecutionPolicy Bypass -File tools\package-release.ps1

.EXAMPLE
    powershell -ExecutionPolicy Bypass -File tools\package-release.ps1 -DryRun
#>
[CmdletBinding()]
param(
    [switch]$DryRun,
    [string]$Version,
    [string]$MinVersion,
    [string]$OutDir = (Join-Path $env:TEMP 'ojbs-release'),
    [switch]$SkipBuild
)

$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest

$RepoRoot = Split-Path -Parent $PSScriptRoot
$TargetDir = Join-Path $RepoRoot 'target\release'

# Release binaries: target\release name -> install tree name (packaging::BIN_FILES).
$BinFiles = [ordered]@{
    'ojbs-launch.exe'     = 'ojbs-launch.exe'
    'ojbs-launch-gui.exe' = 'ojbs-launch-gui.exe'
    'ojbs_agent.dll'      = 'ojbs_agent.dll'
    'ojbs-hud.exe'        = 'ojbs-hud.exe'
    'ojbs-accounts.exe'   = 'ojbs-accounts.exe'
    'ojbs-cosmetics.exe'  = 'ojbs-cosmetics.exe'
    'ojbs-decomp.exe'     = 'ojbs-decomp.exe'
}

# Source trees copied verbatim into the payload.
$HelperSource = Join-Path $RepoRoot 'java\ojbs-helper\out'
$LunarUiSource = Join-Path $RepoRoot 'crates\ojbs-launch\assets\lunar-ui'
$ConfigTemplateSource = Join-Path $RepoRoot 'config'

# Install-tree entries kept out of the update manifest: the marker is written by the
# installer, the config is user data (packaging never overwrites it).
$ManifestExcludes = @('installation.json', 'config/launcher.json')

function Step([string]$Message) {
    Write-Host "==> $Message" -ForegroundColor Cyan
}

function Info([string]$Message) {
    Write-Host "    $Message"
}

function Fail([string]$Message) {
    throw "package-release: $Message"
}

function Get-WorkspaceVersion {
    $cargoToml = Join-Path $RepoRoot 'Cargo.toml'
    if (-not (Test-Path -LiteralPath $cargoToml)) { Fail "missing $cargoToml" }
    $inWorkspacePackage = $false
    foreach ($line in Get-Content -LiteralPath $cargoToml) {
        $trimmed = $line.Trim()
        if ($trimmed -match '^\[(.+)\]$') {
            $inWorkspacePackage = ($Matches[1] -eq 'workspace.package')
            continue
        }
        if ($inWorkspacePackage -and $trimmed -match '^version\s*=\s*"([^"]+)"') {
            return $Matches[1]
        }
    }
    Fail 'no version under [workspace.package] in the root Cargo.toml'
}

function Copy-Tree([string]$Source, [string]$Dest) {
    if (-not (Test-Path -LiteralPath $Source)) { Fail "missing source tree $Source" }
    Copy-Item -LiteralPath $Source -Destination $Dest -Recurse -Force
}

function Get-PayloadPlan {
    $plan = New-Object System.Collections.Generic.List[string]
    foreach ($name in $BinFiles.Keys) {
        $plan.Add("bin/$name (from target\release\$name)")
    }
    $plan.Add('java/ojbs-helper/out/** -> payload (package tree kept, read by install)')
    $plan.Add('assets/lunar-ui/** -> payload')
    $plan.Add('config/*.json templates -> payload\config (only when present)')
    return $plan
}

function Write-Manifest([string]$InstallDir, [string]$ManifestPath, [string]$ReleaseVersion, [string]$MinimumVersion) {
    $installFull = (Resolve-Path -LiteralPath $InstallDir).Path
    $entries = New-Object System.Collections.Generic.List[object]
    $files = Get-ChildItem -LiteralPath $installFull -Recurse -File | Sort-Object FullName
    foreach ($file in $files) {
        $relative = $file.FullName.Substring($installFull.Length).TrimStart('\', '/').Replace('\', '/')
        if ($ManifestExcludes -contains $relative) { continue }
        $hash = Get-FileHash -LiteralPath $file.FullName -Algorithm SHA256
        $entries.Add([ordered]@{
            path   = $relative
            sha256 = $hash.Hash.ToLowerInvariant()
            size   = [int64]$file.Length
        })
    }
    $manifest = [ordered]@{
        version     = $ReleaseVersion
        min_version = $MinimumVersion
        files       = $entries
    }
    $json = $manifest | ConvertTo-Json -Depth 6
    # serde_json rejects a BOM, so write UTF-8 without one.
    [System.IO.File]::WriteAllText($ManifestPath, $json, (New-Object System.Text.UTF8Encoding($false)))
    return $entries.Count
}

# ---------------------------------------------------------------------------------------------
# Plan
# ---------------------------------------------------------------------------------------------
if (-not $Version) { $Version = Get-WorkspaceVersion }
if (-not $MinVersion) { $MinVersion = $Version }

$StageRoot = Join-Path $OutDir $Version
$PayloadDir = Join-Path $StageRoot 'payload'
$InstallDir = Join-Path $StageRoot 'install'
$ZipPath = Join-Path $OutDir ("ojbs-{0}.zip" -f $Version)
$ManifestPath = Join-Path $OutDir 'update-manifest.json'
$LaunchExe = Join-Path $PayloadDir 'bin\ojbs-launch.exe'

Step "release $Version (min_version $MinVersion)"
Info "repo      $RepoRoot"
Info "stage     $StageRoot"
Info "artifact  $ZipPath"
Info "manifest  $ManifestPath"

$planned = Get-PayloadPlan
foreach ($entry in $planned) { Info $entry }

if ($DryRun) {
    Step 'dry run: nothing built, staged or written'
    return
}

# ---------------------------------------------------------------------------------------------
# Build
# ---------------------------------------------------------------------------------------------
if ($SkipBuild) {
    Step 'build skipped (-SkipBuild): reusing target\release'
} else {
    Step 'cargo build --release --workspace --offline'
    Push-Location $RepoRoot
    try {
        & cargo build --release --workspace --offline
        if ($LASTEXITCODE -ne 0) { Fail "cargo build failed with exit code $LASTEXITCODE" }
    } finally {
        Pop-Location
    }
}

foreach ($name in $BinFiles.Keys) {
    $source = Join-Path $TargetDir $name
    if (-not (Test-Path -LiteralPath $source)) { Fail "missing release binary $source" }
}

# ---------------------------------------------------------------------------------------------
# Stage the payload
# ---------------------------------------------------------------------------------------------
Step "staging payload in $PayloadDir"
if (Test-Path -LiteralPath $StageRoot) {
    Info 'removing stale staging'
    Remove-Item -LiteralPath $StageRoot -Recurse -Force
}
New-Item -ItemType Directory -Path (Join-Path $PayloadDir 'bin') -Force | Out-Null
New-Item -ItemType Directory -Path $InstallDir -Force | Out-Null

foreach ($name in $BinFiles.Keys) {
    Copy-Item -LiteralPath (Join-Path $TargetDir $name) -Destination (Join-Path $PayloadDir ('bin\' + $BinFiles[$name])) -Force
    Info "bin/$($BinFiles[$name])"
}

Step 'copying helper classes'
Copy-Tree $HelperSource (Join-Path $PayloadDir 'java\ojbs-helper\out')

Step 'copying Lunar UI assets'
Copy-Tree $LunarUiSource (Join-Path $PayloadDir 'assets\lunar-ui')

if (Test-Path -LiteralPath $ConfigTemplateSource) {
    $templates = Get-ChildItem -LiteralPath $ConfigTemplateSource -File -Filter '*.json'
    if ($templates.Count -gt 0) {
        Step 'copying config templates'
        New-Item -ItemType Directory -Path (Join-Path $PayloadDir 'config') -Force | Out-Null
        foreach ($template in $templates) {
            Copy-Item -LiteralPath $template.FullName -Destination (Join-Path $PayloadDir 'config') -Force
            Info "config/$($template.Name)"
        }
    }
}

# ---------------------------------------------------------------------------------------------
# Install into the staging tree
# ---------------------------------------------------------------------------------------------
Step "ojbs-launch install --dir $InstallDir --from $PayloadDir"
& $LaunchExe install --dir $InstallDir --from $PayloadDir
if ($LASTEXITCODE -ne 0) { Fail "installer failed with exit code $LASTEXITCODE" }

$installText = (& $LaunchExe install --dir $InstallDir --from $PayloadDir --json | Out-String)
if ($LASTEXITCODE -ne 0) { Fail "installer --json failed with exit code $LASTEXITCODE" }
$installReport = $installText | ConvertFrom-Json
if ($installReport.missing -and $installReport.missing.Count -gt 0) {
    Fail ("install tree incomplete, missing: " + ($installReport.missing -join ', '))
}
Info ("install: {0} copied, {1} written, {2} skipped" -f $installReport.copied.Count, $installReport.written.Count, $installReport.skipped.Count)
if ($installReport.skipped -and $installReport.skipped.Count -gt 0) {
    Info ("skipped: " + ($installReport.skipped -join ', '))
}

# ---------------------------------------------------------------------------------------------
# Zip
# ---------------------------------------------------------------------------------------------
Step "compressing install tree to $ZipPath"
New-Item -ItemType Directory -Path $OutDir -Force | Out-Null
if (Test-Path -LiteralPath $ZipPath) { Remove-Item -LiteralPath $ZipPath -Force }
Compress-Archive -Path (Join-Path $InstallDir '*') -DestinationPath $ZipPath -CompressionLevel Optimal

# ---------------------------------------------------------------------------------------------
# Update manifest
# ---------------------------------------------------------------------------------------------
Step 'writing update manifest'
$entryCount = Write-Manifest -InstallDir $InstallDir -ManifestPath $ManifestPath -ReleaseVersion $Version -MinimumVersion $MinVersion
Info "update-manifest.json: $entryCount file entries"

# ---------------------------------------------------------------------------------------------
# Report
# ---------------------------------------------------------------------------------------------
$zip = Get-Item -LiteralPath $ZipPath
$payloadFiles = Get-ChildItem -LiteralPath $PayloadDir -Recurse -File
$installFiles = Get-ChildItem -LiteralPath $InstallDir -Recurse -File
$totalBytes = ($installFiles | Measure-Object -Property Length -Sum).Sum

Step 'done'
Info ("zip        {0} ({1:N0} bytes)" -f $zip.FullName, $zip.Length)
Info ("payload    {0} files, {1:N0} bytes" -f $payloadFiles.Count, ($payloadFiles | Measure-Object -Property Length -Sum).Sum)
Info ("install    {0} files, {1:N0} bytes" -f $installFiles.Count, $totalBytes)
Info ("manifest   {0} entries" -f $entryCount)
