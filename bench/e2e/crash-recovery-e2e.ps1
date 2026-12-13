# 0.14 crash recovery: a dictation's recording stays on disk until its words are safe (in History, or with History off
# typed), so a crash at any stage leaves it for Try again at the next start, without typing or saving anything twice.
#  A. Crash before transcription: next start offers Try again; Try again copies the text and saves it once.
#  B. Crash between transcription and typing: next start offers it; Discard deletes it.
#  C. A panic between transcription and typing: kept at once, EsyType keeps working, the next dictation is not affected.
#  D. Crash after typing, before the History save: typed once; next start offers it; Try again saves it, types nothing.
#  E. Crash after the History save, before the clean-up: next start sees it in History and deletes it (no duplicate).
#  F. History save fails: the typed dictation's recording is kept; Try again saves it once and counts it once in usage.
#  G. Typing fails: the text is in History (outcome failed), so nothing is kept.
#  H. A normal dictation: typed, saved once, nothing left on disk.
#  I. History off and typing fails: the recording is kept (the words reached nobody).
# Test build (crashes are its ESYTYPE_TEST_CRASH_AT switch: the process ends at that point, as in a crash), own data
# folder, own window (target-window.ps1); keys only to that window while it is in front; shortcuts Ctrl+F7/Ctrl+F8, so
# the installed EsyType can stay open. Try again copies to the clipboard: the caller backs it up (clip-guard.ps1).
param(
  [string]$Exe = "D:\AI Projects\Tools\e2e\bin\esytype-e2e.exe",
  [string]$Work = "D:\AI Projects\Tools\e2e",
  [string]$Audio = "D:\AI Projects\Tools\bench\audio\1320_10s.f32"
)
$ErrorActionPreference = 'Stop'
. (Join-Path $PSScriptRoot 'uia.ps1')
Add-Type -AssemblyName System.Windows.Forms
Add-Type @"
using System; using System.Runtime.InteropServices;
public static class K {
  [DllImport("user32.dll")] public static extern void keybd_event(byte vk, byte scan, uint flags, UIntPtr extra);
  [DllImport("user32.dll")] public static extern IntPtr GetForegroundWindow();
  [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr h);
  [DllImport("user32.dll")] public static extern IntPtr FindWindow(string c, string t);
}
"@
$results = [System.Collections.Generic.List[object]]::new()
function Check($name, $ok, $detail) { $results.Add([pscustomobject]@{ Test = $name; Pass = [bool]$ok; Detail = "$detail" }); "{0,-66} {1}  {2}" -f $name, $(if ($ok) { 'PASS' } else { 'FAIL' }), $detail }

$lad = Join-Path $Work 'localappdata-crashrec'; $data = Join-Path $lad 'EsyAI\EsyType'; $kept = Join-Path $data 'dictation-retry'
$db = Join-Path $data 'esytype.db'
if (Test-Path $lad) { Remove-Item $lad -Recurse -Force }
New-Item -ItemType Directory -Force $data | Out-Null
function Settings([bool]$history) {
  [ordered]@{ model = 'base'; models_dir = (Join-Path $Work 'restart-models'); start_with_windows = $false; meet_detect = $false; ptt = 'Ctrl+F8'; toggle = 'Ctrl+F7'; sound_start = $false; sound_stop = $false; history_enabled = $history } | ConvertTo-Json | Set-Content (Join-Path $data 'settings.json') -Encoding ascii
}
Settings $true
$env:LOCALAPPDATA = $lad; $env:ESYTYPE_TEST_AUDIO = $Audio
$switches = 'ESYTYPE_TEST_CRASH_AT', 'ESYTYPE_TEST_CRASH_PANIC', 'ESYTYPE_TEST_FAIL_HISTORY', 'ESYTYPE_TEST_FAIL_INSERT'
$word = 'hesitating'   # in the clip's text once

function Kept { @(Get-ChildItem $kept -Filter '*.f32' -ErrorAction SilentlyContinue) }
function Active { @(Get-ChildItem $kept -Filter '*.active' -ErrorAction SilentlyContinue) }
function Rows { if (-not (Test-Path $db)) { return 0 }; [int](python -I -c "import sqlite3,sys; print(sqlite3.connect(sys.argv[1]).execute('select count(*) from transcripts').fetchone()[0])" $db) }
function Usage { if (-not (Test-Path $db)) { return 0 }; [int](python -I -c "import sqlite3,sys; print(sqlite3.connect(sys.argv[1]).execute('select coalesce(sum(dictations),0) from usage_days').fetchone()[0])" $db) }
function LastOutcome { python -I -c "import sqlite3,sys; r=sqlite3.connect(sys.argv[1]).execute('select outcome from transcripts order by id desc limit 1').fetchone(); print(r[0] if r else '')" $db }

