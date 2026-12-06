# Update notification (owner, 6 Dec 2026). The test build reads the version file from a local file server
# (ESYTYPE_TEST_UPDATE_URL) 3 s after start instead of GitHub a minute after start. Checks the Dictation page's banner, Not
# now (per version), Settings > About (Check now: newer, latest, offline, bad file) and that the switch off means no
# request. Download and What's new are never clicked: they open the owner's browser.
param(
  [string]$Exe = "D:\AI Projects\Tools\e2e\bin\esytype-e2e.exe",
  [string]$Work = "D:\AI Projects\Tools\e2e"
)
$ErrorActionPreference = 'Stop'
. (Join-Path $PSScriptRoot 'uia.ps1')
$results = [System.Collections.Generic.List[object]]::new()
function Check($name, $ok, $detail) { $results.Add([pscustomobject]@{ Test = $name; Pass = [bool]$ok; Detail = "$detail" }); "{0,-62} {1}  {2}" -f $name, $(if ($ok) { 'PASS' } else { 'FAIL' }), $detail }

$lad = Join-Path $Work 'localappdata-update'; $data = Join-Path $lad 'EsyAI\EsyType'
$srv = Join-Path $Work 'update-server'; $srvLog = Join-Path $Work 'update-server-log.txt'
$port = 8797
foreach ($d in $lad, $srv) { if (Test-Path $d) { Remove-Item $d -Recurse -Force } }
New-Item -ItemType Directory -Force $data, $srv | Out-Null
$env:LOCALAPPDATA = $lad

function Serve([string]$body) { Set-Content (Join-Path $srv 'latest.json') $body -Encoding ascii -NoNewline }
function Requests { if (Test-Path $srvLog) { @(Get-Content $srvLog | Where-Object { $_ -match 'GET /latest.json' }).Count } else { 0 } }
function Launch([bool]$on = $true, [string]$url = "http://127.0.0.1:$port/latest.json") {
  [ordered]@{ model = 'base'; models_dir = (Join-Path $Work 'restart-models'); start_with_windows = $false; meet_detect = $false; update_check = $on } |
    ConvertTo-Json | Set-Content (Join-Path $data 'settings.json') -Encoding ascii
  $env:ESYTYPE_TEST_UPDATE_URL = $url
  $script:app = Start-Process $Exe -PassThru -RedirectStandardError (Join-Path $Work 'update-trace.txt'); Start-Sleep 9
  $script:root = Get-AppWindow $app.Id 'EsyType'
}
function Quit { if ($app) { Stop-Process -Id $app.Id -Force -ErrorAction SilentlyContinue; Start-Sleep 1; $script:app = $null } }
function BannerFor([string]$v, [int]$tries = 10) { Find-El $root "EsyType $v is available." -Tries $tries }
function AboutResult([string]$pattern) {
  Invoke-El (Find-El $root 'Check now' $CT::Button)
  for ($i = 0; $i -lt 40; $i++) {
    $t = (Find-All $root $CT::Text | ForEach-Object { $_.Current.Name }) -join ' | '
    if ($t -match $pattern) { return $true }
    Start-Sleep -Milliseconds 250
  }
  $false
}

