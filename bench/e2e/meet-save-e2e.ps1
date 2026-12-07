# EsyMeet 9.2: the transcript is saved as it is made, the audio goes as soon as it is transcribed, and a crash loses
# nothing. Uses the 9.1 talk (transcript-talk.f32, made by meet-transcript-e2e.ps1) as the PC's sound from a file.
#  1. A whole meeting: audio pieces deleted while it runs, the folder gone at Stop, and the saved transcript (opened
#     from Meeting history) the same as the live one and within 5% word errors of the script.
#  2. A crash mid-talk (the test build is force-closed): at the next start the leftover audio is transcribed, the
#     lines saved before the crash are kept, nothing is doubled, the transcript reaches where the talk was cut, and
#     the folder is deleted.
# The "You" side is the real room: its lines are counted, never printed; the test profile is deleted at the end.
param(
  [string]$Exe = "D:\AI Projects\Tools\e2e\bin\esytype-e2e.exe",
  [string]$Work = "D:\AI Projects\Tools\e2e",
  [int]$CrashAt = 55
)
$ErrorActionPreference = 'Stop'
. (Join-Path $PSScriptRoot 'uia.ps1')
$results = [System.Collections.Generic.List[object]]::new()
function Check($name, $ok, $detail) { $results.Add([pscustomobject]@{ Test = $name; Pass = [bool]$ok; Detail = "$detail" }); "{0,-64} {1}  {2}" -f $name, $(if ($ok) { 'PASS' } else { 'FAIL' }), $detail }

$talk = Join-Path $Work 'transcript-talk.f32'
if (-not (Test-Path $talk)) { throw "run meet-transcript-e2e.ps1 first: it makes $talk" }
$talkSecs = (Get-Item $talk).Length / 4 / 16000.0
# the script read in the talk (as in meet-transcript-e2e.ps1)
$src = Get-Content (Join-Path $PSScriptRoot 'meet-transcript-e2e.ps1')
$from = [array]::FindIndex($src, [Predicate[string]] { param($l) $l -match '^\$script = @\(' })
$to = [array]::FindIndex($src, $from, [Predicate[string]] { param($l) $l -match '^\)' })   # only the normal talk, not -Long's
$reference = ($src[$from..$to] | Where-Object { $_ -match "^\s+'.+'[,]?\s*(#.*)?$" } |
  ForEach-Object { if ($_ -match "^\s+'(.+)'") { $Matches[1] } }) -join ' '

$lad = Join-Path $Work 'localappdata-save'; $data = Join-Path $lad 'EsyAI\EsyType'; $audio = Join-Path $data 'meeting-audio'
if (Test-Path $lad) { Remove-Item $lad -Recurse -Force }
New-Item -ItemType Directory -Force $data | Out-Null
[ordered]@{ model = 'base'; models_dir = (Join-Path $Work 'restart-models'); start_with_windows = $false; meet_detect = $false } | ConvertTo-Json | Set-Content (Join-Path $data 'settings.json') -Encoding ascii
$env:LOCALAPPDATA = $lad

