param(
    [string]$Dir = "$env:TEMP\lunar-re",
    [string]$Out = "$env:TEMP\lunar-strings.txt"
)
$ErrorActionPreference = 'Stop'
if (-not (Test-Path $Dir)) { throw "class dir not found: $Dir (run extract.ps1 first)" }
$writer = [IO.StreamWriter]::new($Out, $false, [Text.UTF8Encoding]::new($false))
try {
    foreach ($file in (Get-ChildItem $Dir -Recurse -Filter *.class)) {
        $rel = $file.FullName.Substring($Dir.Length + 1)
        $bin = [IO.File]::ReadAllBytes($file.FullName)
        $txt = [Text.Encoding]::Latin1.GetString($bin) -replace '[^\x20-\x7E]+', "`n"
        foreach ($line in ($txt -split "`n")) {
            if ($line.Length -ge 4) { $writer.WriteLine("$rel`t$line") }
        }
    }
}
finally { $writer.Dispose() }
$size = (Get-Item $Out).Length
Write-Output "strings index: $Out ($size bytes)"