$textFile = Join-Path $Work "crashrec-text-$PID.txt"; Set-Content $textFile '' -Encoding ascii
$tgt = Start-Process powershell.exe -ArgumentList '-NoProfile', '-ExecutionPolicy', 'Bypass', '-File', "`"$(Join-Path $PSScriptRoot 'target-window.ps1')`"", '-Out', "`"$textFile`"", '-Kind', 'RichTextBox' -PassThru -NoNewWindow
$h = [IntPtr]::Zero
for ($i = 0; $i -lt 40 -and $h -eq [IntPtr]::Zero; $i++) { Start-Sleep -Milliseconds 250; $h = [K]::FindWindow([NullString]::Value, 'esytype-e2e-target') }
function Text { for ($i = 0; $i -lt 40; $i++) { try { return ([IO.File]::ReadAllText($textFile)).Trim() } catch [IO.IOException] { Start-Sleep -Milliseconds 25 } }; '' }
function Typed { ([regex]::Matches((Text), $word, 'IgnoreCase')).Count }
function Front { for ($i = 0; $i -lt 8; $i++) { if ([K]::GetForegroundWindow() -eq $h) { return $true }; [void](New-Object -ComObject WScript.Shell).AppActivate('esytype-e2e-target'); Start-Sleep -Milliseconds 300; [void][K]::SetForegroundWindow($h); Start-Sleep -Milliseconds 400 }; $false }
function Toggle { if (-not (Front)) { $f = [K]::GetForegroundWindow(); $fp = (Get-Process | Where-Object MainWindowHandle -eq $f | Select-Object -First 1).ProcessName; throw "the test window is not in front: no keys sent (in front: $fp, window $f)" }; [K]::keybd_event(0x11, 0, 0, [UIntPtr]::Zero); [K]::keybd_event(0x76, 0, 0, [UIntPtr]::Zero); [K]::keybd_event(0x76, 0, 2, [UIntPtr]::Zero); [K]::keybd_event(0x11, 0, 2, [UIntPtr]::Zero) }
# -Min: started as at sign-in, with no window, so its window cannot keep the front from the test window
function Launch([hashtable]$set, [string]$name, [switch]$Min) {
  foreach ($k in $switches) { Remove-Item "Env:$k" -ErrorAction SilentlyContinue }
  foreach ($k in $set.Keys) { Set-Item "Env:$k" $set[$k] }
  $a = @{ FilePath = $Exe; PassThru = $true; RedirectStandardError = (Join-Path $Work "crashrec-trace-$name.txt") }
  if ($Min) { $a.ArgumentList = '--minimized' }
  $script:app = Start-Process @a
  $null = $app.Handle   # without it Windows PowerShell never reports the exit code
  $script:root = if ($Min) { $null } else { Get-AppWindow $app.Id 'EsyType' }
  Start-Sleep 8   # model load
}
function Dictate { Toggle; Start-Sleep 3; Toggle }
function Close-App { if ($app -and -not $app.HasExited) { Stop-Process -Id $app.Id -Force; $app.WaitForExit(5000) | Out-Null }; Start-Sleep 1 }
function Crashed { $done = $app.WaitForExit(60000); $done -and $app.ExitCode -eq 3 }
function Settle([scriptblock]$until) { for ($i = 0; $i -lt 60 -and -not (& $until); $i++) { Start-Sleep -Milliseconds 500 }; Start-Sleep 2 }
function Home { Invoke-El (Find-El $root 'Dictation' $CT::Button); Start-Sleep 1 }
function Notice([int]$tries = 20) { [bool](Find-El $root '*not finished*' -Like -Tries $tries) }
function TryAgain {
  [Windows.Forms.Clipboard]::SetText('esytype-test-sentinel')
  Invoke-El (Find-El $root 'Try again' $CT::Button -Tries 20)
  $got = $null
  for ($i = 0; $i -lt 60 -and -not $got; $i++) { Start-Sleep -Milliseconds 500; $c = [Windows.Forms.Clipboard]::GetText(); if ($c -and $c -ne 'esytype-test-sentinel') { $got = $c } }
  Start-Sleep 2
  $got
}
# The confirmation's own Discard button: the notice has one too, so wait for the question and take the last one.
function Confirm-Discard {
  for ($i = 0; $i -lt 40; $i++) {
    $q = Find-El $root 'Discard this recording?' -Tries 1
    if ($q) { $b = @(Find-All $root $CT::Button | Where-Object { $_.Current.Name -eq 'Discard' }); Invoke-El $b[-1]; return 'Discard this recording?' }
    Start-Sleep -Milliseconds 100
  }
  throw 'no Discard question'
}
function Clear-Kept { @(Kept) + @(Active) | ForEach-Object { Remove-Item -LiteralPath $_.FullName } }
function Begin { Clear-Kept; $script:rows = Rows; $script:typed = Typed }   # each case starts with nothing kept

