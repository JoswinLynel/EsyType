# Help & contact (owner, 7 Dec 2026). The test build sends the contact form to a local stand-in for the EsyAI website
# (ESYTYPE_TEST_CONTACT_URL, contact-server.py), never to the real one. Checks the sidebar entry, the problem report
# (copied: version, recent problems, no paths or user name), sending a problem with the report and a question without
# it, and the website failing or being unreachable (the message is kept). Then a test crash (ESYTYPE_TEST_PANIC) must
# leave one line in the problem log, without paths. The clipboard is put back afterwards.
param(
  [string]$Exe = "D:\AI Projects\Tools\e2e\bin\esytype-e2e.exe",
  [string]$Work = "D:\AI Projects\Tools\e2e"
)
$ErrorActionPreference = 'Stop'
. (Join-Path $PSScriptRoot 'uia.ps1')
$results = [System.Collections.Generic.List[object]]::new()
function Check($name, $ok, $detail) { $results.Add([pscustomobject]@{ Test = $name; Pass = [bool]$ok; Detail = "$detail" }); "{0,-62} {1}  {2}" -f $name, $(if ($ok) { 'PASS' } else { 'FAIL' }), $detail }

$lad = Join-Path $Work 'localappdata-contact'; $data = Join-Path $lad 'EsyAI\EsyType'
$srv = Join-Path $Work 'contact-server'; $port = 8796
foreach ($d in $lad, $srv) { if (Test-Path $d) { Remove-Item $d -Recurse -Force } }
New-Item -ItemType Directory -Force $data, $srv | Out-Null
[ordered]@{ model = 'base'; models_dir = (Join-Path $Work 'restart-models'); start_with_windows = $false; meet_detect = $false; update_check = $false } |
  ConvertTo-Json | Set-Content (Join-Path $data 'settings.json') -Encoding ascii
Set-Content (Join-Path $data 'problems.log') "2026-12-07 09:00  No speech heard." -Encoding ascii
Set-Content (Join-Path $srv 'mode.txt') 'ok' -Encoding ascii
function Sent { $f = Join-Path $srv 'sent.jsonl'; if (Test-Path $f) { @(Get-Content $f | ForEach-Object { $_ | ConvertFrom-Json }) } else { @() } }
function Status([string]$pattern) {
  for ($i = 0; $i -lt 60; $i++) {
    $t = (Find-All $root $CT::Text | ForEach-Object { $_.Current.Name }) -join ' | '
    if ($t -match $pattern) { return $true }
    Start-Sleep -Milliseconds 250
  }
  $false
}
function Value($e) { $e.GetCurrentPattern([System.Windows.Automation.ValuePattern]::Pattern).Current.Value }

