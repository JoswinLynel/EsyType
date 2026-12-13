# 0.14: Try again, and long dictations typed into a window (owner permission for clipboard and typing tests, 12 Dec 2026).
#  1. Try again: a failed dictation's kept recording is transcribed and its text copied (not typed); the recording and
#     the notice go.
#  2. Long dictations (2 and 10 minutes of the long.py recordings) dictated with the toggle shortcut into this test's
#     own window: all the text arrives, how long it takes, the app's memory, and that the clipboard is put back.
# Test build, own data folder, own window (target-window.ps1). Keys go only to that window while it is in front; the
# shortcuts are Ctrl+F7/Ctrl+F8, so the installed EsyType can stay open. The caller backs up the owner's clipboard
# (clip-guard.ps1) before and restores it after.
param(
  [string]$Exe = "D:\AI Projects\Tools\e2e\bin\esytype-e2e.exe",
  [string]$Work = "D:\AI Projects\Tools\e2e",
  [string]$Clips = "D:\AI Projects\Tools\bench\audio",
  [string]$Long = "D:\AI Projects\Tools\bench\audio\long"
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
function Check($name, $ok, $detail) { $results.Add([pscustomobject]@{ Test = $name; Pass = [bool]$ok; Detail = "$detail" }); "{0,-64} {1}  {2}" -f $name, $(if ($ok) { 'PASS' } else { 'FAIL' }), $detail }
# texts go through files: Windows PowerShell mangles quote marks in arguments to native programs
function Score([string]$ref, [string]$hyp) {
  $rf = Join-Path $Work 'retrylong-ref.txt'; $hf = Join-Path $Work 'retrylong-hyp.txt'
  [IO.File]::WriteAllText($rf, $ref); [IO.File]::WriteAllText($hf, $hyp)
  python -I -c @"
import sys
sys.path.insert(0, r'D:\AI Projects\Tools\bench\scripts'); sys.path.insert(0, r'D:\AI Projects\Projects\EsyType\bench\accuracy')
from wer import norm
import long as L
r, h = (norm(open(f, encoding='utf-8').read()) for f in sys.argv[1:3]); s, d, i, lo = L.align(r, h)
print(round((s + d + i) / max(1, len(r)), 4), len(r), len(h), d, lo, L.repeats(r, h))
"@ $rf $hf
  Remove-Item $rf, $hf
}

$lad = Join-Path $Work 'localappdata-retrylong'; $data = Join-Path $lad 'EsyAI\EsyType'; $kept = Join-Path $data 'dictation-retry'
if (Test-Path $lad) { Remove-Item $lad -Recurse -Force }
New-Item -ItemType Directory -Force $data | Out-Null
[ordered]@{ model = 'base'; models_dir = (Join-Path $Work 'restart-models'); start_with_windows = $false; meet_detect = $false; ptt = 'Ctrl+F8'; toggle = 'Ctrl+F7'; sound_start = $false; sound_stop = $false } | ConvertTo-Json | Set-Content (Join-Path $data 'settings.json') -Encoding ascii
$audio = Join-Path $Work 'retrylong-audio.f32'
$env:LOCALAPPDATA = $lad; $env:ESYTYPE_TEST_AUDIO = $audio
function Kept { @(Get-ChildItem $kept -Filter '*.f32' -ErrorAction SilentlyContinue) }
$app = $null; $tgt = $null
try {
  # ---- 1. Try again
  $clip = (Get-Content (Join-Path $Clips 'clips.json') -Raw | ConvertFrom-Json) | Where-Object file -eq '1320_10s.wav'
  Copy-Item (Join-Path $Clips '1320_10s.f32') $audio -Force
  $env:ESYTYPE_TEST_FAIL_DICTATION = '1'; $env:ESYTYPE_TEST_DICTATE = '3'
  $app = Start-Process $Exe -PassThru -RedirectStandardError (Join-Path $Work 'retrylong-trace-1.txt')
  $root = Get-AppWindow $app.Id 'EsyType'
  for ($i = 0; $i -lt 30 -and (Kept).Count -lt 1; $i++) { Start-Sleep 1 }
  Check '1. A failed dictation is kept' ((Kept).Count -eq 1) "$((Kept).Count) file(s)"
  Remove-Item Env:ESYTYPE_TEST_DICTATE, Env:ESYTYPE_TEST_FAIL_DICTATION
  [Windows.Forms.Clipboard]::SetText('esytype-test-sentinel')
  Invoke-El (Find-El $root 'Try again' $CT::Button -Tries 20); $t0 = Get-Date
  $got = $null
  for ($i = 0; $i -lt 60; $i++) { Start-Sleep -Milliseconds 500; $c = [Windows.Forms.Clipboard]::GetText(); if ($c -and $c -ne 'esytype-test-sentinel') { $got = $c; break } }
  $secs = ((Get-Date) - $t0).TotalSeconds
  $s = if ($got) { (Score $clip.reference $got) -split ' ' } else { @(1, 0, 0) }
  Check '1. Try again copies the transcribed text' ($got -and [double]$s[0] -le 0.10) ("{0:N1} s; word errors {1:P1} over {2} words" -f $secs, [double]$s[0], $s[1])
  Start-Sleep 2
  Check '1. ...then the recording and the notice go' ((Kept).Count -eq 0 -and -not (Find-El $root '*not finished*' -Like -Tries 2)) "$((Kept).Count) left"
  Stop-Process -Id $app.Id -Force; $app.WaitForExit(5000) | Out-Null; $app = $null

  # ---- 2. long dictations into the test's own window
  $sets = Get-Content (Join-Path $Long 'long.json') -Raw | ConvertFrom-Json
  $textFile = Join-Path $Work "retrylong-text-$PID.txt"; Set-Content $textFile '' -Encoding ascii
  $tgt = Start-Process powershell.exe -ArgumentList '-NoProfile', '-ExecutionPolicy', 'Bypass', '-File', "`"$(Join-Path $PSScriptRoot 'target-window.ps1')`"", '-Out', "`"$textFile`"", '-Kind', 'RichTextBox' -PassThru -NoNewWindow
  $h = [IntPtr]::Zero
  for ($i = 0; $i -lt 40 -and $h -eq [IntPtr]::Zero; $i++) { Start-Sleep -Milliseconds 250; $h = [K]::FindWindow([NullString]::Value, 'esytype-e2e-target') }
  if ($h -eq [IntPtr]::Zero) { throw 'test window missing' }
  function Text { for ($i = 0; $i -lt 40; $i++) { try { return ([IO.File]::ReadAllText($textFile)).Trim() } catch [IO.IOException] { Start-Sleep -Milliseconds 25 } }; '' }
  function Front { if ([K]::GetForegroundWindow() -eq $h) { return $true }; [void](New-Object -ComObject WScript.Shell).AppActivate('esytype-e2e-target'); Start-Sleep -Milliseconds 300; [void][K]::SetForegroundWindow($h); Start-Sleep -Milliseconds 300; [K]::GetForegroundWindow() -eq $h }
  function Toggle { if (-not (Front)) { throw 'the test window is not in front: no keys sent' }; [K]::keybd_event(0x11, 0, 0, [UIntPtr]::Zero); [K]::keybd_event(0x76, 0, 0, [UIntPtr]::Zero); [K]::keybd_event(0x76, 0, 2, [UIntPtr]::Zero); [K]::keybd_event(0x11, 0, 2, [UIntPtr]::Zero) }
  $app = Start-Process $Exe -PassThru -RedirectStandardError (Join-Path $Work 'retrylong-trace-2.txt'); Start-Sleep 10
  foreach ($t in '120', '600') {
    Copy-Item $sets.$t.file $audio -Force
    [Windows.Forms.Clipboard]::SetText("esytype-clipboard-$t")
    $before = Text
    Toggle; Start-Sleep 3; Toggle; $t0 = Get-Date
    $prev = $null; $same = 0
    for ($i = 0; $i -lt 600 -and $same -lt 6; $i++) { Start-Sleep -Milliseconds 500; $x = Text; if ($x -ne $before -and $x -eq $prev) { $same++ } else { $same = 0 }; $prev = $x }
    $secs = ((Get-Date) - $t0).TotalSeconds - 3
    $added = (Text).Substring([math]::Min($before.Length, (Text).Length)).Trim()
    $s = (Score $sets.$t.reference $added) -split ' '
    $app.Refresh(); $peak = [math]::Round($app.PeakWorkingSet64 / 1MB)
    Check "2. $t s dictation typed into the window" ($added.Length -gt 0) ("{0} of {1} script words typed, in {2:N0} s; app peak memory {3} MB" -f $s[2], $s[1], $secs, $peak)
    Check "2. $t s: word errors, nothing repeated, nothing dropped" ([double]$s[0] -le 0.15 -and [int]$s[5] -eq 0 -and [int]$s[4] -le 3) ("{0:P1} word errors, {1} missing, longest missing run {2}, {3} repeats" -f [double]$s[0], $s[3], $s[4], $s[5])
    Start-Sleep 2
    Check "2. $t s: the clipboard is put back after typing" ([Windows.Forms.Clipboard]::GetText() -eq "esytype-clipboard-$t") ''
  }
} catch {
  "STOPPED: $($_.Exception.Message) at line $($_.InvocationInfo.ScriptLineNumber): $($_.InvocationInfo.Line.Trim())"
} finally {
  if ($app -and -not $app.HasExited) { Stop-Process -Id $app.Id -Force }
  if ($tgt -and -not $tgt.HasExited) { Stop-Process -Id $tgt.Id -Force }
  'ESYTYPE_TEST_AUDIO', 'ESYTYPE_TEST_DICTATE', 'ESYTYPE_TEST_FAIL_DICTATION' | ForEach-Object { Remove-Item "Env:$_" -ErrorAction SilentlyContinue }
  Start-Sleep 1
  Remove-Item $lad -Recurse -Force -ErrorAction SilentlyContinue
  Remove-Item $audio, $textFile -ErrorAction SilentlyContinue
}
$results | ConvertTo-Json | Set-Content (Join-Path $Work 'retry-long-results.json')
"`n{0} of {1} checks passed" -f @($results | Where-Object Pass).Count, $results.Count
