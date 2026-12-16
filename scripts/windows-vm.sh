#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "${BASH_SOURCE[0]}")/.."

vm=${WINDOWS_VM:-Windows 11}
commit=$(git rev-parse HEAD)
command=${1:-'cargo test --locked --workspace
if ($LASTEXITCODE) { exit $LASTEXITCODE }
cargo test --locked -p bbs-app --features screenshot --test log_file --test screenshot --test session'}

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
if (-not (Test-Path \$clone)) { git clone -q https://github.com/crytropy/ptt-gpui \$clone }
Set-Location \$clone
git fetch -q origin
git checkout -q --detach $commit
if (\$LASTEXITCODE) { 'This commit is not on GitHub yet: push it first.'; exit 1 }
$command
exit \$LASTEXITCODE
"
encoded=$(iconv -f utf-8 -t utf-16le <<< "$script" | base64 | tr -d '\n')
prlctl exec "$vm" --current-user powershell -NoProfile -OutputFormat Text -EncodedCommand "$encoded"
