# EsyMeet: "Meeting finished?" (owner, 5 Dec 2026). The test build asks when nobody speaks for a while or when the meeting
# app lets go of the microphone; Stop transcription fills over the countdown and stops the session when full; Not
# finished keeps it going. Both sides of the meeting come from files (silence, or the 9.1 talk), so the room
# microphone is not recorded, except in part 5, where our stand-in meeting program (meet-capture.exe) holds the real
# microphone for 25 s so Windows reports a meeting app; its recording is deleted at once. The waits are shortened in
# the test build (ESYTYPE_TEST_MEET_QUIET_SECS, ESYTYPE_TEST_MEET_END_GRACE_SECS).
param(
  [string]$Exe = "D:\AI Projects\Tools\e2e\bin\esytype-e2e.exe",
  [string]$Work = "D:\AI Projects\Tools\e2e",
  [string]$Meet = "D:\AI Projects\Tools\bench\meet-target\release\meet-capture.exe"
)
$ErrorActionPreference = 'Stop'
. (Join-Path $PSScriptRoot 'uia.ps1')
$results = [System.Collections.Generic.List[object]]::new()
function Check($name, $ok, $detail) { $results.Add([pscustomobject]@{ Test = $name; Pass = [bool]$ok; Detail = "$detail" }); "{0,-62} {1}  {2}" -f $name, $(if ($ok) { 'PASS' } else { 'FAIL' }), $detail }

$lad = Join-Path $Work 'localappdata-finish'; $data = Join-Path $lad 'EsyAI\EsyType'; $db = Join-Path $data 'esytype.db'
$scratch = Join-Path $Work 'finish-capture'
$silence = Join-Path $Work 'finish-silence.f32'
[IO.File]::WriteAllBytes($silence, (New-Object byte[] (16000 * 4 * 2)))   # 2 s of silence; the capture pads on after it
$talk = Join-Path $Work 'transcript-talk.f32'
foreach ($d in $lad, $scratch) { if (Test-Path $d) { Remove-Item $d -Recurse -Force } }
New-Item -ItemType Directory -Force $data, $scratch | Out-Null
$env:LOCALAPPDATA = $lad

function Status { (python -I -c "import sqlite3,sys; c=sqlite3.connect('file:'+sys.argv[1]+'?mode=ro',uri=True); r=c.execute('select status from meetings order by id desc limit 1').fetchone(); print(r[0] if r else '')" $db) }
function Launch([int]$finishSecs = 5, [int]$quietSecs = 20, [string]$system = $silence, [switch]$MeetApp) {
  [ordered]@{ model = 'base'; models_dir = (Join-Path $Work 'restart-models'); start_with_windows = $false; meet_detect = [bool]$MeetApp; meet_finish_secs = $finishSecs } |
    ConvertTo-Json | Set-Content (Join-Path $data 'settings.json') -Encoding ascii
  $env:ESYTYPE_TEST_MEET_SYSTEM_FILE = $system; $env:ESYTYPE_TEST_MEET_MIC_FILE = $silence
  $env:ESYTYPE_TEST_MEET_QUIET_SECS = "$quietSecs"; $env:ESYTYPE_TEST_MEET_END_GRACE_SECS = '5'
  if ($MeetApp) { $env:ESYTYPE_TEST_MEET_EXE = 'meet-capture.exe' } else { Remove-Item Env:ESYTYPE_TEST_MEET_EXE -ErrorAction SilentlyContinue }
  $script:app = Start-Process $Exe -PassThru -RedirectStandardError (Join-Path $Work 'finish-trace.txt'); Start-Sleep 9
  $script:root = Get-AppWindow $app.Id 'EsyType'
  Invoke-El (Find-El $root 'EsyMeet*' $CT::Button -Like); Start-Sleep 1
}
function Quit { if ($app) { Stop-Process -Id $app.Id -Force -ErrorAction SilentlyContinue; Start-Sleep 1; $script:app = $null } }
function Prompt { Get-TopWindows 'EsyMeet' @($app.Id) | Select-Object -First 1 }
function PromptText { $p = Prompt; if ($p) { for ($i = 0; $i -lt 10; $i++) { $t = (Find-All $p $CT::Text | ForEach-Object { $_.Current.Name }) -join ' '; if ($t) { return $t }; Start-Sleep -Milliseconds 200 } } }
function PromptButton($name) { $p = Prompt; if ($p) { Find-El $p $name $CT::Button -Tries 15 } }
# Waits until the prompt shows text matching $pattern (or is hidden, with -Hidden), up to $seconds; seconds taken, or $null.
function WaitFor([double]$seconds, [string]$pattern, [switch]$Hidden) {
  $t0 = Get-Date
  while (((Get-Date) - $t0).TotalSeconds -lt $seconds) {
    if ($Hidden) { if (-not (Prompt)) { return ((Get-Date) - $t0).TotalSeconds } }
    elseif ((PromptText) -match $pattern) { return ((Get-Date) - $t0).TotalSeconds }
    Start-Sleep -Milliseconds 250
  }
  $null
}
function StartSession { Invoke-El (Find-El $root 'Start transcription' $CT::Button); Get-Date }