$app = $null
try {
  if ($h -eq [IntPtr]::Zero) { throw 'test window missing' }
  foreach ($case in @(@('A', 'transcribe', 'before transcription'), @('B', 'insert', 'between transcription and typing'))) {
    $id, $stage, $what = $case
    Begin
    Launch @{ ESYTYPE_TEST_CRASH_AT = $stage } "$id-crash" -Min
    Dictate
    Check "$id. Crash $what" (Crashed) "exit code $($app.ExitCode)"
    Check "$id. ...the recording is on disk, nothing typed or saved" ((Active).Count -eq 1 -and (Typed) -eq $typed -and (Rows) -eq $rows) "$((Active).Count) in progress, $((Kept).Count) kept"
    Launch @{} "$id-restart"; Home
    Check "$id. Next start: offered for Try again" ((Kept).Count -eq 1 -and (Active).Count -eq 0 -and (Notice)) "$((Kept).Count) kept"
    if ($id -eq 'A') {
      $got = TryAgain
      Check 'A. Try again copies the text, types nothing' ($got -match $word -and (Typed) -eq $typed) ''
      Check 'A. ...saves it to History once, and the recording goes' ((Rows) -eq $rows + 1 -and (Kept).Count -eq 0 -and (Active).Count -eq 0 -and -not (Notice 2)) "History +$((Rows) - $rows)"
    } else {
      Invoke-El (Find-El $root 'Discard' $CT::Button); $asked = Confirm-Discard; Start-Sleep 2
      Check 'B. Discard (asked first) deletes it, nothing saved' ($asked -eq 'Discard this recording?' -and (Kept).Count -eq 0 -and (Rows) -eq $rows -and -not (Notice 2)) "dialog '$asked', $((Kept).Count) kept"
    }
    Close-App
  }

  # C. a panic between transcription and typing
  Begin
  Launch @{ ESYTYPE_TEST_CRASH_AT = 'insert'; ESYTYPE_TEST_CRASH_PANIC = '1' } 'C' -Min
  Dictate; Settle { (Kept).Count -ge 1 }
  Check 'C. Panic after transcription: kept at once, nothing typed or saved' ((Kept).Count -eq 1 -and (Active).Count -eq 0 -and (Typed) -eq $typed -and (Rows) -eq $rows -and -not $app.HasExited) "$((Kept).Count) kept"
  Dictate; Settle { (Typed) -gt $typed }
  Check 'C. ...the next dictation types and saves normally' ((Typed) -eq $typed + 1 -and (Rows) -eq $rows + 1 -and (Kept).Count -eq 1 -and (Active).Count -eq 0) "typed $((Typed) - $typed), History +$((Rows) - $rows)"
  Close-App; Clear-Kept

  # D. crash after typing, before the History save
  Begin
  Launch @{ ESYTYPE_TEST_CRASH_AT = 'history' } 'D-crash' -Min
  Dictate
  $crashed = Crashed; Settle { (Typed) -gt $typed }   # the test window saves its text a moment after a paste
  Check 'D. Crash after typing, before the History save' ($crashed -and (Typed) -eq $typed + 1 -and (Rows) -eq $rows -and (Active).Count -eq 1) "exit $($app.ExitCode), typed $((Typed) - $typed)"
  Launch @{} 'D-restart'; Home
  Check 'D. Next start: offered for Try again' ((Kept).Count -eq 1 -and (Notice)) ''
  $got = TryAgain
  Check 'D. Try again saves it once and types nothing more' ($got -match $word -and (Rows) -eq $rows + 1 -and (Typed) -eq $typed + 1 -and (Kept).Count -eq 0) "History +$((Rows) - $rows), typed $((Typed) - $typed)"
  Close-App

  # E. crash after the History save, before the clean-up
  Begin
  Launch @{ ESYTYPE_TEST_CRASH_AT = 'cleanup' } 'E-crash' -Min
  Dictate
  $crashed = Crashed; Settle { (Typed) -gt $typed }
  Check 'E. Crash after the History save, before the clean-up' ($crashed -and (Typed) -eq $typed + 1 -and (Rows) -eq $rows + 1 -and (Active).Count -eq 1) "exit $($app.ExitCode)"
  Launch @{} 'E-restart'; Home
  Check 'E. Next start: found in History, deleted, not offered again' ((Kept).Count -eq 0 -and (Active).Count -eq 0 -and -not (Notice 4) -and (Rows) -eq $rows + 1) "$((Kept).Count) kept, History +$((Rows) - $rows)"
  Close-App

  # F. the History save fails
  Begin; $used = Usage
  Launch @{ ESYTYPE_TEST_FAIL_HISTORY = '1' } 'F' -Min
  Dictate; Settle { (Kept).Count -ge 1 }
  Close-App; Launch @{} 'F-restart'; Home
  Check 'F. History save fails: typed, and the recording is kept' ((Typed) -eq $typed + 1 -and (Rows) -eq $rows -and (Kept).Count -eq 1 -and (Notice)) "typed $((Typed) - $typed), $((Kept).Count) kept"
  $got = TryAgain
  Check 'F. Try again saves it once' ($got -match $word -and (Rows) -eq $rows + 1 -and (Typed) -eq $typed + 1 -and (Kept).Count -eq 0) "History +$((Rows) - $rows)"
  Check 'F. ...and usage counts the dictation once, not twice' ((Usage) -eq $used + 1) "usage +$((Usage) - $used)"
  Close-App

  # G. typing fails, History on
  Begin
  Launch @{ ESYTYPE_TEST_FAIL_INSERT = '1' } 'G' -Min
  Dictate; Settle { (Rows) -gt $rows }
  Check 'G. Typing fails: in History as failed, nothing kept' ((Rows) -eq $rows + 1 -and (LastOutcome) -eq 'failed' -and (Typed) -eq $typed -and (Kept).Count -eq 0 -and (Active).Count -eq 0) "outcome $(LastOutcome)"

  # H. a normal dictation (same run)
  Remove-Item Env:ESYTYPE_TEST_FAIL_INSERT
  Begin
  Dictate; Settle { (Typed) -gt $typed }
  Check 'H. Normal dictation: typed and saved once, nothing left on disk' ((Typed) -eq $typed + 1 -and (Rows) -eq $rows + 1 -and @(Get-ChildItem $kept -File -ErrorAction SilentlyContinue).Count -eq 0) "outcome $(LastOutcome)"
  Close-App

  # I. History off, typing fails
  Settings $false
  Begin
  Launch @{ ESYTYPE_TEST_FAIL_INSERT = '1' } 'I' -Min
  Dictate; Settle { (Kept).Count -ge 1 }
  Check 'I. History off and typing fails: the recording is kept' ((Kept).Count -eq 1 -and (Rows) -eq $rows -and (Typed) -eq $typed) "$((Kept).Count) kept"
  Remove-Item Env:ESYTYPE_TEST_FAIL_INSERT
  $typed = Typed
  Dictate; Settle { (Typed) -gt $typed }
  Check 'I. History off, typed: nothing saved, nothing more kept' ((Typed) -eq $typed + 1 -and (Rows) -eq $rows -and (Kept).Count -eq 1 -and (Active).Count -eq 0) ''
  Close-App
} catch {
  "STOPPED: $($_.Exception.Message) at line $($_.InvocationInfo.ScriptLineNumber): $($_.InvocationInfo.Line.Trim())"
} finally {
  Close-App
  if ($tgt -and -not $tgt.HasExited) { Stop-Process -Id $tgt.Id -Force }
  foreach ($k in $switches + 'ESYTYPE_TEST_AUDIO') { Remove-Item "Env:$k" -ErrorAction SilentlyContinue }
  Start-Sleep 1
  Remove-Item $lad -Recurse -Force -ErrorAction SilentlyContinue
  Remove-Item $textFile -ErrorAction SilentlyContinue
}
$results | ConvertTo-Json | Set-Content (Join-Path $Work 'crash-recovery-results.json')
"`n{0} of {1} checks passed" -f @($results | Where-Object Pass).Count, $results.Count
