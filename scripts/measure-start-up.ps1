param(
  [string]$Exe = 'target\release\bbs-app.exe',
  [string[]]$Arguments = @(),
  [int]$Runs = 5,
  [int]$IdleSeconds = 60
)
$ErrorActionPreference = 'Stop'

Add-Type -TypeDefinition @'
using System;
using System.Runtime.InteropServices;

public static class VisibleWindow {
  delegate bool EnumWindowsProc(IntPtr window, IntPtr data);
  [DllImport("user32.dll")] static extern bool EnumWindows(EnumWindowsProc callback, IntPtr data);
  [DllImport("user32.dll")] static extern bool IsWindowVisible(IntPtr window);
  [DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(IntPtr window, out uint processId);
  [DllImport("dwmapi.dll")] static extern int DwmGetWindowAttribute(IntPtr window, int attribute, out int value, int size);
  const int DWMWA_CLOAKED = 14;

  public static bool Shown(int processId) {
    bool found = false;
    EnumWindows((window, data) => {
      uint owner;
      GetWindowThreadProcessId(window, out owner);
      if (owner != processId || !IsWindowVisible(window)) return true;
      int cloaked;
      if (DwmGetWindowAttribute(window, DWMWA_CLOAKED, out cloaked, 4) == 0 && cloaked != 0) return true;
      found = true;
      return false;
    }, IntPtr.Zero);
    return found;
  }
}
'@

$path = (Resolve-Path $Exe).Path
$running = Get-Process bbs-app -ErrorAction SilentlyContinue | Where-Object Path -eq $path
if ($running) {
  "Close bbs-app first (process $($running.Id -join ', ')): a second one would only wake the first."
  exit 1
}

$megabytes = { param($bytes) '{0:N1} MB' -f ($bytes / 1MB) }
foreach ($run in 1..$Runs) {
  $clock = [Diagnostics.Stopwatch]::StartNew()
  $started = if ($Arguments) {
    Start-Process $path -ArgumentList $Arguments -PassThru
  } else {
    Start-Process $path -PassThru
  }
  while (-not [VisibleWindow]::Shown($started.Id)) {
    if ($started.HasExited) { "Run ${run}: bbs-app exited with $($started.ExitCode) before showing a window."; exit 1 }
    if ($clock.Elapsed.TotalSeconds -gt 30) { "Run ${run}: no window after 30 seconds."; Stop-Process -Id $started.Id; exit 1 }
    Start-Sleep -Milliseconds 2
  }
  $shownAfter = $clock.ElapsedMilliseconds
  Start-Sleep -Seconds $IdleSeconds
  $started.Refresh()
  'Run {0}: window shown after {1} ms; after {2} s idle: working set {3}, private {4}, peak working set {5}' -f $run, $shownAfter, $IdleSeconds,
    (& $megabytes $started.WorkingSet64), (& $megabytes $started.PrivateMemorySize64), (& $megabytes $started.PeakWorkingSet64)
  Stop-Process -Id $started.Id
  $started.WaitForExit()
}
