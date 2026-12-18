<#
.SYNOPSIS
    Register (or remove) the per-user `ojbs://` URL protocol for the launcher.

.DESCRIPTION
    Writes HKCU\Software\Classes\ojbs with the `URL Protocol` marker and
    shell\open\command pointing at the launcher GUI plus "%1". Per-user only:
    HKLM is never touched, so no elevation is needed and nothing changes for
    other accounts on the machine.

    The launcher can also register the protocol from its Settings page; this
    script exists for installs that predate that, for scripted setup, and for
    clean removal.

.PARAMETER Launcher
    Launcher executable that receives the URL. Defaults to the first of
    target\debug\ojbs-launch-gui.exe or target\release\ojbs-launch-gui.exe
    that exists next to this repo.

.PARAMETER Unregister
    Remove HKCU\Software\Classes\ojbs instead of writing it.

.PARAMETER DryRun
    Print the registry values that would be written or removed; touch nothing.

.EXAMPLE
    powershell -ExecutionPolicy Bypass -File tools\register-protocol.ps1

.EXAMPLE
    powershell -ExecutionPolicy Bypass -File tools\register-protocol.ps1 -Launcher "C:\Program Files\ojbs\ojbs-launch-gui.exe"

.EXAMPLE
    powershell -ExecutionPolicy Bypass -File tools\register-protocol.ps1 -Unregister
#>
[CmdletBinding()]
param(
    [string]$Launcher,
    [switch]$Unregister,
    [switch]$DryRun
)

$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest

$RepoRoot = Split-Path -Parent $PSScriptRoot
$ProtocolRoot = 'HKCU:\Software\Classes\ojbs'
$CommandKey = Join-Path $ProtocolRoot 'shell\open\command'
$DisplayKey = 'HKCU:\Software\Classes\ojbs'

function Step([string]$Message) {
    Write-Host "==> $Message" -ForegroundColor Cyan
}

function Info([string]$Message) {
    Write-Host "    $Message"
}

function Fail([string]$Message) {
    throw "register-protocol: $Message"
}

function Get-DefaultLauncher {
    $candidates = @(
        (Join-Path $RepoRoot 'target\debug\ojbs-launch-gui.exe'),
        (Join-Path $RepoRoot 'target\release\ojbs-launch-gui.exe')
    )
    foreach ($candidate in $candidates) {
        if (Test-Path -LiteralPath $candidate) { return (Resolve-Path -LiteralPath $candidate).Path }
    }
    Fail "no ojbs-launch-gui.exe in target\debug or target\release; pass -Launcher <exe>"
}

# Reads one registry value without tripping StrictMode when the key or value is
# absent. The default value is named '' and shows as '(default)' in reg.exe.
function Get-RegValue([string]$Key, [string]$Name) {
    if (-not (Test-Path -LiteralPath $Key)) { return $null }
    return (Get-Item -LiteralPath $Key).GetValue($Name)
}

# Writes only when the current value differs, so re-running is a no-op.
function Set-RegValue([string]$Key, [string]$Name, [string]$Value) {
    $label = if ($Name) { $Name } else { '(default)' }
    $current = Get-RegValue $Key $Name
    if ($current -eq $Value) {
        Info "unchanged  $Key\$label = $Value"
        return
    }
    if ($DryRun) {
        Info "would set  $Key\$label = $Value"
        return
    }
    if (-not (Test-Path -LiteralPath $Key)) { New-Item -Path $Key -Force | Out-Null }
    if ($Name) {
        New-ItemProperty -Path $Key -Name $Name -Value $Value -PropertyType String -Force | Out-Null
    } else {
        Set-Item -LiteralPath $Key -Value $Value
    }
    Info "written    $Key\$label = $Value"
}

# ---------------------------------------------------------------------------------------------
# Unregister
# ---------------------------------------------------------------------------------------------
if ($Unregister) {
    Step "removing $ProtocolRoot"
    if (-not (Test-Path -LiteralPath $ProtocolRoot)) {
        Info 'not registered, nothing to remove'
        return
    }
    if ($DryRun) {
        Info "would remove $ProtocolRoot (and its subkeys)"
        return
    }
    Remove-Item -LiteralPath $ProtocolRoot -Recurse -Force
    Info "removed    $ProtocolRoot"
    return
}

# ---------------------------------------------------------------------------------------------
# Register
# ---------------------------------------------------------------------------------------------
if (-not $Launcher) { $Launcher = Get-DefaultLauncher }
if (-not (Test-Path -LiteralPath $Launcher)) { Fail "launcher not found: $Launcher" }
$Launcher = (Resolve-Path -LiteralPath $Launcher).Path
$Command = '"{0}" "%1"' -f $Launcher

Step "registering ojbs:// for $Launcher"
Set-RegValue $DisplayKey 'URL Protocol' ''
Set-RegValue $CommandKey '' $Command
Set-RegValue $DisplayKey '' 'URL:ojbs Protocol'

if ($DryRun) {
    Step 'dry run: registry untouched'
} else {
    Step 'done'
}
Info 'scope: HKCU only (HKLM is never touched)'