function Lines {
  $list = Find-El $root 'Transcript' $CT::List -Tries 2
  if (-not $list) { return , [System.Collections.Generic.List[object]]::new() }
  $rows = [System.Collections.Generic.List[object]]::new()
  foreach ($e in (Find-All $list $CT::ListItem)) {
    if ($e.Current.Name -match '^(You|Others)\s*(\d+:\d\d)\s*(.*)$') { $rows.Add([pscustomobject]@{ Who = $Matches[1]; At = $Matches[2]; Text = $Matches[3] }) }
  }
  , $rows
}
# word error rate against the script (or, with -Prefix, against the best-matching start of it), 4-word runs heard more
# often than the script says them, and how many script words were matched
function Score([string]$hyp, [switch]$Prefix) {
  $out = python -I -c @"
import sys
sys.path.insert(0, r'D:\AI Projects\Tools\bench\scripts')
from wer import norm
r, h, prefix = norm(sys.argv[1]), norm(sys.argv[2]), sys.argv[3] == '1'
d = list(range(len(h) + 1)); best = (d[len(h)], 0)
for i in range(1, len(r) + 1):
    prev, d[0] = d[0], i
    for j in range(1, len(h) + 1):
        cur = d[j]; d[j] = min(d[j] + 1, d[j - 1] + 1, prev + (r[i - 1] != h[j - 1])); prev = cur
    if d[len(h)] <= best[0]: best = (d[len(h)], i)
dist, k = best if prefix else (d[len(h)], len(r))
grams = lambda w: [' '.join(w[i:i + 4]) for i in range(len(w) - 3)]
rg, hg = grams(r), grams(h)
doubled = sum(1 for g in set(hg) if hg.count(g) > max(1, rg.count(g)))
print(f'{dist / max(1, k):.4f} {doubled} {k} {len(h)}')
"@ $reference $hyp $(if ($Prefix) { '1' } else { '0' })
  $w, $dbl, $k, $hw = $out -split ' '
  [pscustomobject]@{ Wer = [double]$w; Doubled = [int]$dbl; Matched = [int]$k; Heard = [int]$hw }
}
function Open-Meet { Invoke-El (Find-El $root 'EsyMeet' $CT::Button -Like); Start-Sleep 1 }
function Sessions { @(Get-ChildItem $audio -Directory -ErrorAction SilentlyContinue) }
function Pieces($side) { @(Get-ChildItem $audio -Recurse -Filter "$side-*.f32" -ErrorAction SilentlyContinue) }

