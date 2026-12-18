param(
    [Parameter(Mandatory = $true)][string]$InJar,
    [string]$OutJar,
    [Parameter(Mandatory = $true)][string]$DeobfJar,
    [string]$Transformer,
    [switch]$Detect,
    [string]$Java = "$env:USERPROFILE\.lunarclient\jre\c4515e204454410ef90d7ae04b36057d35ca66f7\zulu17.70.201-ca-jre17.0.21.1-win_x64\bin\java.exe"
)
$ErrorActionPreference = 'Stop'
if (-not (Test-Path $InJar)) { throw "input jar not found: $InJar" }
if (-not (Test-Path $DeobfJar)) { throw "deobfuscator jar not found: $DeobfJar (build it from github.com/java-deobfuscator/deobfuscator with Gradle shadowJar)" }
if (-not (Test-Path $Java)) {
    $Java = (Get-Command java -ErrorAction SilentlyContinue).Source
    if (-not $Java) { throw "java not found (pass -Java <exe>)" }
}
if ($Detect) {
    & $Java -jar $DeobfJar --detect $InJar
    exit $LASTEXITCODE
}
if (-not $OutJar) { throw "-OutJar is required unless -Detect" }
if (-not $Transformer) { throw "-Transformer is required unless -Detect" }
& $Java -jar $DeobfJar $InJar $OutJar $Transformer
if ($LASTEXITCODE -ne 0) { throw "deobfuscation exited $LASTEXITCODE" }
Write-Output "deobfuscated -> $OutJar ($Transformer)"
