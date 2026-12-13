# EsyMeet 0.14: a meeting piece that cannot be transcribed or saved keeps its audio and can be retried.
#  1. Two pieces "fail" (ESYTYPE_TEST_FAIL_PIECES=2): after Stop their audio is kept in meeting-audio\<id>\failed, the
#     meeting is marked "Not all transcribed" and its transcript names them, with Retry.
#  2. Retry: both are transcribed, their files and the folder go, the transcript gains their lines in time order,
#     nothing is doubled, and it matches the script within 5% word errors (as a meeting that never failed does).
#  3. Retry again with nothing kept: no change.
#  4. A failed piece still kept when EsyType closes is retried by itself at the next start.
# Both sides come from files (the PC's sound: the 9.1 talk; the microphone: silence), so the room is never recorded.
# Only the test build's own window is used (UI Automation); no keys are sent and the clipboard is not touched.
param(
  [string]$Exe = "D:\AI Projects\Tools\e2e\bin\esytype-e2e.exe",
  [string]$Work = "D:\AI Projects\Tools\e2e"
)
$ErrorActionPreference = 'Stop'
. (Join-Path $PSScriptRoot 'uia.ps1')
$results = [System.Collections.Generic.List[object]]::new()
function Check($name, $ok, $detail) { $results.Add([pscustomobject]@{ Test = $name; Pass = [bool]$ok; Detail = "$detail" }); "{0,-64} {1}  {2}" -f $name, $(if ($ok) { 'PASS' } else { 'FAIL' }), $detail }

$talk = Join-Path $Work 'transcript-talk.f32'
if (-not (Test-Path $talk)) { throw "run meet-transcript-e2e.ps1 first: it makes $talk" }
$talkSecs = (Get-Item $talk).Length / 4 / 16000.0
$silence = Join-Path $Work 'silence-talk.f32'
[IO.File]::WriteAllBytes($silence, (New-Object byte[] ((Get-Item $talk).Length)))
# the script read in the talk (as in meet-transcript-e2e.ps1)
$src = Get-Content (Join-Path $PSScriptRoot 'meet-transcript-e2e.ps1')
$from = [array]::FindIndex($src, [Predicate[string]] { param($l) $l -match '^\$script = @\(' })
$to = [array]::FindIndex($src, $from, [Predicate[string]] { param($l) $l -match '^\)' })
$reference = ($src[$from..$to] | Where-Object { $_ -match "^\s+'.+'[,]?\s*(#.*)?$" } |
  ForEach-Object { if ($_ -match "^\s+'(.+)'") { $Matches[1] } }) -join ' '

$lad = Join-Path $Work 'localappdata-retry'; $data = Join-Path $lad 'EsyAI\EsyType'; $audio = Join-Path $data 'meeting-audio'
if (Test-Path $lad) { Remove-Item $lad -Recurse -Force }
New-Item -ItemType Directory -Force $data | Out-Null
[ordered]@{ model = 'base'; models_dir = (Join-Path $Work 'restart-models'); start_with_windows = $false; meet_detect = $false } | ConvertTo-Json | Set-Content (Join-Path $data 'settings.json') -Encoding ascii
$env:LOCALAPPDATA = $lad
$env:ESYTYPE_TEST_MEET_SYSTEM_FILE = $talk
$env:ESYTYPE_TEST_MEET_MIC_FILE = $silence