$app = $null
try {
  # ---- 1. a whole meeting
  $env:ESYTYPE_TEST_MEET_SYSTEM_FILE = $talk
  $app = Start-Process $Exe -PassThru -RedirectStandardError (Join-Path $Work 'save-trace-1.txt'); Start-Sleep 9
  $root = Get-AppWindow $app.Id 'EsyType'; Open-Meet
  Invoke-El (Find-El $root 'Start transcription' $CT::Button); $t0 = Get-Date
  Start-Sleep 75
  $sys = @(Pieces 'system'); $mic = @(Pieces 'mic')
  Check 'While recording: the first 30 s of audio is already deleted' (-not (@($sys) + @($mic) | Where-Object Name -like '*-00000.f32')) ("PC sound files: {0}; microphone files: {1}" -f (($sys.Name) -join ', '), (($mic.Name) -join ', '))
  Check 'While recording: at most 2 audio files per side on disk' ($sys.Count -le 2 -and $mic.Count -le 2) "$($sys.Count) and $($mic.Count)"
  while (((Get-Date) - $t0).TotalSeconds -lt $talkSecs + 20) { Start-Sleep 1 }
  $live = Lines; $liveOthers = @($live | Where-Object Who -eq 'Others')
  Invoke-El (Find-El $root 'Stop' $CT::Button); Start-Sleep 3
  Check 'At Stop: the session''s audio folder is deleted' ((Sessions).Count -eq 0) "$((Sessions).Count) left"
  Invoke-El (Find-El $root 'Transcript' $CT::Button); Start-Sleep 1
  $saved = Lines; $savedOthers = @($saved | Where-Object Who -eq 'Others')
  Check 'The saved transcript opens from Meeting history' ($saved.Count -gt 0) "$($saved.Count) lines"
  Check 'The saved transcript is the one shown live' (($savedOthers.Text -join '|') -eq ($liveOthers.Text -join '|')) "$($savedOthers.Count) saved, $($liveOthers.Count) shown live"
  $s = Score (($savedOthers | ForEach-Object Text) -join ' ')
  Check 'Saved transcript: word error rate at most 5%, nothing doubled' ($s.Wer -le 0.05 -and $s.Doubled -eq 0) ("{0:P1} over {1} words, {2} doubled runs" -f $s.Wer, $s.Matched, $s.Doubled)
  "    room microphone lines (not printed): $(@($saved | Where-Object Who -eq 'You').Count)"
  Stop-Process -Id $app.Id -Force; Start-Sleep 2

  # ---- 2. a crash mid-talk
  $app = Start-Process $Exe -PassThru -RedirectStandardError (Join-Path $Work 'save-trace-2.txt'); Start-Sleep 9
  $root = Get-AppWindow $app.Id 'EsyType'; Open-Meet
  Invoke-El (Find-El $root 'Start transcription' $CT::Button); $t0 = Get-Date
  while (((Get-Date) - $t0).TotalSeconds -lt $CrashAt) { Start-Sleep 1 }
  $before = @((Lines) | Where-Object Who -eq 'Others')
  Stop-Process -Id $app.Id -Force; Start-Sleep 2   # the crash: no Stop, no clean exit
  $left = (Pieces 'system').Count + (Pieces 'mic').Count
  Check 'After the crash: audio is left on disk' ($left -gt 0) "$left files; $($before.Count) PC-sound lines saved before"
  Remove-Item Env:ESYTYPE_TEST_MEET_SYSTEM_FILE -ErrorAction SilentlyContinue
  $app = Start-Process $Exe -PassThru -RedirectStandardError (Join-Path $Work 'save-trace-3.txt'); $t1 = Get-Date
  while ((Sessions).Count -and ((Get-Date) - $t1).TotalSeconds -lt 180) { Start-Sleep 1 }
  Check 'Next start: the leftovers are transcribed and the folder deleted' ((Sessions).Count -eq 0) ("{0:N0} s after start" -f ((Get-Date) - $t1).TotalSeconds)
  Start-Sleep 2
  $root = Get-AppWindow $app.Id 'EsyType'; Open-Meet
  Check 'The cut-off meeting is marked Interrupted' (Find-El $root '*Interrupted*' -Like -Tries 5) ''
  Invoke-El (Find-El $root 'Transcript' $CT::Button); Start-Sleep 1   # the newest meeting is first
  $after = @((Lines) | Where-Object Who -eq 'Others')
  $kept = ($before.Count -le $after.Count) -and (($after[0..([math]::Max(0, $before.Count - 1))].Text -join '|') -eq ($before.Text -join '|'))
  Check 'Lines saved before the crash are kept, in order' ($before.Count -eq 0 -or $kept) "$($before.Count) before"
  Check 'Recovery added the lines that were still in the audio' ($after.Count -gt $before.Count) "$($before.Count) -> $($after.Count)"
  $s = Score (($after | ForEach-Object Text) -join ' ') -Prefix
  $expected = [math]::Round((Score $reference).Matched * $CrashAt / $talkSecs)   # script words, evenly over the talk
  Check 'Recovered transcript: nothing doubled' ($s.Doubled -eq 0) "$($s.Doubled) doubled 4-word runs"
  # The same audio as the whole meeting in part 1, so the same lines; the last one was cut mid-sentence by the crash.
  $n = $after.Count; $whole = @($savedOthers | Select-Object -First $n)
  $same = ($n -ge 1) -and ((@($after | Select-Object -First ($n - 1)).Text -join '|') -eq (@($whole | Select-Object -First ($n - 1)).Text -join '|'))
  $start = { param($t) (($t -split '\s+') | Select-Object -First 3) -join ' ' }
  Check 'Recovered lines are the uncut meeting''s, up to the cut' ($same -and (& $start $after[-1].Text) -eq (& $start $whole[-1].Text)) ("{0} lines; prefix word errors {1:P1} over {2} script words" -f $n, $s.Wer, $s.Matched)
  Check 'Recovered transcript reaches where the talk was cut' ($s.Matched -ge 0.8 * $expected) "$($s.Matched) of about $expected words spoken in $CrashAt s"
  ($savedOthers | ForEach-Object { "    1 $($_.At)  $($_.Text)" })
  ($after | ForEach-Object { "    $($_.At)  $($_.Text)" })
} catch {
  "STOPPED: $($_.Exception.Message) at line $($_.InvocationInfo.ScriptLineNumber): $($_.InvocationInfo.Line.Trim())"
} finally {
  if ($app) { Stop-Process -Id $app.Id -Force -ErrorAction SilentlyContinue; Start-Sleep 1 }
  Remove-Item Env:ESYTYPE_TEST_MEET_SYSTEM_FILE -ErrorAction SilentlyContinue
  Remove-Item $lad -Recurse -Force -ErrorAction SilentlyContinue   # meeting audio and the room's lines
}
$results | ConvertTo-Json | Set-Content (Join-Path $Work 'meet-save-results.json')
"`n{0} of {1} checks passed" -f @($results | Where-Object Pass).Count, $results.Count
