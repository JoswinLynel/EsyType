# EsyMeet 9.1: a long talk transcribed piece by piece. Windows' voice reads a meeting-style script; the test build takes
# it as the PC's sound from a file (ESYTYPE_TEST_MEET_SYSTEM_FILE, real-time pace, nothing plays aloud). Checks the
# joined "Others" transcript against the script (word error rate), words doubled where pieces join, how soon the first
# line appears, and that the pieces keep up. The "You" side is the real room: its lines are counted, never printed.
param(
  [string]$Exe = "D:\AI Projects\Tools\e2e\bin\esytype-e2e.exe",
  [string]$Work = "D:\AI Projects\Tools\e2e",
  [switch]$Long,   # long sentences with only comma pauses, so most pieces are cut mid-talk (the 15 s cut, 7 Dec)
  [string]$Tag = '',   # names the results file, to compare two builds
  [string]$Model = 'base',   # e.g. 'fast' with -ModelsDir holding en-ru-uk.tzf.gz
  [string]$ModelsDir = ''
)
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.Speech, UIAutomationClient, UIAutomationTypes
. (Join-Path $PSScriptRoot 'uia.ps1')
$results = [System.Collections.Generic.List[object]]::new()
function Check($name, $ok, $detail) { $results.Add([pscustomobject]@{ Test = $name; Pass = [bool]$ok; Detail = "$detail" }); "{0,-60} {1}  {2}" -f $name, $(if ($ok) { 'PASS' } else { 'FAIL' }), $detail }

$script = @(
  'Good morning everyone, thanks for joining the weekly project meeting.',
  'Let us start with the launch, which is planned for the second of December.',
  'Priya has finished the new website, and the pages are ready for review.',
  'Tom will send the newsletter to our customers on the morning of the launch.',
  'The quarterly figures came in yesterday and they look better than we expected.',
  'Sales grew by twelve percent, mostly from the new subscription plans.',
  'We still need to decide who will answer support questions during the first week.',
  'I suggest that the whole team shares the support inbox for those five days.',
  'Next, the budget for the spring campaign needs to be approved by Friday.',
  'Please send me your estimates by Wednesday afternoon at the latest.',
  'The design team asked for more time to finish the new product photographs.',
  'We agreed to move the photo shoot to the following Tuesday.',
  'Finally, remember that the office will be closed on Monday for maintenance.',
  'For the record, the people who joined today were Anna, Ben, Carla, David, Emma, Frank, Grace, Henry, Irene, James, Karen, Liam, Maria, Noah, Olivia, Peter, Rachel, Sam, Tina and Victor, and every one of them agreed with the plan, the budget, the dates and the next steps that we discussed this morning.',   # about 18 s with only comma pauses: forces a cut at 15 s and a stitched join
  'Thank you all, and let us meet again at the same time next week.'
)
if ($Long) {
  $script = @(
    'When we looked at the numbers for the last quarter, we saw that the new customers came mostly from the online shop, from the partner programme in Manchester, from the trade fair in Birmingham, and from the small advertising campaign that Laura ran on social media in October, which cost far less than we had planned.',
    'The plan for next year is to open a second office, to hire two more engineers and a designer, to rebuild the booking system so that customers can change their own appointments, and to move all of our invoices, contracts and customer records into one place that the whole team can search.',
    'Before we decide anything about the second office, I would like each of you to write down what you need, how many desks, which tools, what kind of meeting rooms, and how often you would actually work there, because the rent in the city centre has gone up again this year.',
    'On the support side, the number of tickets went down by a third after the new help pages went live, the average reply time is now under two hours, and the most common question is still how to reset a password, so we will add a clearer button to the login page next week.',
    'To finish, I want to thank Daniel for organising the summer party, Fatima for the new training guide, George for fixing the printer at last, and everyone else for a very good year, and I hope you all have a restful holiday with your families and friends.'
  )
}
$reference = $script -join ' ' 
$lad = Join-Path $Work 'localappdata-transcript'; $data = Join-Path $lad 'EsyAI\EsyType'
if (Test-Path $lad) { Remove-Item $lad -Recurse -Force }
New-Item -ItemType Directory -Force $data | Out-Null
if (-not $ModelsDir) { $ModelsDir = Join-Path $Work 'restart-models' }
[ordered]@{ model = $Model; models_dir = $ModelsDir; start_with_windows = $false; meet_detect = $false } | ConvertTo-Json | Set-Content (Join-Path $data 'settings.json') -Encoding ascii

