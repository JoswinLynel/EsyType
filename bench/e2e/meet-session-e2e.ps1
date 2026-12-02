# EsyMeet 8.3: the meeting session, end to end, in the test build with its own profile. Start on the EsyMeet page;
# the timer runs; both sides are live; temporary audio is cut into 30 s pieces; Pause stops the capture and the timer;
# Resume records a new part; a dictation during the session types normally; no "Meeting detected" prompt during a
# session; Stop saves the meeting with its length and deletes its audio; a session cut off by a crash is marked
# Interrupted at the next start and its audio deleted. Keys go only to the test's own window. All audio this writes is
# in the test profile and deleted (by EsyType, then with the profile).
param(
  [string]$Exe = "D:\AI Projects\Tools\e2e\bin\esytype-e2e.exe",
  [string]$Work = "D:\AI Projects\Tools\e2e",
  [string]$Meet = "D:\AI Projects\Tools\bench\meet-target\release\meet-capture.exe"
)
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.Speech, UIAutomationClient, UIAutomationTypes
. (Join-Path $PSScriptRoot 'uia.ps1')
Add-Type @"
using System; using System.Runtime.InteropServices;
public static class Ms {
  [DllImport("user32.dll")] public static extern void keybd_event(byte vk, byte scan, uint flags, UIntPtr extra);
  [DllImport("user32.dll")] public static extern IntPtr GetForegroundWindow();
  [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr h);
  [DllImport("user32.dll")] public static extern IntPtr FindWindow(string c, string t);
  [DllImport("user32.dll")] public static extern uint GetWindowThreadProcessId(IntPtr h, out uint pid);
  public static void Down(byte v) { keybd_event(v, 0, 0, UIntPtr.Zero); } public static void Up(byte v) { keybd_event(v, 0, 2, UIntPtr.Zero); }
  public static void Tap(byte v) { Down(v); Up(v); }
}
"@
$results = [System.Collections.Generic.List[object]]::new()
function Check($name, $ok, $detail) { $results.Add([pscustomobject]@{ Test = $name; Pass = [bool]$ok; Detail = "$detail" }); "{0,-64} {1}  {2}" -f $name, $(if ($ok) { 'PASS' } else { 'FAIL' }), $detail }

$lad = Join-Path $Work 'localappdata-session'; $data = Join-Path $lad 'EsyAI\EsyType'
if (Test-Path $lad) { Remove-Item $lad -Recurse -Force }
New-Item -ItemType Directory -Force $data | Out-Null
[ordered]@{ model = 'base'; ptt = 'Ctrl+F8'; toggle = 'Ctrl+F7'; models_dir = (Join-Path $Work 'restart-models'); start_with_windows = $false } |
  ConvertTo-Json | Set-Content (Join-Path $data 'settings.json') -Encoding ascii
$db = Join-Path $data 'esytype.db'; $audio = Join-Path $data 'meeting-audio'; $current = Join-Path $Work 'session.f32'; $scratch = Join-Path $Work 'session-meet-capture'
$env:LOCALAPPDATA = $lad; $env:ESYTYPE_TEST_AUDIO = $current; $env:ESYTYPE_TEST_MEET_EXE = 'meet-capture.exe'

