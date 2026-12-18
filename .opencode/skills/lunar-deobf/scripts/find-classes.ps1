param(
    [string]$Dir = "$env:TEMP\lunar-re",
    [Parameter(Mandatory = $true)][string[]]$Needles,
    [int]$Max = 200
)
$ErrorActionPreference = 'Stop'
if (-not (Test-Path $Dir)) { throw "class dir not found: $Dir (run extract.ps1 first)" }
$hits = Get-ChildItem $Dir -Recurse -Filter *.class |
    Select-String -Pattern $Needles -List -Encoding Default |
    Select-Object -ExpandProperty Path -Unique
Write-Output "needles: $($Needles -join ', ')"
Write-Output "hits: $($hits.Count) (showing up to $Max)"
$hits | Select-Object -First $Max | ForEach-Object { $_.Substring($Dir.Length + 1) }
