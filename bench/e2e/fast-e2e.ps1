# The Fast model (TinyASR) through the whole app: loading its .tzf.gz file, dictation into a window the test owns,
# the History record, the clipboard put back, silence and noise typing nothing, a Dictionary word, and switching to
# Base and back. Uses the e2e test build with its own settings and Ctrl+F8 (never Ctrl+Space).
# Keys are sent only while the test's own window is in front; your clipboard text is put back at the end.
param(
  [string]$Exe = "D:\AI Projects\Tools\e2e\bin\esytype-e2e.exe",
  [string]$Work = "D:\AI Projects\Tools\e2e",
  [string]$Audio = "D:\AI Projects\Tools\bench\audio",
  [string]$FastModel = "D:\AI Projects\Tools\tinyasr\src-c2e03f26442ab2e4b9e14c3919a85eede2f86d84\models\en-ru-uk.tzf.gz",
  [string]$BaseModel = "D:\AI Projects\Tools\bench\models\ggml-base.en-q5_1.bin"
)
$ErrorActionPreference = 'Stop'
. (Join-Path $PSScriptRoot 'uia.ps1')
Add-Type @"
using System; using System.Runtime.InteropServices; using System.Text;
public static class F {
  [DllImport("user32.dll")] public static extern void keybd_event(byte vk, byte scan, uint flags, UIntPtr extra);
  [DllImport("user32.dll")] public static extern IntPtr GetForegroundWindow();
  [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr h);
  [DllImport("user32.dll")] public static extern IntPtr FindWindow(string c, string t);
  public static void Down(byte v) { keybd_event(v, 0, 0, UIntPtr.Zero); } public static void Up(byte v) { keybd_event(v, 0, 2, UIntPtr.Zero); }
}
"@
$results = [System.Collections.Generic.List[object]]::new()
function Check($name, $ok, $detail) { $results.Add([pscustomobject]@{ Test = $name; Pass = [bool]$ok; Detail = "$detail" }); "{0,-58} {1}  {2}" -f $name, $(if ($ok) { 'PASS' } else { 'FAIL' }), $detail }
function Words($s) { (($s.ToLower() -replace "[^a-z0-9' ]", ' ') -split '\s+' | Where-Object { $_ }) -join ' ' }

$lad = Join-Path $Work 'localappdata-fast'; $data = Join-Path $lad 'EsyAI\EsyType'; $models = Join-Path $Work 'fast-models'
if (Test-Path $lad) { Remove-Item $lad -Recurse -Force }
New-Item -ItemType Directory -Force $data, $models | Out-Null
Copy-Item $FastModel, $BaseModel $models -Force
function Settings($model) {
  [ordered]@{ model = $model; ptt = 'Ctrl+F8'; toggle = 'Ctrl+F7'; models_dir = $models; start_with_windows = $false; meet_detect = $false; update_check = $false; setup_done = $true } |
    ConvertTo-Json | Set-Content (Join-Path $data 'settings.json') -Encoding ascii
}
$db = Join-Path $data 'esytype.db'; $py = Join-Path $PSScriptRoot 'history-db.py'; $trace = Join-Path $Work 'fast-trace.txt'
$current = Join-Path $Work 'fast-current.f32'
$env:LOCALAPPDATA = $lad; $env:ESYTYPE_TEST_AUDIO = $current
$userClip = Get-Clipboard -Raw

function Rows { if (-not (Test-Path $db)) { return @() }; @(& python -I $py rows $db | ConvertFrom-Json | Where-Object { $_ }) }
function Front($h) {
  for ($k = 0; $k -lt 8 -and [F]::GetForegroundWindow() -ne $h; $k++) { [F]::SetForegroundWindow($h) | Out-Null; Start-Sleep -Milliseconds 400 }
  if ([F]::GetForegroundWindow() -ne $h) { throw "The test window is not in front; no keys sent." }
}
# Plays $clip as the microphone while Ctrl+F8 is held, then waits for its History entry (written after insertion).
function Dictate($clip, [int]$holdMs = 900) {
  Copy-Item (Join-Path $Audio $clip) $current -Force
  Front $own.H
  $n = (Rows).Count
  try { [F]::Down(0x11); [F]::Down(0x77); Start-Sleep -Milliseconds $holdMs } finally { [F]::Up(0x77); [F]::Up(0x11) }
  for ($i = 0; $i -lt 160 -and (Rows).Count -eq $n; $i++) { Start-Sleep -Milliseconds 250 }
  Start-Sleep -Milliseconds 500
  $r = Rows; if ($r.Count -gt $n) { $r[-1] } else { $null }
}
function Clear-Target { Front $own.H; [F]::Down(0x11); [F]::Down(0x41); [F]::Up(0x41); [F]::Up(0x11); [F]::Down(0x2E); [F]::Up(0x2E); Start-Sleep -Milliseconds 300 }
function Read-Target { for ($i = 0; $i -lt 40; $i++) { try { return ([IO.File]::ReadAllText($own.F)).Trim() } catch { Start-Sleep -Milliseconds 25 } } }
function Start-App { $script:app = Start-Process $Exe -ArgumentList '--minimized' -PassThru -RedirectStandardError $trace
  for ($i = 0; $i -lt 90 -and -not (Select-String -Path $trace -Pattern 'model ready' -Quiet -ErrorAction SilentlyContinue); $i++) { Start-Sleep 1 }
  (Select-String -Path $trace -Pattern 'model ready' -Quiet -ErrorAction SilentlyContinue) }

