param(
    [Parameter(Mandatory = $true)][string]$Input,
    [Parameter(Mandatory = $true)][string]$Out,
    [ValidateSet('vineflower', 'cfr', 'procyon')][string]$Tool = 'vineflower',
    [string]$Java = "$env:USERPROFILE\.lunarclient\jre\c4515e204454410ef90d7ae04b36057d35ca66f7\zulu17.70.201-ca-jre17.0.21.1-win_x64\bin\java.exe",
    [string]$ToolsDir = "$env:TEMP\lunar-tools"
)
$ErrorActionPreference = 'Stop'
if (-not (Test-Path $Java)) {
    $Java = (Get-Command java -ErrorAction SilentlyContinue).Source
    if (-not $Java) { throw "java not found (pass -Java <exe>)" }
}
New-Item -ItemType Directory -Force $ToolsDir | Out-Null
New-Item -ItemType Directory -Force $Out | Out-Null

function Get-Tool([string]$Url, [string]$Path) {
    if (-not (Test-Path $Path)) {
        Write-Output "downloading $(Split-Path $Path -Leaf)"
        Invoke-WebRequest -UseBasicParsing -Uri $Url -OutFile $Path -TimeoutSec 180
    }
    return $Path
}

switch ($Tool) {
    'vineflower' {
        $jar = Get-Tool 'https://repo1.maven.org/maven2/org/vineflower/vineflower/1.11.1/vineflower-1.11.1.jar' "$ToolsDir\vineflower.jar"
        & $Java -jar $jar -dgs=1 -jrt=1 $Input $Out
    }
    'cfr' {
        $jar = Get-Tool 'https://repo1.maven.org/maven2/org/benf/cfr/0.152/cfr-0.152.jar' "$ToolsDir\cfr.jar"
        & $Java -jar $jar $Input --outputdir $Out --comments false
    }
    'procyon' {
        $jar = Get-Tool 'https://repo1.maven.org/maven2/com/strobel/decompiler/decompiler/0.6.0/decompiler-0.6.0.jar' "$ToolsDir\procyon.jar"
        & $Java -jar $jar -o $Out $Input
    }
}
if ($LASTEXITCODE -ne 0) { throw "$Tool exited $LASTEXITCODE" }
$n = (Get-ChildItem $Out -Recurse -Filter *.java -ErrorAction SilentlyContinue).Count
Write-Output "$Tool -> $Out ($n java files)"
