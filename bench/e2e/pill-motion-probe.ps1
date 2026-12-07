# The pill's appearance (owner, 7 Dec 2026: "stuttery and laggy"). Dictates three times into this script's own window
# with recorded audio and logs every change of the pill window's visibility, size and place (sampled about every
# millisecond), from the key press to the end. A smooth appearance: shown once at its final size, no jump while
# listening turns into recording. Run once per build to compare (-Exe). Uses Ctrl+F8, not the owner's shortcuts.
param(
  [string]$Exe = "D:\AI Projects\Tools\e2e\bin\esytype-e2e.exe",
  [string]$Work = "D:\AI Projects\Tools\e2e",
  [string]$Audio = "D:\AI Projects\Tools\bench\audio\1320_10s.f32"
)
$ErrorActionPreference = 'Stop'
. (Join-Path $PSScriptRoot 'uia.ps1')
Add-Type @"
using System; using System.Runtime.InteropServices; using System.Threading; using System.Collections.Generic;
public static class PillWatch {
  [DllImport("user32.dll")] static extern bool IsWindowVisible(IntPtr h);
  [StructLayout(LayoutKind.Sequential)] public struct RECT { public int L, T, R, B; }
  [DllImport("user32.dll")] static extern bool GetWindowRect(IntPtr h, out RECT r);
  [DllImport("user32.dll")] public static extern void keybd_event(byte vk, byte scan, uint flags, UIntPtr extra);
  [DllImport("user32.dll")] public static extern IntPtr GetForegroundWindow();
  [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr h);
  [DllImport("user32.dll")] public static extern IntPtr FindWindow(string c, string t);
  public static List<string> Log = new List<string>();
  delegate bool EnumProc(IntPtr h, IntPtr l);
  [DllImport("user32.dll")] static extern bool EnumWindows(EnumProc f, IntPtr l);
  [DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(IntPtr h, out uint pid);
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern int GetWindowText(IntPtr h, System.Text.StringBuilder s, int n);
  /// A top-level window of process `pid` with this title, shown or hidden.
  public static IntPtr Find(int pid, string title) {
    IntPtr found = IntPtr.Zero;
    EnumWindows((h, l) => { uint p; GetWindowThreadProcessId(h, out p); var b = new System.Text.StringBuilder(256); GetWindowText(h, b, 256);
      if (p == pid && b.ToString() == title) { found = h; return false; } return true; }, IntPtr.Zero);
    return found;
  }
  public static void Start(IntPtr h, int ms) {
    Log.Clear();
    var t = new Thread(() => {
      var sw = System.Diagnostics.Stopwatch.StartNew(); string last = null;
      while (sw.ElapsedMilliseconds < ms) {
        RECT r; GetWindowRect(h, out r);
        string s = (IsWindowVisible(h) ? "shown " : "hidden ") + (r.R - r.L) + "x" + (r.B - r.T) + " at " + r.L + "," + r.T;
        if (s != last) { lock (Log) Log.Add(sw.ElapsedMilliseconds + " ms  " + s); last = s; }
        Thread.SpinWait(3000);
      }
    });
    t.IsBackground = true; t.Start();
  }
}
"@
$lad = Join-Path $Work 'localappdata-pillprobe'; $data = Join-Path $lad 'EsyAI\EsyType'
if (Test-Path $lad) { Remove-Item $lad -Recurse -Force }
New-Item -ItemType Directory -Force $data | Out-Null
[ordered]@{ model = 'base'; ptt = 'Ctrl+F8'; toggle = 'Ctrl+F7'; undo_shortcut = 'Ctrl+F9'; paste_last_shortcut = 'Ctrl+F10'; models_dir = (Join-Path $Work 'restart-models'); start_with_windows = $false; setup_done = $true; meet_detect = $false; update_check = $false } |
  ConvertTo-Json | Set-Content (Join-Path $data 'settings.json') -Encoding ascii
$textFile = Join-Path $Work 'pillprobe-text.txt'; Set-Content $textFile '' -Encoding ascii
$tgt = Start-Process powershell.exe -ArgumentList '-NoProfile', '-ExecutionPolicy', 'Bypass', '-File', "`"$(Join-Path $PSScriptRoot 'target-window.ps1')`"", '-Out', "`"$textFile`"", '-Title', 'esytype-pill-probe' -PassThru
$h = [IntPtr]::Zero
for ($i = 0; $i -lt 40 -and $h -eq [IntPtr]::Zero; $i++) { Start-Sleep -Milliseconds 250; $h = [PillWatch]::FindWindow([NullString]::Value, 'esytype-pill-probe') }
$env:LOCALAPPDATA = $lad; $env:ESYTYPE_TEST_AUDIO = $Audio
$app = Start-Process $Exe -PassThru -RedirectStandardError (Join-Path $Work 'pillprobe-trace.txt'); Start-Sleep 9
try {
  $ph = [PillWatch]::Find($app.Id, 'EsyType recording')
  if ($ph -eq [IntPtr]::Zero) { throw 'pill window not found' }
  foreach ($n in 1..3) {
    [void](New-Object -ComObject WScript.Shell).AppActivate('esytype-pill-probe'); Start-Sleep 0.5; [void][PillWatch]::SetForegroundWindow($h); Start-Sleep 0.5
    if ([PillWatch]::GetForegroundWindow() -ne $h) { throw 'the probe window is not in front; no keys sent' }
    [PillWatch]::Start($ph, 9000)
    [PillWatch]::keybd_event(0x11, 0, 0, [UIntPtr]::Zero); [PillWatch]::keybd_event(0x77, 0, 0, [UIntPtr]::Zero)
    Start-Sleep -Milliseconds 2500
    [PillWatch]::keybd_event(0x77, 0, 2, [UIntPtr]::Zero); [PillWatch]::keybd_event(0x11, 0, 2, [UIntPtr]::Zero)
    Start-Sleep 9
    "--- dictation $n (key down at 0 ms, up at 2500 ms)"
    [PillWatch]::Log | ForEach-Object { "    $_" }
    $shownBeforeRelease = @([PillWatch]::Log | Where-Object { $_ -match '^(\d+) ms  shown' -and [int]$Matches[1] -lt 2500 })
    "    pill shapes while held: $($shownBeforeRelease.Count) (1 = no jump)"
  }
} finally {
  Stop-Process -Id $app.Id -Force -ErrorAction SilentlyContinue
  Stop-Process -Id $tgt.Id -Force -ErrorAction SilentlyContinue
  Remove-Item Env:ESYTYPE_TEST_AUDIO -ErrorAction SilentlyContinue
  Start-Sleep 1
  Remove-Item $lad, $textFile -Recurse -Force -ErrorAction SilentlyContinue
}