$app = $null; $own = $null
try {
  $f = Join-Path $Work 'esytype-e2e-fast.txt'; Set-Content $f '' -Encoding ascii
  $p = Start-Process powershell.exe -ArgumentList '-NoProfile', '-ExecutionPolicy', 'Bypass', '-File', "`"$(Join-Path $PSScriptRoot 'target-window.ps1')`"", '-Out', "`"$f`"", '-Kind', 'TextBox', '-Title', 'esytype-e2e-fast' -PassThru
  Start-Sleep 3
  $own = [pscustomobject]@{ P = $p; H = [F]::FindWindow([NullString]::Value, 'esytype-e2e-fast'); F = $f }

  Settings 'fast'
  $t = [Diagnostics.Stopwatch]::StartNew(); $ready = Start-App
  Check 'Fast model loads at start' $ready "$([math]::Round($t.Elapsed.TotalSeconds, 1)) s to 'model ready'"

  $cases = @(
    @{ clip = '6930_5s.f32'; ref = 'Congratulations were poured in upon the princess everywhere during her journey.' },
    @{ clip = '1320_10s.f32'; ref = 'The task will not be difficult, returned David, hesitating, though I greatly fear your presence would rather increase than mitigate his unhappy fortunes.' },
    @{ clip = 'accuracy\david-p05.f32'; ref = 'The application uses React, Next.js and Supabase.' },
    @{ clip = 'accuracy\heera-m01.f32'; ref = $null }
  )
  foreach ($c in $cases) {
    Clear-Target
    $script:marker = "USER-CLIPBOARD-$(Get-Random)"; Set-Clipboard -Value $script:marker
    $e = Dictate $c.clip
    $typed = Read-Target
    if ($c.ref) {
      $r = Words $c.ref; $h = Words $typed; $rw = $r -split ' '; $hw = $h -split ' '
      $miss = @($rw | Where-Object { $_ -notin $hw }).Count
      Check "$($c.clip): typed into the test window" ($typed -and $miss -le [math]::Max(1, [int]($rw.Count / 10))) "$miss of $($rw.Count) words missing: '$typed'"
    } else { Check "$($c.clip): typed into the test window" ($typed.Length -gt 10) "'$typed'" }
    Check "$($c.clip): History says pasted, same text" ($e -and $e.outcome -eq 'pasted' -and $e.final_text -eq $typed) "outcome=$($e.outcome)"
    Check "$($c.clip): your clipboard put back" (Wait-Clipboard $script:marker) ''
  }
  # Speed through the app: from letting go of the keys to the History entry, for the 10 s clip.
  Clear-Target; $t = [Diagnostics.Stopwatch]::StartNew(); $null = Dictate '1320_10s.f32'
  Check 'Speed: 10 s clip, keys released to typed' ($t.Elapsed.TotalSeconds -lt 6) "$([math]::Round($t.Elapsed.TotalSeconds - 0.9, 1)) s (includes the History poll)"

  foreach ($clip in 'silence_5s.f32', 'noise_5s.f32') {
    Clear-Target; $n = (Rows).Count; $null = Dictate $clip 1200; Start-Sleep 2
    Check "$clip`: nothing typed" (-not (Read-Target) -and (Rows).Count -eq $n) "'$(Read-Target)'"
  }

  # Base and Fast from the same models folder, one after the other (switching inside the app is in fast-switch.mjs).
  Stop-Process -Id $app.Id -Force; Start-Sleep 2
  Settings 'base'; $ok = Start-App; Clear-Target; $null = Dictate '6930_5s.f32'
  Check 'Base still works beside Fast' ($ok -and (Words (Read-Target)) -like '*princess*') "'$(Read-Target)'"
  Stop-Process -Id $app.Id -Force; Start-Sleep 2
  Settings 'fast'; $ok = Start-App; Clear-Target; $null = Dictate '6930_5s.f32'
  Check 'Fast again after Base' ($ok -and (Words (Read-Target)) -like '*princess*') "'$(Read-Target)'"
} finally {
  if ($app) { Stop-Process -Id $app.Id -Force -ErrorAction SilentlyContinue }
  if ($own) { Stop-Process -Id $own.P.Id -Force -ErrorAction SilentlyContinue }
  Start-Sleep 1
  if ($userClip) { Set-Clipboard -Value $userClip }
  Remove-Item $lad -Recurse -Force -ErrorAction SilentlyContinue
}
$fail = @($results | Where-Object { -not $_.Pass }).Count
"{0} of {1} checks passed" -f ($results.Count - $fail), $results.Count
