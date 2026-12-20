$env:CLAUDECODE = '1'
cd $env:TEMP\ptt-gpui-investigate-82
$out = "$env:TEMP\i82-spin.log"
"commit $(git rev-parse HEAD)" | Out-File $out -Encoding utf8
function Measure-Once($label, $arguments) {
  "== $label, $(Get-Date -Format o)" | Out-File $out -Append -Encoding utf8
  $p = Start-Process -FilePath .\target\release\ptt-performance.exe -ArgumentList $arguments -Wait -NoNewWindow -PassThru -RedirectStandardOutput "$out.piece" -RedirectStandardError "$out.err"
  Get-Content "$out.piece" -Encoding utf8 | Select-String 'paging|first time|after that|window:' | ForEach-Object Line | Out-File $out -Append -Encoding utf8
}
foreach ($round in 1, 2) {
  Measure-Once "round $round, quiet, off the screen" @('--only', 'paging')
  Measure-Once "round $round, quiet, on the screen" @('--only', 'paging', '--show')
  $spinner = Start-Process powershell -ArgumentList '-NoProfile', '-Command', 'while ($true) {}' -WindowStyle Hidden -PassThru
  Start-Sleep 2
  Measure-Once "round $round, another process keeps one processor busy, off the screen" @('--only', 'paging')
  Measure-Once "round $round, another process keeps one processor busy, on the screen" @('--only', 'paging', '--show')
  Stop-Process -Id $spinner.Id -Force
  Start-Sleep 2
}
'SPIN DONE' | Out-File $out -Append -Encoding utf8