$voice = New-Object System.Speech.Synthesis.SpeechSynthesizer; $voice.SelectVoice('Microsoft Hazel Desktop')
function Say($text) {
  $wav = Join-Path $Work 'session-say.wav'
  $fmt = New-Object System.Speech.AudioFormat.SpeechAudioFormatInfo(16000, [System.Speech.AudioFormat.AudioBitsPerSample]::Sixteen, [System.Speech.AudioFormat.AudioChannel]::Mono)
  $voice.SetOutputToWaveFile($wav, $fmt); $voice.Speak($text); $voice.SetOutputToNull()
  $b = [IO.File]::ReadAllBytes($wav); $at = 12; while ([Text.Encoding]::ASCII.GetString($b, $at, 4) -ne 'data') { $at += 8 + [BitConverter]::ToInt32($b, $at + 4) }
  $n = [BitConverter]::ToInt32($b, $at + 4) / 2; $f = New-Object float[] ($n + 8000)
  for ($k = 0; $k -lt $n; $k++) { $f[$k] = [BitConverter]::ToInt16($b, $at + 8 + 2 * $k) / 32768.0 }
  $o = New-Object byte[] ($f.Length * 4); [Buffer]::BlockCopy($f, 0, $o, 0, $o.Length); [IO.File]::WriteAllBytes($current, $o)
}
function Window($title) {
  $f = Join-Path $Work "$title.txt"; Set-Content $f '' -Encoding ascii
  $p = Start-Process powershell.exe -ArgumentList '-NoProfile', '-ExecutionPolicy', 'Bypass', '-File', "`"$(Join-Path $PSScriptRoot 'target-window.ps1')`"", '-Out', "`"$f`"", '-Kind', 'RichTextBox', '-Title', $title -PassThru
  $h = [IntPtr]::Zero
  for ($i = 0; $i -lt 40 -and $h -eq [IntPtr]::Zero; $i++) { Start-Sleep -Milliseconds 250; $h = [Ms]::FindWindow([NullString]::Value, $title) }
  if ($h -eq [IntPtr]::Zero) { throw "Test window '$title' did not appear." }
  [pscustomobject]@{ P = $p; H = $h; F = $f }
}
function Text { for ($i = 0; $i -lt 40; $i++) { try { return ([IO.File]::ReadAllText($own.F)) -replace "`r", '' } catch { Start-Sleep -Milliseconds 25 } } }
function Front {
  for ($k = 0; $k -lt 8 -and [Ms]::GetForegroundWindow() -ne $own.H; $k++) {
    $fg = 0; [void][Ms]::GetWindowThreadProcessId([Ms]::GetForegroundWindow(), [ref]$fg)
    if ($k -gt 0 -and $fg -in @($own.P.Id, $app.Id)) { [Ms]::Tap(0x12) }
    [Ms]::SetForegroundWindow($own.H) | Out-Null; Start-Sleep -Milliseconds 400
  }
  if ([Ms]::GetForegroundWindow() -ne $own.H) {
    $fg = 0; [void][Ms]::GetWindowThreadProcessId([Ms]::GetForegroundWindow(), [ref]$fg)
    throw "Test window is not in front (front: process $fg $((Get-Process -Id $fg -ErrorAction SilentlyContinue).ProcessName)); no keys sent."
  }
}
# Rows as arrays of strings (tab-separated by Python; PowerShell 5.1's JSON reader unwraps one-item arrays).
function Sql([string]$q) {
  $rows = [System.Collections.Generic.List[object]]::new()
  & python -I -c "import sqlite3,sys; c=sqlite3.connect(sys.argv[1]); [print('	'.join('' if v is None else str(v) for v in r)) for r in c.execute(sys.argv[2])]" $db $q | ForEach-Object { $rows.Add([string[]]($_ -split "`t")) }
  , $rows   # a list, so one row stays a row
}
function Launch {
  $script:app = Start-Process $Exe -PassThru -RedirectStandardError (Join-Path $Work 'session-trace.txt'); Start-Sleep 9
  $script:root = Get-AppWindow $app.Id 'EsyType'
  Invoke-El (Find-El $root 'EsyMeet' $CT::Button -Like); Start-Sleep 1
}
function Texts { (@(Find-All $root $CT::Text) + @(Find-All $root $CT::ListItem) | ForEach-Object { $_.Current.Name }) -join ' | ' }   # list items carry their text as a name
function Has([string]$pattern, [double]$seconds = 5) { $t0 = Get-Date; while (((Get-Date) - $t0).TotalSeconds -lt $seconds) { if ((Texts) -match $pattern) { return $true }; Start-Sleep -Milliseconds 250 }; $false }
function Clock { $c = Find-All $root $CT::Text | Where-Object { $_.Current.Name -match '^\d+:\d\d(:\d\d)?$' } | Select-Object -First 1; if ($c) { $c.Current.Name } }
function Secs([string]$c) { if (-not $c) { return -1 }; $p = $c -split ':' | ForEach-Object { [int]$_ }; if ($p.Count -eq 3) { $p[0] * 3600 + $p[1] * 60 + $p[2] } else { $p[0] * 60 + $p[1] } }
function Pieces($id, $part) { @(Get-ChildItem (Join-Path $audio "$id\part-$part") -Filter *.f32 -ErrorAction SilentlyContinue | Sort-Object Name) }
function Prompt { Get-TopWindows 'EsyMeet' @($app.Id) | Select-Object -First 1 }

