# EsyMeet phase 10: meeting history. A test profile's database is seeded with three meetings (one 40 days old), then
# the EsyMeet page is driven: retention, search, Copy, Copy for AI, export (TXT, Markdown, JSON round-trip), delete
# (really gone, including from the database file), and History not showing meetings. Only the test build's own window
# is used; the clipboard's text is put back at the end; exports go to a test folder (ESYTYPE_EXPORT_DIR).
param(
  [string]$Exe = "D:\AI Projects\Tools\e2e\bin\esytype-e2e.exe",
  [string]$Work = "D:\AI Projects\Tools\e2e"
)
$ErrorActionPreference = 'Stop'
. (Join-Path $PSScriptRoot 'uia.ps1')
$results = [System.Collections.Generic.List[object]]::new()
function Check($name, $ok, $detail) { $results.Add([pscustomobject]@{ Test = $name; Pass = [bool]$ok; Detail = "$detail" }); "{0,-62} {1}  {2}" -f $name, $(if ($ok) { 'PASS' } else { 'FAIL' }), $detail }

$lad = Join-Path $Work 'localappdata-meethistory'; $data = Join-Path $lad 'EsyAI\EsyType'; $db = Join-Path $data 'esytype.db'
$exports = Join-Path $Work 'meet-exports'
foreach ($d in $lad, $exports) { if (Test-Path $d) { Remove-Item $d -Recurse -Force } }
New-Item -ItemType Directory -Force $data, $exports | Out-Null
[ordered]@{ model = 'base'; models_dir = (Join-Path $Work 'restart-models'); start_with_windows = $false; meet_detect = $false; meet_retention_days = 30 } |
  ConvertTo-Json | Set-Content (Join-Path $data 'settings.json') -Encoding ascii
$env:LOCALAPPDATA = $lad; $env:ESYTYPE_EXPORT_DIR = $exports
$userClip = Get-Clipboard -Raw

