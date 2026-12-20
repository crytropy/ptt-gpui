param(
  [int]$Rounds = 2,
  [string[]]$Profiles = @('debug', 'release'),
  [string[]]$Modes = @('cloak', 'offscreen', 'show'),
  [string]$Only = '',
  [switch]$Trace,
  [string]$Name = 'measure'
)
$env:CLAUDECODE = '1'
$out = Join-Path $env:TEMP "i82-$Name.log"
$errors = Join-Path $env:TEMP "i82-$Name.err"
$piece = Join-Path $env:TEMP "i82-$Name.piece"
Set-Location (Join-Path $env:TEMP 'ptt-gpui-investigate-82')
"commit $(git rev-parse HEAD)" | Out-File $out -Encoding utf8
'' | Out-File $errors -Encoding utf8
foreach ($round in 1..$Rounds) {
  foreach ($build in $Profiles) {
    foreach ($turn in 0..($Modes.Count - 1)) {
      $mode = $Modes[($turn + $round - 1) % $Modes.Count]
      $arguments = @()
      if ($mode -eq 'cloak') { $arguments += '--cloak' }
      if ($mode -eq 'show') { $arguments += '--show' }
      if ($mode -eq 'offscreen-redrawn') { $arguments += '--redraw-after-resize' }
      if ($mode -eq 'show-not-redrawn') { $arguments += '--show', '--no-redraw-on-resize' }
      if ($mode -eq 'offscreen-full-speed') { $arguments += '--full-speed' }
      if ($mode -eq 'cloak-full-speed') { $arguments += '--cloak', '--full-speed' }
      if ($mode -eq 'show-full-speed') { $arguments += '--show', '--full-speed' }
      if ($Only) { $arguments += '--only', $Only }
      if ($Trace) { $arguments += '--trace' }
      $others = (Get-Process | Where-Object { $_.Name -match '^(cargo|rustc|link|ptt-performance|bbs-app)$' } | ForEach-Object Name) -join ','
      "== round $round, $build, $mode, $(Get-Date -Format o), busy: [$others]" | Out-File $out -Append -Encoding utf8
      $started = @{
        FilePath = ".\target\$build\ptt-performance.exe"
        Wait = $true
        NoNewWindow = $true
        PassThru = $true
        RedirectStandardOutput = $piece
        RedirectStandardError = "$piece.err"
      }
      if ($arguments.Count) { $started.ArgumentList = $arguments }
      $process = Start-Process @started
      Get-Content $piece -Encoding utf8 | Out-File $out -Append -Encoding utf8
      "== round $round, $build, $mode" | Out-File $errors -Append -Encoding utf8
      Get-Content "$piece.err" -Encoding utf8 | Out-File $errors -Append -Encoding utf8
      "exit $($process.ExitCode)" | Out-File $out -Append -Encoding utf8
    }
  }
}
'MEASURE DONE' | Out-File $out -Append -Encoding utf8