$own = Window 'esytype-session-own'
$m = $null
Launch
try {
  # 1. The page, idle
  Check 'EsyMeet page: Start transcription, and no meetings yet' ([bool](Find-El $root 'Start transcription' $CT::Button) -and (Has 'No meetings yet')) ''
  # 2. Start: recording, the timer runs, both sides live
  Invoke-El (Find-El $root 'Start transcription' $CT::Button)
  Check 'Start: the page shows Recording' (Has 'Recording' 5) ''
  $c1 = Secs (Clock); Start-Sleep 3; $c2 = Secs (Clock)
  Check 'The timer runs' ($c2 -ge $c1 + 2) "$c1 s -> $c2 s"
  Check 'You and Others are shown with their devices' ((Has 'You') -and (Has 'Others') -and -not ((Texts) -match 'Not available')) ''
  $row = (Sql "SELECT id, status FROM meetings ORDER BY id DESC LIMIT 1")[0]
  $id = $row[0]
  Check 'A meeting row is saved, status recording' ($row[1] -eq 'recording') "id $id, $($row[1])"
  # 3. Temporary audio in 30 s pieces
  Start-Sleep 30
  $p0 = Pieces $id 0
  # (9.2: a finished piece is deleted once transcribed, so the first may already be gone; meet-save-e2e.ps1 checks that)
  Check 'Audio is cut into 30 s pieces (microphone and PC sound)' (($p0.Name -contains 'mic-00001.f32') -and ($p0.Name -contains 'system-00001.f32')) (($p0.Name) -join ', ')
  Check 'No piece is longer than 30 s (480,000 samples)' (-not ($p0 | Where-Object Length -gt (480000 * 4))) ''
  # 4. No prompt during a session, even when a meeting app uses the microphone
  $m = Start-Process $Meet -ArgumentList 20, "`"$scratch`"" -PassThru -WindowStyle Hidden
  Start-Sleep 12
  Check 'No "Meeting detected" prompt while a session is open' (-not (Prompt)) ''
  # 5. A dictation during the session types normally
  Say 'Dictation works while the meeting is recorded.'
  $n = (Sql "SELECT count(*) FROM transcripts")[0][0]
  Front; try { [Ms]::Down(0x11); [Ms]::Down(0x77); Start-Sleep -Milliseconds 900 } finally { [Ms]::Up(0x77); [Ms]::Up(0x11) }
  for ($i = 0; $i -lt 240 -and (Sql "SELECT count(*) FROM transcripts")[0][0] -eq $n; $i++) { Start-Sleep -Milliseconds 250 }; Start-Sleep 0.7
  Check 'A dictation during the session types normally' ((Text) -match 'meeting is recorded') "'$(Text)'"
  Check '... and the session keeps recording' ((Has 'Recording') -and (Secs (Clock)) -gt $c2) "$(Clock)"
  # 6. Pause: capture and timer stop
  Invoke-El (Find-El $root 'Pause' $CT::Button)
  Check 'Pause: the page shows Paused' (Has 'Paused' 5) ''
  Start-Sleep 1
  $size1 = (Pieces $id 0 | Measure-Object Length -Sum).Sum; $t1 = Secs (Clock); Start-Sleep 3
  $size2 = (Pieces $id 0 | Measure-Object Length -Sum).Sum; $t2 = Secs (Clock)
  Check 'Paused: nothing more is recorded and the timer stands still' ($size1 -eq $size2 -and $t1 -eq $t2) "$t1 s, $t2 s"
  Check 'Paused is saved, with the time so far' ((Sql "SELECT status, duration_ms FROM meetings WHERE id = $id")[0][0] -eq 'paused') ''
  # 7. Resume: a new part
  Invoke-El (Find-El $root 'Resume' $CT::Button); Start-Sleep 3
  Check 'Resume: recording again, into a new part' ((Has 'Recording') -and (Pieces $id 1).Count -ge 2) ''
  $before = Secs (Clock)
  # 8. Stop: saved with its length; audio deleted
  Invoke-El (Find-El $root 'Stop' $CT::Button); Start-Sleep 2
  $r = (Sql "SELECT status, duration_ms, ended_at FROM meetings WHERE id = $id")[0]
  Check 'Stop: saved as done, with the time recorded (pause left out)' ($r[0] -eq 'done' -and [math]::Abs([int64]$r[1] / 1000 - $before) -le 3 -and $r[2]) "$([int64]$r[1] / 1000) s against $before s on the clock"
  Check '... its temporary audio is deleted' (-not (Test-Path (Join-Path $audio $id))) ''
  Check '... and it is listed under Meeting history' (Has 'Meeting.{0,4}(Mon|Tue|Wed|Thu|Fri|Sat|Sun)') "'$(Texts)'"
  # 9. A session cut off by a crash: interrupted at the next start, its audio transcribed and deleted
  Invoke-El (Find-El $root 'Start transcription' $CT::Button); Start-Sleep 15   # past the first 10 s save (checked every 2 s)
  $cut = (Sql "SELECT id FROM meetings ORDER BY id DESC LIMIT 1")[0][0]
  $had = Test-Path (Join-Path $audio $cut)
  Stop-Process -Id $app.Id -Force; Start-Sleep 2
  Launch
  $r = (Sql "SELECT status, duration_ms FROM meetings WHERE id = $cut")[0]
  Check 'A session cut off by a crash is marked interrupted at the next start' ($r[0] -eq 'interrupted') "$($r[0])"
  Check '... keeping the time saved before the crash (every 10 s)' ([int64]$r[1] -ge 9000) "$([int64]$r[1] / 1000) s of about 15"
  for ($i = 0; $i -lt 60 -and (Test-Path (Join-Path $audio $cut)); $i++) { Start-Sleep 1 }   # 9.2: transcribed first, then deleted
  Check '... its leftover audio is transcribed, then deleted' ($had -and -not (Test-Path (Join-Path $audio $cut))) "had audio: $had; $i s"
  Check '... and the page shows it as Interrupted' (Has 'Interrupted') "'$(Texts)'"
} catch {
  "STOPPED: $($_.Exception.Message) at line $($_.InvocationInfo.ScriptLineNumber): $($_.InvocationInfo.Line.Trim())"
} finally {
  if ($m) { Stop-Process -Id $m.Id -Force -ErrorAction SilentlyContinue }
  if ($app) { Stop-Process -Id $app.Id -Force -ErrorAction SilentlyContinue }
  if ($own) { Stop-Process -Id $own.P.Id -Force -ErrorAction SilentlyContinue }
  foreach ($k in 0x11, 0x77) { [Ms]::Up($k) }
  Start-Sleep 1
  Remove-Item $scratch -Recurse -Force -ErrorAction SilentlyContinue
  Remove-Item $audio -Recurse -Force -ErrorAction SilentlyContinue   # any audio left by a failed run
  Remove-Item Env:ESYTYPE_TEST_MEET_EXE -ErrorAction SilentlyContinue
}
$results | ConvertTo-Json | Set-Content (Join-Path $Work 'meet-session-results.json')
"`n{0} of {1} checks passed" -f @($results | Where-Object Pass).Count, $results.Count
