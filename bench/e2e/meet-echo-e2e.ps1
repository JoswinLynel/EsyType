# EsyMeet 9.3: echo and names. Windows' voices make a meeting: "Others" (Hazel) is the PC sound; the microphone file is
# what a microphone beside the speakers would hear (meet-echo-mix.py: the PC sound later, quieter, with reverb and
# noise) plus your own voice (David): two sentences in the gaps and one said over the others. Both come from files
# (ESYTYPE_TEST_MEET_MIC_FILE, ESYTYPE_TEST_MEET_SYSTEM_FILE): nothing plays aloud and the real microphone is not used.
# Checks: echo skipped, none of your sentences lost, the others' transcript unchanged, and the sides named as set.
param(
  [string]$Exe = "D:\AI Projects\Tools\e2e\bin\esytype-e2e.exe",
  [string]$Work = "D:\AI Projects\Tools\e2e",
  [int]$DelayMs = 150
)
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.Speech
. (Join-Path $PSScriptRoot 'uia.ps1')
$results = [System.Collections.Generic.List[object]]::new()
function Check($name, $ok, $detail) { $results.Add([pscustomobject]@{ Test = $name; Pass = [bool]$ok; Detail = "$detail" }); "{0,-62} {1}  {2}" -f $name, $(if ($ok) { 'PASS' } else { 'FAIL' }), $detail }

$others = @(
  'Good morning everyone, thanks for joining the weekly project meeting.',
  'Let us start with the launch, which is planned for the second of December.',
  'Priya has finished the new website, and the pages are ready for review.',
  'The quarterly figures came in yesterday and they look better than we expected.',
  'Sales grew by twelve percent, mostly from the new subscription plans.',
  'Next, the budget for the spring campaign needs to be approved by Friday.',
  'Finally, remember that the office will be closed on Monday for maintenance.'
)
$yours = @(
  'Before we move on, I would like to add one thing about the website.',
  'I can look after the support inbox on Monday and Tuesday.',
  'Sorry, a quick question about the budget for the campaign.'
)
$names = @{ you = 'Jordan'; others = 'Team' }

# the voices, then the room
$audio = Join-Path $Work 'echo-audio'; if (Test-Path $audio) { Remove-Item $audio -Recurse -Force }; New-Item -ItemType Directory $audio | Out-Null
$fmt = New-Object System.Speech.AudioFormat.SpeechAudioFormatInfo(16000, [System.Speech.AudioFormat.AudioBitsPerSample]::Sixteen, [System.Speech.AudioFormat.AudioChannel]::Mono)
$voice = New-Object System.Speech.Synthesis.SpeechSynthesizer
foreach ($set in @(@('others', 'Microsoft Hazel Desktop', $others), @('you', 'Microsoft David Desktop', $yours))) {
  $voice.SelectVoice($set[1])
  for ($k = 0; $k -lt $set[2].Count; $k++) { $voice.SetOutputToWaveFile((Join-Path $audio "$($set[0])-$($k + 1).wav"), $fmt); $voice.Speak($set[2][$k]) }
}
$voice.SetOutputToNull(); $voice.Dispose()
$timeline = python -I (Join-Path $PSScriptRoot 'meet-echo-mix.py') $audio $audio $DelayMs | ConvertFrom-Json
$secs = (Get-Item (Join-Path $audio 'system.f32')).Length / 4 / 16000.0

$lad = Join-Path $Work 'localappdata-echo'; $data = Join-Path $lad 'EsyAI\EsyType'
if (Test-Path $lad) { Remove-Item $lad -Recurse -Force }
New-Item -ItemType Directory -Force $data | Out-Null
[ordered]@{ model = 'base'; models_dir = (Join-Path $Work 'restart-models'); start_with_windows = $false; meet_detect = $false; meet_you = $names.you; meet_others = $names.others } |
  ConvertTo-Json | Set-Content (Join-Path $data 'settings.json') -Encoding ascii
$env:LOCALAPPDATA = $lad; $env:ESYTYPE_TEST_MEET_SYSTEM_FILE = Join-Path $audio 'system.f32'; $env:ESYTYPE_TEST_MEET_MIC_FILE = Join-Path $audio 'mic.f32'
$trace = Join-Path $Work 'echo-trace.txt'

