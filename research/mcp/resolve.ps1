param(
    [Parameter(Mandatory = $true, Position = 0)][string]$Class,
    [Parameter(Position = 1)][string]$Member = ""
)

# Resolve obfuscated 1.8.9 names to SRG + MCP readable names using MCP stable_22 mappings
# (`methods.csv`, `fields.csv`) joined with ForgeGradle's `joined.srg` (obfuscated -> SRG).
# Examples:
#   .\research\mcp\resolve.ps1 ave
#   .\research\mcp\resolve.ps1 ave h
#   .\research\mcp\resolve.ps1 bcy a

$ErrorActionPreference = "Stop"
$root = Split-Path -Parent $MyInvocation.MyCommand.Path
$fields = @{}
Import-Csv (Join-Path $root "mcp_stable-22-1.8.9\fields.csv") | ForEach-Object { $fields[$_.searge] = $_.name }
$methods = @{}
Import-Csv (Join-Path $root "mcp_stable-22-1.8.9\methods.csv") | ForEach-Object { $methods[$_.searge] = $_.name }

$lines = Get-Content (Join-Path $root "1.8.9\joined.srg")
$classMap = @{}
foreach ($l in $lines) {
    if ($l.StartsWith("CL: ")) {
        $p = $l.Substring(4).Split(" ")
        $classMap[$p[0]] = $p[1]
    }
}
$namedClass = if ($classMap.ContainsKey($Class)) { $classMap[$Class] } else { "(unknown class)" }
Write-Output "CLASS  $Class  ->  $namedClass"

$found = 0
foreach ($l in $lines) {
    if ($l.StartsWith("FD: ")) {
        $p = $l.Substring(4).Split(" ")
        $pair = $p[0] -split "/", 2
        if ($pair.Count -eq 2 -and $pair[0] -eq $Class -and ($Member -eq "" -or $pair[1] -eq $Member)) {
            $searge = ($p[1] -split "/")[-1]
            $name = if ($fields.ContainsKey($searge)) { $fields[$searge] } else { "" }
            Write-Output ("FIELD   {0}/{1}  ->  {2}  MCP={3}" -f $pair[0], $pair[1], $searge, $name)
            $found++
        }
    }
    elseif ($l.StartsWith("MD: ")) {
        $p = $l.Substring(4).Split(" ")
        if ($p.Count -lt 4) { continue }
        $pair = $p[0] -split "/", 2
        if ($pair.Count -eq 2 -and $pair[0] -eq $Class -and ($Member -eq "" -or $pair[1] -eq $Member)) {
            $searge = ($p[2] -split "/")[-1]
            $name = if ($methods.ContainsKey($searge)) { $methods[$searge] } else { "" }
            Write-Output ("METHOD  {0}/{1}{2}  ->  {3}{2}  MCP={4}" -f $pair[0], $pair[1], $p[1], $searge, $name)
            $found++
        }
    }
}
if ($found -eq 0) {
    Write-Output "(no field/method entries matched; pass a member name or empty for all)"
}
