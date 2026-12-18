<#
.SYNOPSIS
    Regenerate the README status block and docs/status.html from status.json.

.DESCRIPTION
    status.json is the single machine-readable source of truth for project
    progress. This script renders it into:
      - README.md, between <!-- STATUS:BEGIN --> and <!-- STATUS:END -->
      - docs/status.html, a self-contained dashboard (inline CSS/JS, no assets)

    With -Check nothing is written: the README block is regenerated in memory
    and compared with the committed one. Exit code 1 means it is stale.

    .github/workflows/status.yml runs -Check on push, PR and a daily cron.
    A maintainer fixes a failure by running
        powershell -ExecutionPolicy Bypass -File tools\status.ps1
    and committing the regenerated README.md and docs/status.html.

.PARAMETER Check
    Verify the README status block instead of writing files.

.PARAMETER StatusPath
    status.json location (default: repo root).

.PARAMETER ReadmePath
    README.md location (default: repo root).

.PARAMETER HtmlPath
    Dashboard output (default: docs/status.html).

.EXAMPLE
    powershell -ExecutionPolicy Bypass -File tools\status.ps1

.EXAMPLE
    powershell -ExecutionPolicy Bypass -File tools\status.ps1 -Check
#>
[CmdletBinding()]
param(
    [switch]$Check,
    [string]$StatusPath,
    [string]$ReadmePath,
    [string]$HtmlPath
)

$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest

$RepoRoot = Split-Path -Parent $PSScriptRoot
if (-not $StatusPath) { $StatusPath = Join-Path $RepoRoot 'status.json' }
if (-not $ReadmePath) { $ReadmePath = Join-Path $RepoRoot 'README.md' }
if (-not $HtmlPath)   { $HtmlPath   = Join-Path $RepoRoot 'docs\status.html' }

$Utf8NoBom = New-Object System.Text.UTF8Encoding($false)
$Invariant = [System.Globalization.CultureInfo]::InvariantCulture
$FullBlock = [string][char]0x2588
$EmptyBlock = [string][char]0x2591
$BeginMarker = '<!-- STATUS:BEGIN -->'
$EndMarker = '<!-- STATUS:END -->'

function Format-Number {
    param([long]$Value)
    return $Value.ToString('N0', $Invariant)
}

function New-Bar {
    param(
        [int]$Percent,
        [int]$Width = 20
    )
    $p = [Math]::Max(0, [Math]::Min(100, $Percent))
    $filled = [int][Math]::Round($p * $Width / 100.0, [MidpointRounding]::AwayFromZero)
    return ($FullBlock * $filled) + ($EmptyBlock * ($Width - $filled))
}

function Get-StateMark {
    param([string]$State)
    switch ($State) {
        'done'    { return [char]::ConvertFromUtf32(0x2705) }
        'partial' { return [char]::ConvertFromUtf32(0x1F7E1) }
        'planned' { return [char]::ConvertFromUtf32(0x2B1C) }
    }
    throw "status.json: unknown state '$State' (expected done, partial or planned)"
}

function Get-PercentColor {
    param([int]$Percent)
    if ($Percent -ge 90) { return 'brightgreen' }
    if ($Percent -ge 75) { return 'green' }
    if ($Percent -ge 50) { return 'yellow' }
    if ($Percent -ge 25) { return 'orange' }
    return 'red'
}

function ConvertTo-TableCell {
    param([string]$Text)
    if ($null -eq $Text) { return '' }
    return ($Text -replace '\|', '\|' -replace '\r?\n', ' ')
}

function ConvertTo-HtmlText {
    param([string]$Text)
    if ($null -eq $Text) { return '' }
    return $Text.Replace('&', '&amp;').Replace('<', '&lt;').Replace('>', '&gt;').Replace('"', '&quot;')
}

function Assert-Field {
    param($Object, [string]$Name, [string]$Context)
    if (-not ($Object.PSObject.Properties.Name -contains $Name)) {
        throw "status.json: $Context is missing '$Name'"
    }
}

