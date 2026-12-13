# Dictation recovery (0.14): a dictation that cannot be transcribed keeps its recording, EsyType stays usable, and the
# recording can be discarded. Each part starts the test build once; the dictation is started by a test switch
# (ESYTYPE_TEST_DICTATE), not the keyboard, and every dictation here fails on purpose, so nothing is typed anywhere and
# the clipboard is not touched. (Try again copies the text: it is tested by hand or with the owner's permission.)
#  1. Transcription fails: the recording is kept on disk and Home says so, with Try again and Discard.
#  2. Discard asks first, then deletes the recording; the notice goes.
#  3. A crash inside a dictation: the recording is kept and EsyType keeps working (a page that needs the crashed lock opens).
#  4. The microphone is lost 1.5 s into an 8 s dictation: the recording stops at once and what was heard is kept.
#  5. Quit while a slow dictation is being transcribed: EsyType still closes, and the recording is kept for the next start.
#  6. Windows blocks the microphone: the pill says where to allow it and nothing is recorded.
param(
  [string]$Exe = "D:\AI Projects\Tools\e2e\bin\esytype-e2e.exe",
  [string]$Work = "D:\AI Projects\Tools\e2e",
  [string]$Audio = "D:\AI Projects\Tools\bench\audio\1320_10s.f32"
)
$ErrorActionPreference = 'Stop'
. (Join-Path $PSScriptRoot 'uia.ps1')
$results = [System.Collections.Generic.List[object]]::new()
function Check($name, $ok, $detail) { $results.Add([pscustomobject]@{ Test = $name; Pass = [bool]$ok; Detail = "$detail" }); "{0,-64} {1}  {2}" -f $name, $(if ($ok) { 'PASS' } else { 'FAIL' }), $detail }

$lad = Join-Path $Work 'localappdata-dictrec'; $data = Join-Path $lad 'EsyAI\EsyType'; $kept = Join-Path $data 'dictation-retry'
if (Test-Path $lad) { Remove-Item $lad -Recurse -Force }
New-Item -ItemType Directory -Force $data | Out-Null
[ordered]@{ model = 'base'; models_dir = (Join-Path $Work 'restart-models'); start_with_windows = $false; meet_detect = $false; sound_start = $false; sound_stop = $false } | ConvertTo-Json | Set-Content (Join-Path $data 'settings.json') -Encoding ascii
$env:LOCALAPPDATA = $lad
$env:ESYTYPE_TEST_AUDIO = $Audio
$switches = 'ESYTYPE_TEST_DICTATE', 'ESYTYPE_TEST_FAIL_DICTATION', 'ESYTYPE_TEST_PANIC_DICTATION', 'ESYTYPE_TEST_SLOW_DICTATION_SECS', 'ESYTYPE_TEST_QUIT_AFTER_SECS', 'ESYTYPE_TEST_MIC_LOST_MS', 'ESYTYPE_TEST_MIC_DENIED'

function Kept { @(Get-ChildItem $kept -Filter '*.f32' -ErrorAction SilentlyContinue | Sort-Object Name) }
function Secs($f) { [math]::Round($f.Length / 4 / 16000.0, 1) }
function Launch([hashtable]$set, [string]$name) {
  foreach ($k in $switches) { Remove-Item "Env:$k" -ErrorAction SilentlyContinue }
  foreach ($k in $set.Keys) { Set-Item "Env:$k" $set[$k] }
  $script:app = Start-Process $Exe -PassThru -RedirectStandardError (Join-Path $Work "dictrec-trace-$name.txt")
  $null = $app.Handle   # without it Windows PowerShell never reports the exit code
  $script:root = Get-AppWindow $app.Id 'EsyType'
}
function Close-App { if ($app -and -not $app.HasExited) { Stop-Process -Id $app.Id -Force; $app.WaitForExit(5000) | Out-Null }; Start-Sleep 1 }
# The confirmation's own Discard button: the notice has one too, so wait for the question and take the last one.
function Confirm-Discard {
  for ($i = 0; $i -lt 40; $i++) {
    $q = Find-El $root 'Discard this recording?' -Tries 1
    if ($q) { $b = @(Find-All $root $CT::Button | Where-Object { $_.Current.Name -eq 'Discard' }); Invoke-El $b[-1]; return 'Discard this recording?' }
    Start-Sleep -Milliseconds 100
  }
  throw 'no Discard question'
}
function WaitKept([int]$n, [int]$secs) { for ($i = 0; $i -lt $secs -and (Kept).Count -lt $n; $i++) { Start-Sleep 1 }; (Kept).Count }