$clip = Get-Clipboard -Raw
$app = $null; $server = $null
try {
  $server = Start-Process python -ArgumentList '-I', '-u', "`"$(Join-Path $PSScriptRoot 'contact-server.py')`"", $port, "`"$srv`"" -PassThru -WindowStyle Hidden
  $env:LOCALAPPDATA = $lad; $env:ESYTYPE_TEST_CONTACT_URL = "http://127.0.0.1:$port/api/contact"
  $app = Start-Process $Exe -PassThru -RedirectStandardError (Join-Path $Work 'contact-trace.txt'); Start-Sleep 9
  $root = Get-AppWindow $app.Id 'EsyType'

  # 1. The sidebar's Help & contact opens the section
  Invoke-El (Find-El $root 'Help & contact' $CT::Button); Start-Sleep 1
  Check 'Sidebar: Help & contact opens the contact form' ([bool](Find-El $root 'Contact EsyAI' -Tries 5) -and [bool](Find-El $root 'Your email' $CT::Edit)) ''

  # 2. The problem report: copied as shown; nothing personal
  Invoke-El (Find-El $root 'Copy problem report' $CT::Button); Start-Sleep 1
  $report = Get-Clipboard -Raw
  $version = (Get-Content (Join-Path $PSScriptRoot '..\..\src-tauri\Cargo.toml') | Select-String '^version = "(.+)"').Matches[0].Groups[1].Value
  Check 'Copy problem report: version, Windows, model, settings' ($report -match '^EsyType problem report' -and $report -match "EsyType $([regex]::Escape($version))" -and $report -match 'Windows' -and $report -match 'Speech model: base') (($report -split "`n")[0..3] -join ' / ')
  Check '... with the recent problems' ($report -match 'Recent problems:\s+2026-12-07 09:00  No speech heard\.') ''
  Check '... and no paths or user name' ($report -notmatch 'Users\\' -and $report -notmatch [regex]::Escape($env:USERNAME) -and $report -notmatch 'restart-models' -and $report -notmatch 'localappdata') ''

  # 3. Reporting a problem: the website gets the form and the report
  Set-Val (Find-El $root 'Your name' $CT::Edit) 'Ada Lovelace'
  Set-Val (Find-El $root 'Your email' $CT::Edit) 'ada@example.com'
  Set-Val (Find-El $root 'What happened?' $CT::Edit -Like) 'The pill did not appear.'
  Start-Sleep 0.3
  Invoke-El (Find-El $root 'Send' $CT::Button)
  Check 'Send: says it was sent, with the reply address' (Status 'Sent\. Thank you: EsyAI will reply to ada@example\.com') ''
  $m = @(Sent)
  $b = if ($m.Count) { $m[-1] } else { $null }
  Check '... the website got the form' ($m.Count -eq 1 -and $b.firstName -eq 'Ada' -and $b.lastName -eq 'Lovelace' -and $b.email -eq 'ada@example.com' -and $b.service -eq 'other') "$($m.Count) sent"
  Check '... with the topic, the message and the problem report' ($b.message -match 'Report a problem\]' -and $b.message -match 'The pill did not appear\.' -and $b.message -match 'EsyType problem report' -and $b.message -match 'No speech heard') ''
  Check '... and the message box is cleared' ((Value (Find-El $root 'What happened?' $CT::Edit -Like)) -eq '') ''

  # 4. A question: no problem report
  Invoke-El (Find-El $root 'Ask a question' $CT::Button); Start-Sleep 0.5
  Set-Val (Find-El $root 'Message*' $CT::Edit -Like) 'How do I change the shortcut?'
  Start-Sleep 0.3
  Invoke-El (Find-El $root 'Send' $CT::Button)
  [void](Status 'Sent\.')
  $b = @(Sent)[-1]
  Check 'A question is sent without the problem report' (@(Sent).Count -eq 2 -and $b.message -match 'Question\]' -and $b.message -match 'change the shortcut' -and $b.message -notmatch 'problem report') ''

  # 5. The website fails, then cannot be reached: the message stays
  Set-Content (Join-Path $srv 'mode.txt') 'fail' -Encoding ascii
  Set-Val (Find-El $root 'Message*' $CT::Edit -Like) 'Second question.'
  Start-Sleep 0.3
  Invoke-El (Find-El $root 'Send' $CT::Button)
  Check 'Website error: says why, keeps the message' ((Status "Couldn't send: Mail server down") -and (Value (Find-El $root 'Message*' $CT::Edit -Like)) -eq 'Second question.') ''
  Stop-Process -Id $server.Id -Force; $server = $null; Start-Sleep 1
  Invoke-El (Find-El $root 'Send' $CT::Button)
  Check 'No connection: says so, keeps the message' ((Status "Couldn't send: no connection") -and (Value (Find-El $root 'Message*' $CT::Edit -Like)) -eq 'Second question.') ''

  # 6. A crash is written to the problem log (ESYTYPE_TEST_PANIC: a thread panics 3 s after start), without paths
  Stop-Process -Id $app.Id -Force; Start-Sleep 2
  $env:ESYTYPE_TEST_PANIC = '1'
  $app = Start-Process $Exe -PassThru -RedirectStandardError (Join-Path $Work 'contact-trace-2.txt'); Start-Sleep 9
  Remove-Item Env:ESYTYPE_TEST_PANIC
  $crash = @(Get-Content (Join-Path $data 'problems.log') | Where-Object { $_ -match 'stopped unexpectedly' })
  Check 'A crash is written to the problem log' ($crash.Count -eq 1 -and $crash[0] -match 'test crash \(ESYTYPE_TEST_PANIC\)') "$($crash.Count) line(s)"
  Check '... without a path or the user name' ($crash.Count -eq 1 -and $crash[0] -notmatch 'Users\\' -and $crash[0] -notmatch [regex]::Escape($env:USERNAME)) ''
} catch {
  "STOPPED: $($_.Exception.Message) at line $($_.InvocationInfo.ScriptLineNumber): $($_.InvocationInfo.Line.Trim())"
} finally {
  if ($app) { Stop-Process -Id $app.Id -Force -ErrorAction SilentlyContinue }
  if ($server) { Stop-Process -Id $server.Id -Force -ErrorAction SilentlyContinue }
  Remove-Item Env:ESYTYPE_TEST_CONTACT_URL, Env:ESYTYPE_TEST_PANIC -ErrorAction SilentlyContinue
  if ($clip) { Set-Clipboard -Value $clip }
  Start-Sleep 1
  Remove-Item $lad, $srv -Recurse -Force -ErrorAction SilentlyContinue
}
$results | ConvertTo-Json | Set-Content (Join-Path $Work 'contact-results.json')
"`n{0} of {1} checks passed" -f @($results | Where-Object Pass).Count, $results.Count