function Lines {
  $rows = [System.Collections.Generic.List[object]]::new()
  $list = Find-El $root 'Transcript' $CT::List -Tries 2
  if ($list) {
    foreach ($e in (Find-All $list $CT::ListItem)) {
      if ($e.Current.Name -match "^($($names.you)|$($names.others)|You|Others)\s*(\d+:\d\d)\s*(.*)$") { $rows.Add([pscustomobject]@{ Who = $Matches[1]; At = $Matches[2]; Text = $Matches[3] }) }
    }
  }
  , $rows
}
# share of a sentence's words found in a text (after the same normalising as the word error rate)
function Found([string]$sentence, [string]$text) {
  [double](python -I -c @"
import sys
sys.path.insert(0, r'D:\AI Projects\Tools\bench\scripts')
from wer import norm
s, t = norm(sys.argv[1]), set(norm(sys.argv[2] + ' x'))
print(sum(w in t for w in s) / max(1, len(s)))
"@ $sentence "$text x")
}

$app = $null
try {
  $app = Start-Process $Exe -PassThru -RedirectStandardError $trace; Start-Sleep 9
  $root = Get-AppWindow $app.Id 'EsyType'
  Invoke-El (Find-El $root 'EsyMeet' $CT::Button -Like); Start-Sleep 1
  Invoke-El (Find-El $root 'Start transcription' $CT::Button); $t0 = Get-Date
  Check 'The sides are shown with the names set' ((Find-El $root $names.you -Tries 5) -and (Find-El $root $names.others -Tries 5)) "$($names.you), $($names.others)"
  while (((Get-Date) - $t0).TotalSeconds -lt $secs + 15) { Start-Sleep 1 }
  $all = Lines
  $page = ($root.FindAll([System.Windows.Automation.TreeScope]::Descendants, [System.Windows.Automation.Condition]::TrueCondition) | ForEach-Object { $_.Current.Name }) -join ' '
  $echoNote = if ($page -match 'Echo skipped:\s*(\d+)') { [int]$Matches[1] } else { 0 }
  Invoke-El (Find-El $root 'Stop' $CT::Button); Start-Sleep 2
  $mine = @($all | Where-Object Who -eq $names.you); $theirs = @($all | Where-Object Who -eq $names.others)
  $myText = ($mine.Text -join ' '); $theirText = ($theirs.Text -join ' ')
  Check 'Lines carry the names set' ($all.Count -gt 0 -and -not ($all | Where-Object { $_.Who -in 'You', 'Others' })) "$($mine.Count) $($names.you), $($theirs.Count) $($names.others)"
  # echo: none of the others' sentences comes back as yours (except where you talked over them)
  $leaked = @($others | Select-Object -SkipLast 2 | Where-Object { (Found $_ $myText) -ge 0.5 })
  Check 'Echo of the others is not transcribed as you' ($leaked.Count -eq 0) "$($leaked.Count) of $($others.Count - 2) sentences heard as yours"
  Check '... and the page says echo was skipped' ($echoNote -gt 0) "Echo skipped: $echoNote"
  for ($k = 0; $k -lt 2; $k++) {
    $f = Found $yours[$k] $myText
    Check "Your sentence $($k + 1) (in a gap) is kept" ($f -ge 0.8) ("{0:P0} of its words" -f $f)
  }
  $f = Found $yours[2] $myText
  Check 'Your sentence said over the others is kept' ($f -ge 0.8) ("{0:P0} of its words" -f $f)
  $f = ($others | ForEach-Object { Found $_ $theirText } | Measure-Object -Average).Average
  Check 'The others'' transcript is complete' ($f -ge 0.9) ("{0:P0} of their words" -f $f)
  $scores = @(Select-String -Path $trace -Pattern 'microphone piece at ([\d.]+) s: echo score ([\d.]+)' | ForEach-Object { [pscustomobject]@{ At = [double]$_.Matches[0].Groups[1].Value; Score = [double]$_.Matches[0].Groups[2].Value } })
  foreach ($s in $scores) {
    $who = @($timeline | Where-Object { $_.start -le $s.At + 3 -and $_.end -ge $s.At + 0.5 } | ForEach-Object { "$($_.who) $($_.file -replace '\.wav$')" }) -join ' + '
    "    microphone piece at {0,5:N1} s  score {1:N2}  ({2})" -f $s.At, $s.Score, $who
  }
} catch {
  "STOPPED: $($_.Exception.Message) at line $($_.InvocationInfo.ScriptLineNumber): $($_.InvocationInfo.Line.Trim())"
} finally {
  if ($app) { Stop-Process -Id $app.Id -Force -ErrorAction SilentlyContinue; Start-Sleep 1 }
  foreach ($k in 'ESYTYPE_TEST_MEET_SYSTEM_FILE', 'ESYTYPE_TEST_MEET_MIC_FILE') { Remove-Item "Env:$k" -ErrorAction SilentlyContinue }
  Remove-Item $lad -Recurse -Force -ErrorAction SilentlyContinue
}
$results | ConvertTo-Json | Set-Content (Join-Path $Work 'meet-echo-results.json')
"`n{0} of {1} checks passed" -f @($results | Where-Object Pass).Count, $results.Count
