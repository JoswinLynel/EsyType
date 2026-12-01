# EsyMeet 9.1: dictation time with and without a meeting being transcribed, in alternating blocks (off, on, off, on),
# each -Reps dictations through threads-probe.ps1 (test build, its own window, 4 threads, clip 6930_10s). In "on" blocks
# the test build starts a meeting session at launch (ESYTYPE_TEST_MEET_AUTOSTART) whose PC sound is a talk played from
# a file again and again, so meeting pieces are transcribed throughout.
param([string[]]$Order = @('off', 'on', 'off', 'on'), [int]$Reps = 5, [string]$Csv = "D:\AI Projects\Tools\bench\results\meet-capture\meet-dictation-ab.csv",
      [string]$Talk = "D:\AI Projects\Tools\e2e\transcript-talk.f32")
$ErrorActionPreference = 'Stop'
$probe = Join-Path $PSScriptRoot 'threads-probe.ps1'
foreach ($o in @($Order | ForEach-Object { $_ -split ',' })) {
  foreach ($k in 'ESYTYPE_TEST_MEET_AUTOSTART', 'ESYTYPE_TEST_MEET_SYSTEM_FILE', 'ESYTYPE_TEST_MEET_LOOP') { Remove-Item "Env:$k" -ErrorAction SilentlyContinue }
  if ($o -eq 'on') { $env:ESYTYPE_TEST_MEET_AUTOSTART = '1'; $env:ESYTYPE_TEST_MEET_SYSTEM_FILE = $Talk; $env:ESYTYPE_TEST_MEET_LOOP = '1' }
  & powershell.exe -NoProfile -ExecutionPolicy Bypass -File $probe -Threads 4 -Reps $Reps -Label "meeting-$o" -Csv $Csv 2>&1 | Select-Object -Last 1
}
foreach ($k in 'ESYTYPE_TEST_MEET_AUTOSTART', 'ESYTYPE_TEST_MEET_SYSTEM_FILE', 'ESYTYPE_TEST_MEET_LOOP') { Remove-Item "Env:$k" -ErrorAction SilentlyContinue }
