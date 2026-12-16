#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "${BASH_SOURCE[0]}")/.."

vm=${WINDOWS_VM:-Windows 11}
commit=$(git rev-parse HEAD)
command=${1:-'cargo test --locked --workspace
if ($LASTEXITCODE) { exit $LASTEXITCODE }
cargo test --locked -p bbs-app --features screenshot --test blinking --test log_file --test screenshot --test session'}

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
git checkout -q --detach $commit
if (\$LASTEXITCODE) { 'This commit is not on GitHub yet: push it first.'; exit 1 }
$command
exit \$LASTEXITCODE
"
run_standard_input='[Console]::InputEncoding = [Text.Encoding]::UTF8
& ([ScriptBlock]::Create([Console]::In.ReadToEnd()))'
encoded=$(iconv -f utf-8 -t utf-16le <<< "$run_standard_input" | base64 | tr -d '\n')
prlctl exec "$vm" --current-user powershell -NoProfile -OutputFormat Text -EncodedCommand "$encoded" <<< "$script"
