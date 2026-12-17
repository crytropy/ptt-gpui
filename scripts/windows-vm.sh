#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "${BASH_SOURCE[0]}")/.."

vm=${WINDOWS_VM:-Windows 11}
lock=$HOME/Library/Caches/ptt-gpui-windows-vm.lock
commit=$(git rev-parse HEAD)
command=${1:-'cargo test --locked --workspace --no-fail-fast
$workspace = $LASTEXITCODE
cargo test-screenshots --no-fail-fast
if ($workspace) { exit $workspace }'}

if [[ -n $(git status --porcelain) ]]; then
  echo 'Commit and push first: the Windows machine tests the pushed commit.' >&2
  exit 1
fi

script="
[Console]::OutputEncoding = [Text.Encoding]::UTF8
\$ProgressPreference = 'SilentlyContinue'
\$env:CLAUDECODE = '1'
\$env:CARGO_TERM_COLOR = 'never'
\$clone = Join-Path \$env:TEMP 'ptt-gpui-agent'
if (-not (Test-Path \$clone)) { git init -q \$clone }
Set-Location \$clone
foreach (\$wait in 5, 15, 0) {
  git fetch -q https://github.com/crytropy/ptt-gpui '+refs/heads/*:refs/remotes/origin/*'
  if (-not \$LASTEXITCODE) { break }
  Start-Sleep \$wait
}
if (\$LASTEXITCODE) { 'The Windows machine cannot reach GitHub.'; exit 1 }
Get-Process bbs-app -ErrorAction SilentlyContinue | Where-Object Path -like (Join-Path \$clone '*') | ForEach-Object {
  'bbs-app.exe (process {0}) has been open from this clone since {1:yyyy-MM-dd HH:mm}. If cargo cannot replace it, pass a command that sets CARGO_TARGET_DIR.' -f \$_.Id, \$_.StartTime
}
git checkout -q --detach $commit
if (\$LASTEXITCODE) { 'This commit is not on GitHub yet: push it first.'; exit 1 }
$command
exit \$LASTEXITCODE
"
run_standard_input='[Console]::InputEncoding = [Text.Encoding]::UTF8
& ([ScriptBlock]::Create([Console]::In.ReadToEnd()))'
encoded=$(iconv -f utf-8 -t utf-16le <<< "$run_standard_input" | base64 | tr -d '\n')
if ! lockf -k -s -t 0 "$lock" true; then
  echo 'Another run is using the Windows machine; waiting for it to finish.' >&2
fi
lockf -k "$lock" prlctl exec "$vm" --current-user powershell -NoProfile -OutputFormat Text -EncodedCommand "$encoded" <<< "$script"