$app = $null; $m = $null
try {
  # 1. Nobody speaks: the question comes after the silence, and unanswered it stops the transcription
  Launch
  $t0 = StartSession
  $asked = WaitFor 40 'Meeting finished\?'
  $at = ((Get-Date) - $t0).TotalSeconds
  Check 'Silence: "Meeting finished?" appears' ([bool]$asked) ("{0:N0} s after Start (silence set to 20 s)" -f $at)
  Check '... not before the silence time' ($at -ge 18) ("{0:N1} s" -f $at)
  Check '... with Stop transcription and Not finished' ((PromptButton 'Stop transcription in 5 seconds') -and (PromptButton 'Not finished')) "'$(PromptText)'"
  $t1 = Get-Date
  $stopped = WaitFor 12 'Transcription stopped'
  $took = ((Get-Date) - $t1).TotalSeconds
  Check 'Unanswered: the transcription stops after the 5 s countdown' ($stopped -and (Status) -eq 'done' -and $took -ge 4 -and $took -le 9) ("{0:N1} s; meeting {1}" -f $took, (Status))
  Check '... says so, then goes' ([bool]$stopped -and [bool](WaitFor 6 '' -Hidden)) ''
  Check '... and the page is ready for the next meeting' ([bool](Find-El $root 'Start transcription' $CT::Button -Tries 5)) ''

  # 2. Not finished: keeps going, and asks again after another stretch of silence
  $t0 = StartSession
  [void](WaitFor 40 'Meeting finished\?')
  Invoke-El (PromptButton 'Not finished'); $t1 = Get-Date
  Check 'Not finished: the question goes' ([bool](WaitFor 3 '' -Hidden)) ''
  Start-Sleep 3
  Check '... the transcription goes on' ((Status) -eq 'recording' -and (Find-El $root 'Pause' $CT::Button -Tries 3)) "meeting $(Status)"
  $again = WaitFor 40 'Meeting finished\?'
  $gap = ((Get-Date) - $t1).TotalSeconds
  Check '... and it asks again after another silence' ($again -and $gap -ge 18) ("{0:N0} s after Not finished" -f $gap)
  Invoke-El (PromptButton 'Stop transcription in 5 seconds')
  Start-Sleep 2
  Check 'Clicking Stop transcription stops at once' ((Status) -eq 'done' -and -not (Prompt)) "meeting $(Status)"
  Quit

  # 3. The countdown set to 10 s
  Launch -finishSecs 10
  [void](StartSession)
  [void](WaitFor 40 'Meeting finished\?'); $t1 = Get-Date
  Check 'Countdown 10 s: the button says so' ([bool](PromptButton 'Stop transcription in 10 seconds')) ''
  [void](WaitFor 20 'Transcription stopped')
  $took = ((Get-Date) - $t1).TotalSeconds
  Check '... and stops after about 10 s' ($took -ge 9 -and $took -le 14 -and (Status) -eq 'done') ("{0:N1} s" -f $took)
  Quit

  # 4. People talking: no question
  Launch -system $talk
  [void](StartSession)
  $asked = WaitFor 60 'Meeting finished\?'
  Check 'While people talk (60 s of the talk), it does not ask' (-not $asked) ''
  Invoke-El (Find-El $root 'Stop' $CT::Button); Start-Sleep 1
  Quit

  # 5. The call ends: the meeting app lets go of the microphone
  Launch -quietSecs 600 -MeetApp
  $m = Start-Process $Meet -ArgumentList 25, "`"$scratch`"" -PassThru -WindowStyle Hidden
  [void](WaitFor 20 'Meeting detected')
  Invoke-El (PromptButton 'Start transcription'); Start-Sleep 2
  Check 'Started from the detected meeting app' ((Status) -eq 'recording') "meeting $(Status)"
  $m.WaitForExit(40000) | Out-Null; $t1 = Get-Date
  Remove-Item (Join-Path $scratch '*') -Force -ErrorAction SilentlyContinue   # the stand-in's microphone recording
  $asked = WaitFor 20 'Meeting finished\?.*Test meeting'
  $at = ((Get-Date) - $t1).TotalSeconds
  Check 'Call ended: "Meeting finished? - Test meeting" appears' ([bool]$asked) ("{0:N0} s after the call ended (grace set to 5 s)" -f $at)
  Invoke-El (PromptButton 'Stop transcription in 5 seconds'); Start-Sleep 2
  Check '... and Stop transcription stops it' ((Status) -eq 'done') "meeting $(Status)"
} catch {
  "STOPPED: $($_.Exception.Message) at line $($_.InvocationInfo.ScriptLineNumber): $($_.InvocationInfo.Line.Trim())"
} finally {
  if ($m) { Stop-Process -Id $m.Id -Force -ErrorAction SilentlyContinue }
  Quit
  foreach ($k in 'ESYTYPE_TEST_MEET_SYSTEM_FILE', 'ESYTYPE_TEST_MEET_MIC_FILE', 'ESYTYPE_TEST_MEET_QUIET_SECS', 'ESYTYPE_TEST_MEET_END_GRACE_SECS', 'ESYTYPE_TEST_MEET_EXE') { Remove-Item "Env:$k" -ErrorAction SilentlyContinue }
  Remove-Item $lad, $scratch, $silence -Recurse -Force -ErrorAction SilentlyContinue
}
$results | ConvertTo-Json | Set-Content (Join-Path $Work 'meet-finish-results.json')
"`n{0} of {1} checks passed" -f @($results | Where-Object Pass).Count, $results.Count
