param(
    [Parameter(Mandatory = $true)][string]$Jar,
    [Parameter(Mandatory = $true)][string]$Mappings,
    [Parameter(Mandatory = $true)][string]$Out,
    [ValidateSet('srg', 'tsrg', 'tiny')][string]$Format = 'srg',
    [string]$From = 'obf',
    [string]$To = 'named',
    [string]$Java = "$env:USERPROFILE\.lunarclient\jre\c4515e204454410ef90d7ae04b36057d35ca66f7\zulu17.70.201-ca-jre17.0.21.1-win_x64\bin\java.exe",
    [string]$ToolsDir = "$env:TEMP\lunar-tools"
)
$ErrorActionPreference = 'Stop'
foreach ($p in @($Jar, $Mappings)) { if (-not (Test-Path $p)) { throw "not found: $p" } }
if (-not (Test-Path $Java)) {
    $Java = (Get-Command java -ErrorAction SilentlyContinue).Source
    if (-not $Java) { throw "java not found (pass -Java <exe>)" }
}
New-Item -ItemType Directory -Force $ToolsDir | Out-Null

function Get-Tool([string]$Url, [string]$Path) {
    if (-not (Test-Path $Path)) {
        Write-Output "downloading $(Split-Path $Path -Leaf)"
        Invoke-WebRequest -UseBasicParsing -Uri $Url -OutFile $Path -TimeoutSec 180
    }
    return $Path
}

switch ($Format) {
    { $_ -in 'srg', 'tsrg' } {
        $jar = Get-Tool 'https://repo1.maven.org/maven2/net/md-5/SpecialSource/1.11.4/SpecialSource-1.11.4-shaded.jar' "$ToolsDir\SpecialSource.jar"
        & $Java -jar $jar --in-jar $Jar --out-jar $Out --srg-in $Mappings
    }
    'tiny' {
        $jar = Get-Tool 'https://maven.fabricmc.net/net/fabricmc/tiny-remapper/0.10.4/tiny-remapper-0.10.4-fat.jar' "$ToolsDir\tiny-remapper.jar"
        & $Java -jar $jar --input-file $Jar --output-file $Out --maps-file $Mappings $From $To
    }
}
if ($LASTEXITCODE -ne 0) { throw "remap exited $LASTEXITCODE" }
Write-Output "remapped -> $Out"