$app = $null; $server = $null
try {
  $server = Start-Process python -ArgumentList '-I', '-u', '-m', 'http.server', $port, '--bind', '127.0.0.1', '--directory', "`"$srv`"" -PassThru -WindowStyle Hidden -RedirectStandardError $srvLog
  Start-Sleep 2

  # 1. A newer version: the banner, with its three buttons
  Serve '{ "version": "9.9.9" }'
  Launch
  Check 'Newer version: the Dictation page says so' ([bool](BannerFor '9.9.9' 20)) "requests: $(Requests)"
  Check '... with Download, What''s new and Not now' ((Find-El $root 'Download' $CT::Button) -and (Find-El $root '*s new' $CT::Button -Like) -and (Find-El $root 'Not now' $CT::Button)) ''
  Check '... and asks only once at start' ((Requests) -eq 1) "requests: $(Requests)"

  # 2. Not now hides it, also after a restart; a later version shows again
  Invoke-El (Find-El $root 'Not now' $CT::Button); Start-Sleep 1
  Check 'Not now: the banner goes' (-not (BannerFor '9.9.9' 2) -and -not (Find-El $root 'Not now' $CT::Button -Tries 2)) ''
  Quit; Launch
  Start-Sleep 3
  Check '... and stays away after a restart' (-not (BannerFor '9.9.9' 5) -and -not (Find-El $root 'Not now' $CT::Button -Tries 2)) ''
  Quit; Serve '{ "version": "9.9.10" }'; Launch
  Check '... until a newer version (9.9.10) is out' ([bool](BannerFor '9.9.10' 20)) ''

  # 3. Settings > About > Check now
  Open-Settings $root 'About'
  Check 'Check now: a newer version' (AboutResult 'EsyType 9\.9\.10 is available') ''
  Check '... with a Download button' ([bool](Find-El $root 'Download' $CT::Button)) ''
  Serve '{ "version": "0.0.1" }'
  Check 'Check now: an older file says this is the latest' (AboutResult 'You have the latest version') ''
  Close-Settings $root
  Check '... and the banner goes' (-not (BannerFor '9.9.10' 3)) ''
  Quit

  # 4. The same version as this build: nothing to show
  $mine = (Get-Item $Exe).VersionInfo.ProductVersion
  if ($mine -notmatch '^\d+\.\d+\.\d+$') { $mine = (Get-Content (Join-Path $PSScriptRoot '..\..\src-tauri\Cargo.toml') | Select-String '^version = "(.+)"').Matches[0].Groups[1].Value }
  Serve "{ `"version`": `"$mine`" }"
  Launch
  Start-Sleep 4
  Check "Same version ($mine): no banner" (-not (Find-El $root 'EsyType * is available.' -Like -Tries 3)) "requests: $(Requests)"

  # 5. A bad file, then no server at all: no banner, Check now explains
  Serve '<html>not json</html>'
  Open-Settings $root 'About'
  Check 'Bad file: Check now says it could not be read' (AboutResult 'could not be read') ''
  Quit
  Launch -url 'http://127.0.0.1:8798/latest.json'
  Start-Sleep 4
  Check 'Offline: no banner and no error at start' (-not (Find-El $root 'EsyType * is available.' -Like -Tries 3) -and -not (Find-El $root "Couldn't check*" -Like -Tries 1)) ''
  Open-Settings $root 'About'
  Check '... and Check now says it could not connect' (AboutResult "Couldn't check: no connection") ''
  Quit

  # 6. Switched off: no request at all
  Serve '{ "version": "9.9.9" }'
  $before = Requests
  Launch -on $false
  Start-Sleep 6
  Check 'Switched off: no request and no banner' ((Requests) -eq $before -and -not (BannerFor '9.9.9' 3)) "requests: $before -> $(Requests)"
  Open-Settings $root 'About'
  $sw = Find-El $root 'Check for updates' $CT::Button
  Check '... and the switch in About shows off' ($sw -and -not (Toggled $sw)) ''
} catch {
  "STOPPED: $($_.Exception.Message) at line $($_.InvocationInfo.ScriptLineNumber): $($_.InvocationInfo.Line.Trim())"
} finally {
  Quit
  if ($server) { Stop-Process -Id $server.Id -Force -ErrorAction SilentlyContinue }
  Remove-Item Env:ESYTYPE_TEST_UPDATE_URL -ErrorAction SilentlyContinue
  Start-Sleep 1
  Remove-Item $lad, $srv, $srvLog -Recurse -Force -ErrorAction SilentlyContinue
}
$results | ConvertTo-Json | Set-Content (Join-Path $Work 'update-results.json')
"`n{0} of {1} checks passed" -f @($results | Where-Object Pass).Count, $results.Count
