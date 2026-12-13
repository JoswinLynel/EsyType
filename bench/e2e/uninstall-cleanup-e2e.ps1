# Uninstall data clean-up (0.14), with the separate "EsyType Test" product only (its own program, Apps entry and data
# folder %LOCALAPPDATA%\EsyAI\EsyType Test). The data folder is seeded with every kind of file EsyType makes, plus a file
# of the user's and a folder link, then:
#  1. Uninstall with the box unticked (the default): every file stays.
#  2. Reinstall, uninstall with "Also delete..." ticked: all of EsyType's files go (meeting audio with its parts and
#     failed pieces, kept dictations, problem log, window state, app icons), the user's file and the link's target stay.
# After each step the owner's EsyType is checked (process, settings hash, History count, startup entry). No keys are sent.
param(
  [Parameter(Mandatory)][string]$Setup,   # an "EsyType Test" installer built from this code
  [string]$Work = "D:\AI Projects\Tools\e2e"
)
$ErrorActionPreference = 'Stop'
. (Join-Path $PSScriptRoot 'uia.ps1')
Add-Type @"
using System; using System.Runtime.InteropServices;
public static class In {
  [DllImport("user32.dll")] public static extern IntPtr SendMessage(IntPtr h, uint m, IntPtr w, IntPtr l);
  [DllImport("user32.dll")] public static extern bool PostMessage(IntPtr h, uint m, IntPtr w, IntPtr l);
}
"@
$results = [System.Collections.Generic.List[object]]::new()
function Check($name, $ok, $detail) { $results.Add([pscustomobject]@{ Test = $name; Pass = [bool]$ok; Detail = "$detail" }); "{0,-66} {1}  {2}" -f $name, $(if ($ok) { 'PASS' } else { 'FAIL' }), $detail }

$product = 'EsyType Test'; $bin = 'esytype-test.exe'
$root = Join-Path $Work 'uninstall-test'; $appDir = Join-Path $root 'app'
$data = Join-Path $env:LOCALAPPDATA "EsyAI\$product"
$uninstKey = "HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\$product"
$runKey = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Run'
$lnk = Join-Path $env:APPDATA "Microsoft\Windows\Start Menu\Programs\$product.lnk"
$desk = Join-Path ([Environment]::GetFolderPath('Desktop')) "$product.lnk"