# the talk, 16 kHz mono f32
$wav = Join-Path $Work 'transcript-talk.wav'; $talk = Join-Path $Work 'transcript-talk.f32'
$voice = New-Object System.Speech.Synthesis.SpeechSynthesizer; $voice.SelectVoice('Microsoft Hazel Desktop')
$fmt = New-Object System.Speech.AudioFormat.SpeechAudioFormatInfo(16000, [System.Speech.AudioFormat.AudioBitsPerSample]::Sixteen, [System.Speech.AudioFormat.AudioChannel]::Mono)
$voice.SetOutputToWaveFile($wav, $fmt); $voice.Speak($reference); $voice.SetOutputToNull()
$b = [IO.File]::ReadAllBytes($wav); $at = 12; while ([Text.Encoding]::ASCII.GetString($b, $at, 4) -ne 'data') { $at += 8 + [BitConverter]::ToInt32($b, $at + 4) }
$n = [BitConverter]::ToInt32($b, $at + 4) / 2; $f = New-Object float[] ($n + 16000)
for ($k = 0; $k -lt $n; $k++) { $f[$k] = [BitConverter]::ToInt16($b, $at + 8 + 2 * $k) / 32768.0 }
$o = New-Object byte[] ($f.Length * 4); [Buffer]::BlockCopy($f, 0, $o, 0, $o.Length); [IO.File]::WriteAllBytes($talk, $o)
$talkSecs = $f.Length / 16000.0

$env:LOCALAPPDATA = $lad; $env:ESYTYPE_TEST_MEET_SYSTEM_FILE = $talk
$app = Start-Process $Exe -PassThru -RedirectStandardError (Join-Path $Work 'transcript-trace.txt'); Start-Sleep 9
function Lines {
  $list = Find-El $root 'Transcript' $CT::List -Tries 2
  if (-not $list) { return @() }
  @(Find-All $list $CT::ListItem | ForEach-Object {
    $t = $_.Current.Name
    if ($t -match '^(You|Others)\s*(\d+:\d\d)\s*(.*)$') { [pscustomobject]@{ Who = $Matches[1]; At = $Matches[2]; Text = $Matches[3] } }
  })
}
try {
  $root = Get-AppWindow $app.Id 'EsyType'
  Invoke-El (Find-El $root 'EsyMeet' $CT::Button -Like); Start-Sleep 1
  Invoke-El (Find-El $root 'Start transcription' $CT::Button); $t0 = Get-Date
  $first = $null; $maxBehind = 0
  while (((Get-Date) - $t0).TotalSeconds -lt $talkSecs + 20) {
    Start-Sleep 1
    $others = @(Lines | Where-Object Who -eq 'Others')
    if (-not $first -and $others.Count) { $first = ((Get-Date) - $t0).TotalSeconds }
    $txt = (Find-All $root $CT::Text | ForEach-Object { $_.Current.Name }) -join ' '
    if ($txt -match 'Catching up: (\d+)') { $maxBehind = [math]::Max($maxBehind, [int]$Matches[1]) }
  }
  $all = @(Lines)
  $others = @($all | Where-Object Who -eq 'Others')
  $hyp = ($others | ForEach-Object Text) -join ' '
  $score = python -I -c @"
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
doubled = sum(1 for g in set(hg) if hg.count(g) > max(1, rg.count(g)))  # a 4-word run heard more often than the script says it
print(f'{d[len(h)] / max(1, len(r)):.4f} {doubled} {len(r)} {len(h)}')
"@ $reference $hyp
  $wer, $doubled, $rw, $hw = $score -split ' '
  Check 'The talk is transcribed in pieces, in order' ($others.Count -ge $(if ($Long) { 8 } else { 5 })) "$($others.Count) pieces over $([math]::Round($talkSecs)) s"
  Check 'Word error rate of the joined transcript at most 5%' ([double]$wer -le 0.05) ("{0:P1} ({1} words heard, {2} in the script)" -f [double]$wer, $hw, $rw)
  Check 'No words doubled where pieces join' ([int]$doubled -eq 0) "$doubled repeated 4-word runs"
  Check 'The first line appears within 20 s of the talk starting' ($first -and $first -le 20) ("{0:N1} s" -f $first)
  Check 'Transcription keeps up (never more than 3 pieces waiting)' ($maxBehind -le 3) "at most $maxBehind waiting"
  "    your room's microphone lines (not printed): $(@($all | Where-Object Who -eq 'You').Count)"
  ($others | ForEach-Object { "    $($_.At)  $($_.Text)" })
  Invoke-El (Find-El $root 'Stop' $CT::Button); Start-Sleep 1
} catch {
  "STOPPED: $($_.Exception.Message) at line $($_.InvocationInfo.ScriptLineNumber): $($_.InvocationInfo.Line.Trim())"
} finally {
  Stop-Process -Id $app.Id -Force -ErrorAction SilentlyContinue; Start-Sleep 1
  Remove-Item Env:ESYTYPE_TEST_MEET_SYSTEM_FILE -ErrorAction SilentlyContinue
  Remove-Item $lad -Recurse -Force -ErrorAction SilentlyContinue   # the session's audio and the room's lines
}
$results | ConvertTo-Json | Set-Content (Join-Path $Work "meet-transcript$Tag-results.json")
"`n{0} of {1} checks passed" -f @($results | Where-Object Pass).Count, $results.Count