function Test-StatusDocument {
    param($Status)
    foreach ($field in 'schema', 'project', 'version', 'updated', 'method', 'overall', 'areas', 'milestones', 'tests', 'crates', 'lines') {
        Assert-Field $Status $field 'the document'
    }
    foreach ($field in 'percent', 'done', 'partial', 'planned', 'total') {
        Assert-Field $Status.overall $field 'overall'
    }
    if ([int]$Status.overall.percent -lt 0 -or [int]$Status.overall.percent -gt 100) {
        throw 'status.json: overall.percent must be 0..100'
    }
    foreach ($area in $Status.areas) {
        foreach ($field in 'id', 'name', 'percent', 'state', 'note') {
            Assert-Field $area $field "area '$($area.PSObject.Properties['id'].Value)'"
        }
        if ([int]$area.percent -lt 0 -or [int]$area.percent -gt 100) {
            throw "status.json: area '$($area.id)' percent must be 0..100"
        }
        if (@('done', 'partial', 'planned') -notcontains [string]$area.state) {
            throw "status.json: area '$($area.id)' has invalid state '$($area.state)'"
        }
    }
    foreach ($milestone in $Status.milestones) {
        foreach ($field in 'id', 'name', 'done', 'partial', 'planned', 'total', 'percent') {
            Assert-Field $milestone $field 'a milestone'
        }
    }
    Assert-Field $Status.tests 'count' 'tests'
    foreach ($crate in $Status.crates) {
        foreach ($field in 'name', 'lines', 'tests') {
            Assert-Field $crate $field 'a crate entry'
        }
    }
    foreach ($field in 'rust', 'java') {
        Assert-Field $Status.lines $field 'lines'
    }
}

function New-StatusMarkdown {
    param($Status)

    $lines = New-Object System.Collections.Generic.List[string]
    $percent = [int]$Status.overall.percent
    $testCount = [int]$Status.tests.count
    $crateCount = @($Status.crates).Count
    $rustLines = Format-Number ([long]$Status.lines.rust)
    $javaLines = Format-Number ([long]$Status.lines.java)

    $lines.Add('<!-- Generated by tools/status.ps1 from status.json; edit status.json and regenerate. -->')
    $lines.Add('')
    $lines.Add('![Rust](https://img.shields.io/badge/Rust-2021-000000?logo=rust&logoColor=white) ' +
        '![Java 8 helper](https://img.shields.io/badge/Java%208-in--game%20helper-b07219?logo=openjdk&logoColor=white) ' +
        '![Windows](https://img.shields.io/badge/Windows-10%2F11-0078d6?logo=windows&logoColor=white) ' +
        "![tests](https://img.shields.io/badge/tests-$testCount-2ea44f) " +
        "![status](https://img.shields.io/badge/status-$percent%25-$(Get-PercentColor $percent))")
    $lines.Add('')
    $lines.Add("**Overall: $percent%** - $($Status.overall.done) done, $($Status.overall.partial) in progress, $($Status.overall.planned) planned across $($Status.overall.total) tracked ROADMAP items.")
    $lines.Add('')
    $lines.Add('`' + (New-Bar -Percent $percent -Width 28) + '` ' + $percent + '%')
    $lines.Add('')
    $lines.Add('| Area | Progress | State | Note |')
    $lines.Add('|---|---|---|---|')
    foreach ($area in $Status.areas) {
        $p = [int]$area.percent
        $mark = Get-StateMark ([string]$area.state)
        $lines.Add("| $($area.name) | ``$(New-Bar -Percent $p -Width 16)`` $p% | $mark $($area.state) | $(ConvertTo-TableCell $area.note) |")
    }
    $lines.Add('')
    $lines.Add('| Milestone | Done | In progress | Planned | Progress |')
    $lines.Add('|---|---|---|---|---|')
    foreach ($milestone in $Status.milestones) {
        $p = [int]$milestone.percent
        $lines.Add("| $($milestone.name) | $($milestone.done) | $($milestone.partial) | $($milestone.planned) | ``$(New-Bar -Percent $p -Width 12)`` $p% |")
    }
    $lines.Add('')
    $lines.Add("**Tests:** $testCount workspace tests | **Crates:** $crateCount | **Code:** $rustLines Rust lines + $javaLines Java helper lines")
    $lines.Add('')
    $lines.Add('Numbers trace back to [ROADMAP.md](ROADMAP.md) checkboxes, the README test paragraph and the crate tree; [status.json](status.json) records the sources, and the [HTML dashboard](docs/status.html) is generated from the same file.')

    return $lines.ToArray()
}