function Sql([string]$q) {
  $env:ESYTYPE_TEST_SQL = $q   # through the environment: command-line quoting mangles SQL
  , @(python -I -c @"
import sqlite3, sys, json, os
c = sqlite3.connect(sys.argv[1])
for r in c.execute(os.environ['ESYTYPE_TEST_SQL']): print(json.dumps(r))
c.commit()
"@ $db | ForEach-Object { , ($_ | ConvertFrom-Json) })
}
function Launch { $script:app = Start-Process $Exe -PassThru; Start-Sleep 9; $script:root = Get-AppWindow $app.Id 'EsyType' }
function Rows { @(Find-All (Find-El $root 'Meeting history' $CT::List -Tries 3) $CT::ListItem | ForEach-Object { $_.Current.Name } | Where-Object { $_ -match '\d' -and $_ -notmatch '^(You|Others)' }) }
function Search([string]$q) { Set-Val (Find-El $root 'Search meetings' $CT::Edit) $q; Start-Sleep 1 }
function Clip { Start-Sleep 0.6; (Get-Clipboard -Raw) -replace "`r`n", "`n" }

$app = $null
try {
  # a database at the current version, then three meetings in it
  Launch; Stop-Process -Id $app.Id -Force; Start-Sleep 2
  $now = [DateTimeOffset]::UtcNow.ToUnixTimeMilliseconds(); $day = 86400000
  $seed = @(
    @(1, 'Budget review', 'Zoom', ($now - $day), @(@('you', 5000, 'Can we move the quokka launch to Friday?'), @('others', 9000, 'Yes, Friday works for the quokka launch.'), @('you', 65000, 'Great, I will tell the design team.'))),
    @(2, 'Team sync', $null, ($now - 2 * $day), @(@('others', 1000, 'The marmalade supplier called this morning.'), @('you', 4000, 'Thanks, I will call them back.'))),
    @(3, 'Old meeting', $null, ($now - 40 * $day), @(, @('others', 1000, 'The zebrafish study is finished.')))
  )
  foreach ($m in $seed) {
    $app0 = if ($m[2]) { "'$($m[2])'" } else { 'NULL' }
    [void](Sql "INSERT INTO meetings (id, title, app, started_at, ended_at, duration_ms, status, created_at) VALUES ($($m[0]), '$($m[1])', $app0, $($m[3]), $($m[3] + 754000), 754000, 'done', $($m[3]))")
    foreach ($l in $m[4]) { [void](Sql "INSERT INTO meeting_lines (meeting_id, source, start_ms, end_ms, text) VALUES ($($m[0]), '$($l[0])', $($l[1]), $($l[1] + 3000), '$($l[2])')") }
  }
  $seeded = (Sql 'SELECT count(*) FROM meeting_lines')[0][0]
  Check 'Test data seeded: 3 meetings, 6 lines' ((Sql 'SELECT count(*) FROM meetings')[0][0] -eq 3 -and $seeded -eq 6) "$seeded lines"
  Launch
  Invoke-El (Find-El $root 'EsyMeet' $CT::Button -Like); Start-Sleep 1.5

  # retention: 30 days
  $rows = @(Rows)
  Check 'Retention: the 40-day-old meeting is deleted at start' (-not ($rows -match 'Old meeting') -and (Sql 'SELECT count(*) FROM meeting_lines WHERE meeting_id = 3')[0][0] -eq 0) "$($rows.Count) listed"
  Check 'Meeting history lists the other meetings' ($rows.Count -eq 2 -and $rows[0] -match 'Budget review') (($rows | ForEach-Object { ($_ -split '\s{2,}|\n')[0] }) -join ', ')

  # search
  Search 'quokka'; $r = @(Rows)
  Check 'Search by a transcript word finds that meeting, with the line' ($r.Count -eq 1 -and $r[0] -match 'Budget review' -and (Find-El $root '*Can we move the quokka*' -Like -Tries 3)) "$($r.Count) found"
  Search 'team sync'; $r = @(Rows)
  Check 'Search by title, any case' ($r.Count -eq 1 -and $r[0] -match 'Team sync') "$($r.Count) found"
  Search 'nothing like this'
  Check 'No match says so' (Find-El $root 'Nothing matches*' -Like -Tries 5) ''
  Search ''

  # copy and export
  Invoke-El (@(Find-All $root $CT::Button | Where-Object { $_.Current.Name -eq 'Transcript' })[0]); Start-Sleep 1
  $expected = "[0:05] You: Can we move the quokka launch to Friday?`n[0:09] Others: Yes, Friday works for the quokka launch.`n[1:05] You: Great, I will tell the design team.`n"
  Invoke-El (Find-El $root 'Copy' $CT::Button); $copied = Clip
  Check 'Copy puts the transcript on the clipboard' ($copied.StartsWith("Budget review`n") -and $copied.EndsWith($expected)) ($copied -split "`n")[1]
  Invoke-El (Find-El $root 'Copy for AI' $CT::Button); $ai = Clip
  Check 'Copy for AI: who is who, then the transcript' ($ai.StartsWith('Meeting transcript: Budget review') -and $ai -match '"You" is me' -and $ai.EndsWith($expected)) ($ai -split "`n")[0].Substring(0, 60)
  foreach ($f in 'TXT', 'Markdown', 'JSON') { Invoke-El (Find-El $root "Export $f" $CT::Button); Start-Sleep 1 }
  $files = @(Get-ChildItem $exports)
  $txt = $files | Where-Object Extension -eq '.txt'; $md = $files | Where-Object Extension -eq '.md'; $js = $files | Where-Object Extension -eq '.json'
  Check 'Export writes TXT, Markdown and JSON' ($txt -and $md -and $js) (($files.Name) -join ', ')
  Check 'The TXT file is the copied transcript' (([IO.File]::ReadAllText($txt.FullName) -replace "`r`n", "`n") -eq $copied) ''
  Check 'The Markdown file has the title and named lines' ((Get-Content $md.FullName -Raw) -match '^# Budget review' -and (Get-Content $md.FullName -Raw) -match '\*\*You\*\* \(0:05\): Can we move') ''
  $j = Get-Content $js.FullName -Raw -Encoding utf8 | ConvertFrom-Json
  $back = @($j.lines | ForEach-Object { "$($_.speaker)|$($_.start_ms)|$($_.end_ms)|$($_.text)" }) -join "`n"
  $orig = @((Sql 'SELECT source, start_ms, end_ms, text FROM meeting_lines WHERE meeting_id = 1 ORDER BY start_ms') | ForEach-Object { $_ -join '|' }) -join "`n"
  Check 'JSON round-trip: every line back as saved' ($back -eq $orig -and $j.title -eq 'Budget review') "$(@($j.lines).Count) lines"

  # delete
  Invoke-El (@(Find-All $root $CT::Button | Where-Object { $_.Current.Name -eq 'Hide transcript' })[0]); Start-Sleep 0.5
  Invoke-El (@(Find-All $root $CT::Button | Where-Object { $_.Current.Name -eq 'Transcript' })[1]); Start-Sleep 1   # Team sync
  Invoke-El (Find-El $root 'Delete' $CT::Button); $msg = Answer-Dialog $root 'Delete'; Start-Sleep 1.5
  $rows = @(Rows)
  Check 'Delete asks first, then the meeting is gone from the list' ($msg -match 'Team sync' -and $rows.Count -eq 1) "$($rows.Count) left"
  Check '... and from the database, transcript included' ((Sql 'SELECT count(*) FROM meetings WHERE id = 2')[0][0] -eq 0 -and (Sql 'SELECT count(*) FROM meeting_lines WHERE meeting_id = 2')[0][0] -eq 0) ''
  $bytes = (Get-ChildItem $data -Filter 'esytype.db*' | ForEach-Object { $f = [IO.File]::Open($_.FullName, 'Open', 'Read', 'ReadWrite'); try { $b = New-Object byte[] $f.Length; [void]$f.Read($b, 0, $b.Length); [Text.Encoding]::ASCII.GetString($b) } finally { $f.Dispose() } }) -join ''
  Check '... and its words are not left in the database files' (-not $bytes.Contains('marmalade') -and -not $bytes.Contains('zebrafish') -and $bytes.Contains('quokka')) ''

  # History is not mixed with meetings
  Invoke-El (Find-El $root 'History*' $CT::Button -Like); Start-Sleep 1.5
  Set-Val (Find-El $root 'Search history' $CT::Edit) 'quokka'; Start-Sleep 1.2
  $hist = ($root.FindAll([System.Windows.Automation.TreeScope]::Descendants, [System.Windows.Automation.Condition]::TrueCondition) | ForEach-Object { $_.Current.Name }) -join ' '
  Check 'History does not show meeting transcripts' (-not ($hist -match 'Can we move the quokka')) ''
} catch {
  "STOPPED: $($_.Exception.Message) at line $($_.InvocationInfo.ScriptLineNumber): $($_.InvocationInfo.Line.Trim())"
} finally {
  if ($app) { Stop-Process -Id $app.Id -Force -ErrorAction SilentlyContinue; Start-Sleep 1 }
  Remove-Item Env:ESYTYPE_EXPORT_DIR, Env:ESYTYPE_TEST_SQL -ErrorAction SilentlyContinue
  if ($userClip) { Set-Clipboard -Value $userClip }
  Remove-Item $lad, $exports -Recurse -Force -ErrorAction SilentlyContinue
}
$results | ConvertTo-Json | Set-Content (Join-Path $Work 'meet-history-results.json')
"`n{0} of {1} checks passed" -f @($results | Where-Object Pass).Count, $results.Count