function Lines {
  $list = Find-El $root 'Transcript' $CT::List -Tries 2
  if (-not $list) { return , [System.Collections.Generic.List[object]]::new() }
  $rows = [System.Collections.Generic.List[object]]::new()
  foreach ($e in (Find-All $list $CT::ListItem)) {
    if ($e.Current.Name -match '^(You|Others)\s*(\d+):(\d\d)\s*(.*)$') { $rows.Add([pscustomobject]@{ Who = $Matches[1]; Secs = [int]$Matches[2] * 60 + [int]$Matches[3]; Text = $Matches[4] }) }
  }
  , $rows
}
# word errors against the script, and 4-word runs heard more often than the script says them
function Score([string]$hyp) {
  $out = python -I -c @"
import sys
sys.path.insert(0, r'D:\AI Projects\Tools\bench\scripts')
from wer import norm
r, h = norm(sys.argv[1]), norm(sys.argv[2])
d = list(range(len(h) + 1))
for i in range(1, len(r) + 1):
    prev, d[0] = d[0], i
    for j in range(1, len(h) + 1):
        cur = d[j]; d[j] = min(d[j] + 1, d[j - 1] + 1, prev + (r[i - 1] != h[j - 1])); prev = cur
grams = lambda w: [' '.join(w[i:i + 4]) for i in range(len(w) - 3)]
rg, hg = grams(r), grams(h)
doubled = sum(1 for g in set(hg) if hg.count(g) > max(1, rg.count(g)))
print(f'{d[len(h)] / max(1, len(r)):.4f} {doubled} {len(r)}')
"@ $reference $hyp
  $w, $dbl, $n = $out -split ' '
  [pscustomobject]@{ Wer = [double]$w; Doubled = [int]$dbl; Words = [int]$n }
}
function Open-Meet { Invoke-El (Find-El $root 'EsyMeet' $CT::Button -Like); Start-Sleep 1 }
function Kept { @(Get-ChildItem $audio -Recurse -Filter '*.f32' -ErrorAction SilentlyContinue | Where-Object { $_.Directory.Name -eq 'failed' }) }
function Sessions { @(Get-ChildItem $audio -Directory -ErrorAction SilentlyContinue) }
function Meeting([int]$fail, [double]$secs) {
  $env:ESYTYPE_TEST_FAIL_PIECES = "$fail"
  $script:app = Start-Process $Exe -PassThru -RedirectStandardError (Join-Path $Work "retry-trace-$fail.txt"); Start-Sleep 9
  $script:root = Get-AppWindow $app.Id 'EsyType'; Open-Meet
  Invoke-El (Find-El $root 'Start transcription' $CT::Button); $t0 = Get-Date
  while (((Get-Date) - $t0).TotalSeconds -lt $secs) { Start-Sleep 1 }
  Invoke-El (Find-El $root 'Stop' $CT::Button)
  for ($i = 0; $i -lt 60 -and (Find-El $root '*pieces waiting*' -Like -Tries 1); $i++) { Start-Sleep 1 }
  Start-Sleep 3
}