$app = $null
try {
  # ---- 1. transcription fails
  Launch @{ ESYTYPE_TEST_DICTATE = '5'; ESYTYPE_TEST_FAIL_DICTATION = '1' } 'fail'
  $n = WaitKept 1 30
  $clip = Secs (Get-Item $Audio)   # the test build hands over the whole file as the recording
  Check '1. Failed dictation: its recording is kept, all of it' ($n -eq 1 -and (Secs (Kept)[0]) -eq $clip) ("{0} file(s), {1} s of {2} s" -f $n, $(if ($n) { Secs (Kept)[0] }), $clip)
  $note = Find-El $root '*not finished*' -Like -Tries 10
  Check '1. Home says so, with Try again and Discard' ($note -and (Find-El $root 'Try again' $CT::Button -Tries 2) -and (Find-El $root 'Discard' $CT::Button -Tries 2)) $(if ($note) { $note.Current.Name })

  # ---- 2. Discard
  Invoke-El (Find-El $root 'Discard' $CT::Button)
  $asked = Confirm-Discard
  Start-Sleep 2
  Check '2. Discard asks first' ($asked -like '*Discard this recording*') ''
  Check '2. Discard deletes the recording and the notice goes' ((Kept).Count -eq 0 -and -not (Find-El $root '*not finished*' -Like -Tries 2)) "$((Kept).Count) left"
  Close-App

  # ---- 3. a crash inside a dictation
  Launch @{ ESYTYPE_TEST_DICTATE = '5'; ESYTYPE_TEST_PANIC_DICTATION = '1' } 'panic'
  $n = WaitKept 1 30
  Check '3. Crash in a dictation: its recording is kept' ($n -eq 1) "$n file(s)"
  Start-Sleep 2
  Check '3. EsyType is still running' (-not $app.HasExited) ''
  Invoke-El (Find-El $root 'Dictionary' $CT::Button -Like); Start-Sleep 2
  Check '3. ...and still works (the Dictionary opens)' (Find-El $root 'Add' $CT::Button -Like -Tries 10) ''
  Close-App
  Kept | ForEach-Object { Remove-Item -LiteralPath $_.FullName }

  # ---- 4. microphone lost mid-dictation
  Launch @{ ESYTYPE_TEST_DICTATE = '8'; ESYTYPE_TEST_MIC_LOST_MS = '1500'; ESYTYPE_TEST_FAIL_DICTATION = '1' } 'lost'
  $n = WaitKept 1 30
  $s = if ($n) { Secs (Kept)[0] } else { 0 }
  Check '4. Microphone lost: the recording stops at once, what was heard is kept' ($n -eq 1 -and $s -ge 1.3 -and $s -le 2) "$n file(s), $s s of an 8 s dictation"
  Close-App
  Kept | ForEach-Object { Remove-Item -LiteralPath $_.FullName }

  # ---- 5. Quit while transcribing
  Launch @{ ESYTYPE_TEST_DICTATE = '4'; ESYTYPE_TEST_SLOW_DICTATION_SECS = '60'; ESYTYPE_TEST_QUIT_AFTER_SECS = '12' } 'quit'
  $closed = $app.WaitForExit(40000)
  Check '5. Quit while transcribing: EsyType still closes' $closed $(if ($closed) { "exit code $($app.ExitCode)" } else { 'still running after 40 s' })
  # 0.14 crash recovery: it is already on disk as the dictation in progress (.active), back to Try again at the next start
  $onDisk = @(Get-ChildItem $kept -Include '*.f32', '*.active' -Recurse -ErrorAction SilentlyContinue)
  Check '5. ...and the recording is kept' ($onDisk.Count -eq 1 -and (Secs $onDisk[0]) -eq $clip) "$($onDisk.Name -join ', ')"
  Launch @{} 'restart'
  Invoke-El (Find-El $root 'Dictation' $CT::Button); Start-Sleep 1   # it reopens on the last page shown
  Check '5. Next start: Home offers to try it again' (Find-El $root '*not finished*' -Like -Tries 20) ''
  Close-App
  Kept | ForEach-Object { Remove-Item -LiteralPath $_.FullName }

  # ---- 6. Windows blocks the microphone
  Launch @{ ESYTYPE_TEST_DICTATE = '3'; ESYTYPE_TEST_MIC_DENIED = '1' } 'denied'
  $msg = $null
  for ($i = 0; $i -lt 30 -and -not $msg; $i++) {
    $h = [AppWin]::Find([uint32]$app.Id, 'EsyType recording')
    if ($h -ne [IntPtr]::Zero) { $msg = Find-El ($UA::FromHandle($h)) '*blocking the microphone*' -Like -Tries 1 }
    if (-not $msg) { Start-Sleep -Milliseconds 300 }
  }
  Check '6. Microphone blocked: the pill says where to allow it' $msg $(if ($msg) { $msg.Current.Name })
  Start-Sleep 6
  Check '6. ...and nothing is recorded or kept' ((Kept).Count -eq 0) ''
  Close-App
} catch {
  "STOPPED: $($_.Exception.Message) at line $($_.InvocationInfo.ScriptLineNumber): $($_.InvocationInfo.Line.Trim())"
} finally {
  Close-App
  foreach ($k in $switches + 'ESYTYPE_TEST_AUDIO') { Remove-Item "Env:$k" -ErrorAction SilentlyContinue }
  Remove-Item $lad -Recurse -Force -ErrorAction SilentlyContinue
}
$results | ConvertTo-Json | Set-Content (Join-Path $Work 'dictation-recovery-results.json')
"`n{0} of {1} checks passed" -f @($results | Where-Object Pass).Count, $results.Count