function New-RingSvg {
    param(
        [int]$Percent,
        [string]$State,
        [string]$Label,
        [switch]$Large
    )
    $p = [Math]::Max(0, [Math]::Min(100, $Percent))
    $rest = 100 - $p
    $sizeClass = if ($Large) { ' ring-lg' } else { '' }
    $safeLabel = ConvertTo-HtmlText $Label
    return ('<svg class="ring{0}" viewBox="0 0 36 36" role="img" aria-label="{1}: {2}%">' +
        '<circle class="ring-bg" cx="18" cy="18" r="15.9155"/>' +
        '<circle class="ring-val s-{3}" cx="18" cy="18" r="15.9155" transform="rotate(-90 18 18)" stroke-dasharray="{2} {4}" stroke-dashoffset="0"/>' +
        '<text x="18" y="20.6" text-anchor="middle">{2}%</text></svg>') -f $sizeClass, $safeLabel, $p, $State, $rest
}

function New-StatusHtml {
    param($Status)

    $percent = [int]$Status.overall.percent
    $version = ConvertTo-HtmlText ([string]$Status.version)
    $updated = ConvertTo-HtmlText ([string]$Status.updated)
    $method = ConvertTo-HtmlText ([string]$Status.method)
    $done = [int]$Status.overall.done
    $partial = [int]$Status.overall.partial
    $planned = [int]$Status.overall.planned
    $total = [int]$Status.overall.total
    $testCount = Format-Number ([long]$Status.tests.count)
    $rustLines = Format-Number ([long]$Status.lines.rust)
    $javaLines = Format-Number ([long]$Status.lines.java)
    $crateCount = @($Status.crates).Count
    $overallState = if ($percent -ge 100) { 'done' } elseif ($percent -le 0) { 'planned' } else { 'partial' }

    $css = @'
:root{color-scheme:dark;--bg:#0a0d13;--panel:#111722;--panel-2:#0d121b;--border:#1e2735;--text:#e6edf3;--dim:#8b98a9;--accent:#58a6ff;--done:#3fb950;--partial:#d29922;--planned:#6e7681}
*{box-sizing:border-box}
html{scroll-behavior:smooth}
body{margin:0;background:radial-gradient(1100px 520px at 15% -10%,#17263d 0,transparent 60%),radial-gradient(900px 500px at 100% 0,#1a1526 0,transparent 55%),var(--bg);color:var(--text);font:14px/1.55 "Segoe UI",system-ui,-apple-system,"Helvetica Neue",Arial,sans-serif;-webkit-font-smoothing:antialiased}
a{color:var(--accent);text-decoration:none}
a:hover{text-decoration:underline}
.wrap{max-width:1060px;margin:0 auto;padding:36px 22px 72px}
header{display:flex;justify-content:space-between;align-items:flex-end;gap:16px;flex-wrap:wrap;margin-bottom:22px}
h1{margin:0;font-size:30px;letter-spacing:.4px}
h1 span{color:var(--accent)}
.tagline{margin:4px 0 0;color:var(--dim)}
.chips{display:flex;gap:8px;flex-wrap:wrap}
.chip{border:1px solid var(--border);background:var(--panel-2);color:var(--dim);border-radius:999px;padding:4px 11px;font-size:12px}
.panel{background:linear-gradient(180deg,rgba(255,255,255,.02),transparent),var(--panel);border:1px solid var(--border);border-radius:14px;padding:20px}
.hero{display:flex;gap:22px;align-items:center;flex-wrap:wrap;margin-bottom:18px}
.hero-body{flex:1;min-width:220px}
.hero-body h2{margin:0 0 6px;font-size:17px}
.hero-body p{margin:0 0 4px;color:var(--dim)}
.hero-body .method{margin-top:8px;font-size:12px;color:#5d6b7d}
.stats{display:grid;grid-template-columns:repeat(2,minmax(90px,1fr));gap:10px;min-width:220px}
.stat{background:var(--panel-2);border:1px solid var(--border);border-radius:10px;padding:10px 12px}
.stat b{display:block;font-size:18px;font-variant-numeric:tabular-nums}
.stat span{color:var(--dim);font-size:12px}
.ring{width:86px;height:86px;flex:none}
.ring-lg{width:132px;height:132px}
.ring-bg{fill:none;stroke:var(--border);stroke-width:3.2}
.ring-val{fill:none;stroke-width:3.2;stroke-linecap:round}
.ring text{fill:var(--text);font-size:7.5px;font-weight:600}
.ring-lg text{font-size:6.8px}
.ring-val.s-done{stroke:var(--done)}
.ring-val.s-partial{stroke:var(--partial)}
.ring-val.s-planned{stroke:var(--planned)}
h2.sec{margin:28px 0 12px;font-size:13px;text-transform:uppercase;letter-spacing:1.6px;color:var(--dim)}
.grid{display:grid;grid-template-columns:repeat(auto-fill,minmax(310px,1fr));gap:14px}
.card{display:flex;gap:14px;align-items:center;background:var(--panel);border:1px solid var(--border);border-radius:14px;padding:16px}
.card-body{min-width:0}
.card h3{margin:0 0 4px;font-size:14px}
.card .note{margin:0 0 8px;color:var(--dim);font-size:12.5px}
.pill{display:inline-block;border:1px solid var(--border);border-radius:999px;padding:1px 9px;font-size:11px;text-transform:uppercase;letter-spacing:.8px}
.pill.s-done{color:var(--done);border-color:rgba(63,185,80,.4)}
.pill.s-partial{color:var(--partial);border-color:rgba(210,153,34,.4)}
.pill.s-planned{color:var(--planned)}
.milestone{padding:10px 0;border-bottom:1px solid rgba(30,39,53,.7)}
.milestone:last-child{border-bottom:0;padding-bottom:0}
.ms-head{display:flex;justify-content:space-between;gap:12px;margin-bottom:6px}
.ms-name{font-weight:600}
.ms-pct{color:var(--dim);font-variant-numeric:tabular-nums}
.bar{height:8px;background:var(--panel-2);border:1px solid var(--border);border-radius:999px;overflow:hidden}
.bar i{display:block;height:100%;border-radius:999px}
.bar i.s-done{background:var(--done)}
.bar i.s-partial{background:var(--partial)}
.bar i.s-planned{background:var(--planned)}
.ms-meta{margin-top:5px;color:var(--dim);font-size:12px}
table{width:100%;border-collapse:collapse}
th,td{text-align:left;padding:8px 10px;border-bottom:1px solid rgba(30,39,53,.7)}
th{color:var(--dim);font-size:11.5px;text-transform:uppercase;letter-spacing:1px;font-weight:600}
tbody tr:last-child td{border-bottom:0}
td.num,th.num{text-align:right;font-variant-numeric:tabular-nums}
code{background:var(--panel-2);border:1px solid var(--border);border-radius:6px;padding:1px 6px;font-size:12.5px}
footer{margin-top:30px;color:#5d6b7d;font-size:12px;display:flex;justify-content:space-between;gap:12px;flex-wrap:wrap}
@media (max-width:640px){.ring-lg{width:104px;height:104px}.wrap{padding:24px 14px 48px}}
@media (prefers-reduced-motion:reduce){*{transition:none!important;animation:none!important}}
'@

    $js = @'
(function () {
  var reduce = window.matchMedia && window.matchMedia('(prefers-reduced-motion: reduce)').matches;
  if (reduce) return;
  var rings = Array.prototype.slice.call(document.querySelectorAll('.ring-val'));
  var bars = Array.prototype.slice.call(document.querySelectorAll('.bar > i'));
  rings.forEach(function (r) { r.setAttribute('data-target', r.getAttribute('stroke-dasharray')); r.setAttribute('stroke-dasharray', '0 100'); });
  bars.forEach(function (b) { b.setAttribute('data-target', b.style.width); b.style.width = '0%'; });
  window.requestAnimationFrame(function () {
    window.requestAnimationFrame(function () {
      rings.forEach(function (r) { r.style.transition = 'stroke-dasharray .9s ease-out'; r.setAttribute('stroke-dasharray', r.getAttribute('data-target')); });
      bars.forEach(function (b) { b.style.transition = 'width .9s ease-out'; b.style.width = b.getAttribute('data-target'); });
    });
  });
})();
'@

    $sb = New-Object System.Text.StringBuilder
    $nl = "`n"
    $add = { param($line) [void]$sb.Append($line + $nl) }

    & $add '<!doctype html>'
    & $add '<html lang="en">'
    & $add '<head>'
    & $add '<meta charset="utf-8">'
    & $add '<meta name="viewport" content="width=device-width, initial-scale=1">'
    & $add '<meta name="description" content="ojbs build status: completion, milestones, crates and tests.">'
    & $add '<title>ojbs - status</title>'
    & $add '<style>'
    & $add $css
    & $add '</style>'
    & $add '</head>'
    & $add '<body>'
    & $add '<div class="wrap">'
    & $add '<header>'
    & $add '<div>'
    & $add '<h1>ojbs<span>.</span></h1>'
    & $add '<p class="tagline">Rust-native Minecraft 1.8.9 client workbench - launcher, JVMTI agent, HUD, cosmetics, accounts.</p>'
    & $add '</div>'
    & $add ('<div class="chips"><span class="chip">v{0}</span><span class="chip">updated {1}</span><span class="chip">Rust + Java 8 helper</span></div>' -f $version, $updated)
    & $add '</header>'

    & $add '<section class="hero panel">'
    & $add (New-RingSvg -Percent $percent -State $overallState -Label 'Overall completion' -Large)
    & $add '<div class="hero-body">'
    & $add '<h2>Overall completion</h2>'
    & $add ("<p>$done done &middot; $partial in progress &middot; $planned planned across $total ROADMAP items.</p>")
    & $add ("<p class=`"method`">$method</p>")
    & $add '</div>'
    & $add '<div class="stats">'
    & $add ("<div class=`"stat`"><b>$testCount</b><span>workspace tests</span></div>")
    & $add ("<div class=`"stat`"><b>$rustLines</b><span>Rust lines</span></div>")
    & $add ("<div class=`"stat`"><b>$javaLines</b><span>Java helper lines</span></div>")
    & $add ("<div class=`"stat`"><b>$crateCount</b><span>crates</span></div>")
    & $add '</div>'
    & $add '</section>'

    & $add '<h2 class="sec">Areas</h2>'
    & $add '<section class="grid">'
    foreach ($area in $Status.areas) {
        $p = [int]$area.percent
        $state = [string]$area.state
        $name = ConvertTo-HtmlText ([string]$area.name)
        $note = ConvertTo-HtmlText ([string]$area.note)
        & $add '<article class="card">'
        & $add (New-RingSvg -Percent $p -State $state -Label $name)
        & $add '<div class="card-body">'
        & $add ("<h3>$name</h3>")
        & $add ("<p class=`"note`">$note</p>")
        & $add ("<span class=`"pill s-$state`">$state</span>")
        & $add '</div>'
        & $add '</article>'
    }
    & $add '</section>'

    & $add '<h2 class="sec">Milestones</h2>'
    & $add '<section class="panel">'
    foreach ($milestone in $Status.milestones) {
        $p = [int]$milestone.percent
        $state = if ($p -ge 100) { 'done' } elseif ($p -le 0) { 'planned' } else { 'partial' }
        $name = ConvertTo-HtmlText ([string]$milestone.name)
        & $add '<div class="milestone">'
        & $add ("<div class=`"ms-head`"><span class=`"ms-name`">$name</span><span class=`"ms-pct`">$p%</span></div>")
        & $add ("<div class=`"bar`"><i class=`"s-$state`" style=`"width:$p%`"></i></div>")
        & $add ("<div class=`"ms-meta`">$($milestone.done) done &middot; $($milestone.partial) in progress &middot; $($milestone.planned) planned</div>")
        & $add '</div>'
    }
    & $add '</section>'

    & $add '<h2 class="sec">Crates</h2>'
    & $add '<section class="panel">'
    & $add '<table>'
    & $add '<thead><tr><th>Crate</th><th class="num">Rust lines</th><th class="num">Tests</th></tr></thead>'
    & $add '<tbody>'
    foreach ($crate in $Status.crates) {
        & $add ('<tr><td><code>{0}</code></td><td class="num">{1}</td><td class="num">{2}</td></tr>' -f (ConvertTo-HtmlText ([string]$crate.name)), (Format-Number ([long]$crate.lines)), ([int]$crate.tests))
    }
    & $add '</tbody>'
    & $add '</table>'
    & $add '</section>'

    & $add '<footer>'
    & $add '<span>Generated from <code>status.json</code> by <code>tools/status.ps1</code> - do not edit by hand.</span>'
    & $add ("<span>Last updated {0}</span>" -f $updated)
    & $add '</footer>'
    & $add '</div>'
    & $add '<script>'
    & $add $js
    & $add '</script>'
    & $add '</body>'
    & $add '</html>'

    return $sb.ToString()
}

# --- main -------------------------------------------------------------------

$Status = [System.IO.File]::ReadAllText($StatusPath, [System.Text.Encoding]::UTF8) | ConvertFrom-Json
Test-StatusDocument $Status

$Readme = [System.IO.File]::ReadAllText($ReadmePath, [System.Text.Encoding]::UTF8)
$Newline = if ($Readme.Contains("`r`n")) { "`r`n" } else { "`n" }

$StartIndex = $Readme.IndexOf($BeginMarker, [System.StringComparison]::Ordinal)
$EndIndex = $Readme.IndexOf($EndMarker, [System.StringComparison]::Ordinal)
if ($StartIndex -lt 0 -or $EndIndex -lt $StartIndex) {
    throw "README.md: missing '$BeginMarker' / '$EndMarker' markers"
}

$Block = (New-StatusMarkdown -Status $Status) -join $Newline
$Body = $Newline + $Block + $Newline
$HeadEnd = $StartIndex + $BeginMarker.Length
$BodyLength = $EndIndex - $HeadEnd
$CurrentBody = $Readme.Substring($HeadEnd, $BodyLength)

if ($Check) {
    if ($CurrentBody -ne $Body) {
        Write-Host 'status: README status block is stale.'
        Write-Host 'status: run tools\status.ps1 and commit README.md (and docs/status.html).'
        exit 1
    }
    Write-Host ("status: README status block is up to date ({0}%)." -f $Status.overall.percent)
    exit 0
}

$UpdatedReadme = $Readme.Substring(0, $HeadEnd) + $Body + $Readme.Substring($EndIndex)
[System.IO.File]::WriteAllText($ReadmePath, $UpdatedReadme, $Utf8NoBom)
Write-Host ("status: README status block updated ({0}%)." -f $Status.overall.percent)

$HtmlDir = Split-Path -Parent $HtmlPath
if (-not (Test-Path -LiteralPath $HtmlDir)) {
    New-Item -ItemType Directory -Path $HtmlDir | Out-Null
}
[System.IO.File]::WriteAllText($HtmlPath, (New-StatusHtml -Status $Status), $Utf8NoBom)

# Pages landing: /docs has no index of its own, so redirect the root to the dashboard.
$IndexPath = Join-Path $HtmlDir 'index.html'
$IndexHtml = @'
<!doctype html>
<html lang="en">
<head>
<meta charset="utf-8">
<meta http-equiv="refresh" content="0; url=status.html">
<title>ojbs - status</title>
</head>
<body style="margin:0;background:#0a0d13;color:#e6edf3;font:14px/1.5 'Segoe UI',system-ui,sans-serif">
<p style="padding:24px">Opening the <a href="status.html" style="color:#58a6ff">status dashboard</a>...</p>
</body>
</html>
'@
[System.IO.File]::WriteAllText($IndexPath, $IndexHtml + "`n", $Utf8NoBom)
Write-Host ("status: wrote {0} ({1}%, {2} areas, {3} milestones)." -f $HtmlPath, $Status.overall.percent, @($Status.areas).Count, @($Status.milestones).Count)
Write-Host ("status: wrote {0} (redirect to status.html)." -f $IndexPath)