# ---------- the owner's EsyType, which must not change (as in installer-e2e.ps1) ----------
$ownExe = 'D:\EsyAI\EsyType\app\esytype.exe'; $ownData = Join-Path $env:LOCALAPPDATA 'EsyAI\EsyType'
function Db($path) { if (Test-Path $path) { python -I -c "import sqlite3,sys; c=sqlite3.connect('file:'+sys.argv[1]+'?mode=ro', uri=True); print(c.execute('select count(*) from transcripts').fetchone()[0], c.execute('pragma user_version').fetchone()[0])" $path } else { 'none' } }
function Owner {
  [ordered]@{
    process = (@(Get-Process esytype -ErrorAction SilentlyContinue | Where-Object { $_.Path -eq $ownExe }).Id -join ',')
    settings = $(if (Test-Path (Join-Path $ownData 'settings.json')) { (Get-FileHash (Join-Path $ownData 'settings.json')).Hash })
    history = (Db (Join-Path $ownData 'esytype.db'))
    startup = (Get-ItemProperty $runKey -ErrorAction SilentlyContinue).EsyType
    program = $(if (Test-Path $ownExe) { (Get-FileHash $ownExe).Hash })
    apps = (Get-ItemProperty 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\EsyType' -ErrorAction SilentlyContinue | ForEach-Object { "$($_.DisplayVersion) $($_.UninstallString)" })
    files = @(Get-ChildItem $ownData -Recurse -File -Force -ErrorAction SilentlyContinue).Count
    webview = @(Get-ChildItem (Join-Path $env:LOCALAPPDATA 'uk.co.esyai.esytype') -Recurse -File -Force -ErrorAction SilentlyContinue).Count -gt 0
  } | ConvertTo-Json -Compress
}
$owner0 = Owner
function Yours($step) { $o = Owner; Check "Your EsyType untouched: $step" ($o -eq $owner0) $(if ($o -ne $owner0) { $o }) }

function Install { (Start-Process $Setup -ArgumentList "/S /D=$appDir" -Wait -PassThru).ExitCode }
# As installer-e2e.ps1: silent keeps the data; -DeleteData operates the uninstaller window this test started.
function Uninstall([switch]$DeleteData) {
  $u = ((Get-ItemProperty $uninstKey).UninstallString).Trim('"'); $dir = Split-Path $u
  if (-not $DeleteData) {
    Start-Process $u -ArgumentList '/S' | Out-Null
  } else {
    $before = @(Get-Process | ForEach-Object Id)
    Start-Process $u | Out-Null
    $w = $null
    for ($i = 0; $i -lt 40 -and -not $w; $i++) { Start-Sleep -Milliseconds 500; $w = Get-TopWindows "$product Uninstall*" | Where-Object { $_.Current.ProcessId -notin $before } | Select-Object -First 1 }
    if (-not $w) { throw 'The uninstaller window did not appear.' }
    $box = Find-El $w 'Also delete*' $null -Like; if (-not $box) { throw 'No delete-data box in the uninstaller.' }
    $hb = [IntPtr]$box.Current.NativeWindowHandle
    [void][In]::SendMessage($hb, 0xF5, [IntPtr]::Zero, [IntPtr]::Zero); Start-Sleep 0.3
    if ([In]::SendMessage($hb, 0xF0, [IntPtr]::Zero, [IntPtr]::Zero) -ne 1) { throw 'The delete-data box could not be ticked.' }
    [void][In]::PostMessage([IntPtr](Find-El $w 'Uninstall' $null).Current.NativeWindowHandle, 0xF5, [IntPtr]::Zero, [IntPtr]::Zero)
    for ($i = 0; $i -lt 60; $i++) {
      Start-Sleep -Milliseconds 500
      $b = foreach ($n in 'Finish', 'Close') { Find-El $w $n $null -Tries 1 }
      if ($b -and @($b)[0].Current.IsEnabled) { [void][In]::PostMessage([IntPtr]@($b)[0].Current.NativeWindowHandle, 0xF5, [IntPtr]::Zero, [IntPtr]::Zero); break }
    }
  }
  for ($i = 0; $i -lt 120 -and ((Test-Path $uninstKey) -or (Test-Path (Join-Path $dir $bin))); $i++) { Start-Sleep -Milliseconds 500 }
  Start-Sleep 2
}

# Every kind of file EsyType 0.14 writes in its data folder (contents do not matter to the uninstaller).
$ours = @(
  'settings.json', 'esytype.db', 'problems.log', 'ui-state.json', 'ui-state.json.tmp',
  'app-icons\chrome.bmp', 'app-icons\winword.bmp',
  'dictation-retry\001765540000000.f32', 'dictation-retry\001765540000001.f32.part', 'dictation-retry\001765540000002.active', 'dictation-retry\001765540000003.part',
  'meeting-audio\41\part-0\mic-00000.f32', 'meeting-audio\41\part-0\system-00000.f32', 'meeting-audio\41\part-0\offset_ms',
  'meeting-audio\41\part-1\mic-00001.f32', 'meeting-audio\41\failed\others-0000754250-c-b.f32', 'meeting-audio\41\failed\you-0000030000--a-.f32.part',
  'meeting-audio\42\failed\you-0000001000---.f32'
)
function Seed {
  foreach ($f in $ours) { $p = Join-Path $data $f; New-Item -ItemType Directory -Force (Split-Path $p) | Out-Null; Set-Content $p 'x' -Encoding ascii }
  Set-Content (Join-Path $data 'my-notes.txt') 'mine'
  Set-Content (Join-Path $data 'meeting-audio\41\my-copy.txt') 'mine'   # a file of the user's inside a meeting folder
  New-Item -ItemType Directory -Force (Join-Path $outside 'part-0'), (Join-Path $outside 'failed') | Out-Null
  Set-Content (Join-Path $outside 'keep.txt') 'keep'
  # names the clean-up deletes inside a meeting folder: through a link they must stay
  Set-Content (Join-Path $outside 'part-0\mic-00000.f32') 'keep'; Set-Content (Join-Path $outside 'failed\you-0000000000---.f32') 'keep'
  $j = Join-Path $data 'meeting-audio\linked'; if (-not (Test-Path $j)) { cmd /c mklink /J "$j" "$outside" | Out-Null }
}
$outside = Join-Path $root 'outside'
function Cleanup {
  if (Test-Path $uninstKey) { Uninstall }
  Remove-ItemProperty $runKey -Name $product -ErrorAction SilentlyContinue
  Remove-Item $lnk, $desk -ErrorAction SilentlyContinue
  $j = Join-Path $data 'meeting-audio\linked'; if (Test-Path $j) { cmd /c rmdir "$j" | Out-Null }   # the link only, never its target
  foreach ($p in $data, $root) { if (Test-Path $p) { Remove-Item $p -Recurse -Force } }
}

try {
  if (Test-Path $data) { throw "$data already exists: remove the old test product first" }
  # ---- 1. unticked (the default): everything stays
  $code = Install
  Check '1. The test product installs' ($code -eq 0 -and (Test-Path (Join-Path $appDir $bin))) "exit $code"
  Get-Process esytype-test -ErrorAction SilentlyContinue | Where-Object { $_.Path -like "$root\*" } | Stop-Process -Force
  Seed
  $before = @(Get-ChildItem $data -Recurse -File -Force | ForEach-Object FullName)
  Uninstall
  $after = @(Get-ChildItem $data -Recurse -File -Force -ErrorAction SilentlyContinue | ForEach-Object FullName)
  Check '1. Unticked: every data file is kept' (-not (Compare-Object $before $after)) "$($before.Count) before, $($after.Count) after"
  Yours 'uninstall, data kept'

  # ---- 2. ticked: EsyType's files go, the user's stay
  $code = Install
  Get-Process esytype-test -ErrorAction SilentlyContinue | Where-Object { $_.Path -like "$root\*" } | Stop-Process -Force
  Seed
  Uninstall -DeleteData
  $left = @($ours | Where-Object { Test-Path (Join-Path $data $_) })
  Check '2. Ticked: all of EsyType''s files are deleted' ($left.Count -eq 0) "left: $($left -join ', ')"
  $dirs = @('app-icons', 'dictation-retry', 'meeting-audio\42', 'meeting-audio\41\part-0', 'meeting-audio\41\failed') | Where-Object { Test-Path (Join-Path $data $_) }
  Check '2. Ticked: their emptied folders are removed' ($dirs.Count -eq 0) "left: $($dirs -join ', ')"
  Check '2. Ticked: a file of yours in the data folder is kept' (Test-Path (Join-Path $data 'my-notes.txt')) ''
  Check '2. Ticked: a file of yours in a meeting folder is kept' (Test-Path (Join-Path $data 'meeting-audio\41\my-copy.txt')) ''
  Check '2. Ticked: a folder link is not followed (its files stay)' ((Test-Path (Join-Path $outside 'keep.txt')) -and (Test-Path (Join-Path $outside 'part-0\mic-00000.f32')) -and (Test-Path (Join-Path $outside 'failed\you-0000000000---.f32'))) ''
  Yours 'uninstall, data deleted'
} catch {
  "STOPPED: $($_.Exception.Message) at line $($_.InvocationInfo.ScriptLineNumber): $($_.InvocationInfo.Line.Trim())"
} finally {
  Cleanup
  # nothing of the test product is left: program, data, Apps entry, startup entry, shortcuts, browser data, processes
  Start-Sleep 2
  $left = @($appDir, $root, $data, $uninstKey, $lnk, $desk, (Join-Path $env:LOCALAPPDATA 'uk.co.esyai.esytype.test'), (Join-Path $env:APPDATA 'uk.co.esyai.esytype.test')) | Where-Object { Test-Path $_ }
  if ((Get-ItemProperty $runKey -ErrorAction SilentlyContinue).$product) { $left += 'startup entry' }
  $procs = @(@(Get-Process esytype-test -ErrorAction SilentlyContinue) + @(Get-Process | Where-Object { $_.Path -like "$root\*" }) | ForEach-Object Id)
  Check '3. Nothing of the test product is left (files, entries, processes)' ($left.Count -eq 0 -and $procs.Count -eq 0) "left: $($left -join ', ') processes: $($procs -join ',')"
  Yours 'after clean-up'
}
$results | ConvertTo-Json | Set-Content (Join-Path $Work 'uninstall-cleanup-results.json')
"`n{0} of {1} checks passed" -f @($results | Where-Object Pass).Count, $results.Count