$app = $null
try {
  # ---- 1. two pieces fail
  Meeting 2 ($talkSecs + 20)
  for ($i = 0; $i -lt 60 -and (Kept).Count -lt 2; $i++) { Start-Sleep 1 }
  $kept = Kept
  Check '1. The two failed pieces are kept on disk' ($kept.Count -eq 2) (($kept.Name) -join ', ')
  Check '1. Stop deleted everything else (the parts)' (-not (Get-ChildItem $audio -Recurse -Directory -Filter 'part-*' -ErrorAction SilentlyContinue)) ''
  Check '1. Meeting history marks it "Not all transcribed"' (Find-El $root '*Not all transcribed*' -Like -Tries 10) ''
  Invoke-El (Find-El $root 'Transcript' $CT::Button); Start-Sleep 1
  $before = Lines
  Check '1. The transcript names the pieces not transcribed' (Find-El $root '*2 pieces of this meeting could not be transcribed yet*' -Like -Tries 5) ''

  # ---- 2. Retry
  Invoke-El (Find-El $root 'Retry' $CT::Button); $t1 = Get-Date
  while ((Kept).Count -and ((Get-Date) - $t1).TotalSeconds -lt 120) { Start-Sleep 1 }
  Start-Sleep 2
  Check '2. Retry: the kept audio is deleted once transcribed' ((Kept).Count -eq 0 -and (Sessions).Count -eq 0) ("{0:N0} s; {1} folders left" -f ((Get-Date) - $t1).TotalSeconds, (Sessions).Count)
  $after = Lines; $others = @($after | Where-Object Who -eq 'Others')
  Check '2. Retry: the transcript gained the two lines' ($after.Count -eq $before.Count + 2) "$($before.Count) -> $($after.Count)"
  $ordered = $true; for ($i = 1; $i -lt $after.Count; $i++) { if ($after[$i].Secs -lt $after[$i - 1].Secs) { $ordered = $false } }
  Check '2. Retry: lines in time order' $ordered ''
  $s = Score (($others | ForEach-Object Text) -join ' ')
  Check '2. Retry: whole transcript within 5% word errors, nothing doubled' ($s.Wer -le 0.05 -and $s.Doubled -eq 0) ("{0:P1} over {1} words, {2} doubled runs" -f $s.Wer, $s.Words, $s.Doubled)
  Check '2. Retry: the notice and the mark are gone' (-not (Find-El $root '*could not be transcribed yet*' -Like -Tries 2) -and -not (Find-El $root '*Not all transcribed*' -Like -Tries 1)) ''

  # ---- 3. nothing left to retry: nothing changes (no notice, no Retry button, no extra lines)
  Check '3. No Retry offered with nothing kept' (-not (Find-El $root 'Retry' $CT::Button -Tries 1)) ''
  Stop-Process -Id $app.Id -Force; Start-Sleep 2

  # ---- 4. kept at close, retried at the next start
  Meeting 1 40
  for ($i = 0; $i -lt 60 -and (Kept).Count -lt 1; $i++) { Start-Sleep 1 }
  $k = (Kept).Count
  Check '4. One failed piece kept' ($k -eq 1) "$k"
  Invoke-El (Find-El $root 'Transcript' $CT::Button); Start-Sleep 1
  $n4 = (Lines).Count
  Stop-Process -Id $app.Id -Force; Start-Sleep 2
  Remove-Item Env:ESYTYPE_TEST_FAIL_PIECES
  $app = Start-Process $Exe -PassThru -RedirectStandardError (Join-Path $Work 'retry-trace-restart.txt'); $t2 = Get-Date
  while ((Kept).Count -and ((Get-Date) - $t2).TotalSeconds -lt 120) { Start-Sleep 1 }
  Check '4. Next start: the kept piece is transcribed and deleted' ((Kept).Count -eq 0 -and (Sessions).Count -eq 0) ("{0:N0} s after start" -f ((Get-Date) - $t2).TotalSeconds)
  Start-Sleep 2
  $root = Get-AppWindow $app.Id 'EsyType'; Open-Meet
  Invoke-El (Find-El $root 'Transcript' $CT::Button); Start-Sleep 1   # the newest meeting is first
  $n4b = (Lines).Count
  Check '4. Its line is in the transcript' ($n4b -eq $n4 + 1) "$n4 -> $n4b"
} catch {
  "STOPPED: $($_.Exception.Message) at line $($_.InvocationInfo.ScriptLineNumber): $($_.InvocationInfo.Line.Trim())"
} finally {
  if ($app) { Stop-Process -Id $app.Id -Force -ErrorAction SilentlyContinue; Start-Sleep 1 }
  'ESYTYPE_TEST_MEET_SYSTEM_FILE', 'ESYTYPE_TEST_MEET_MIC_FILE', 'ESYTYPE_TEST_FAIL_PIECES' | ForEach-Object { Remove-Item "Env:$_" -ErrorAction SilentlyContinue }
  Remove-Item $lad -Recurse -Force -ErrorAction SilentlyContinue
  Remove-Item $silence -ErrorAction SilentlyContinue
}
$results | ConvertTo-Json | Set-Content (Join-Path $Work 'meet-retry-results.json')
"`n{0} of {1} checks passed" -f @($results | Where-Object Pass).Count, $results.Count
