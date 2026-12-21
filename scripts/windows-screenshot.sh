#!/usr/bin/env bash
set -euo pipefail

if [[ $# -eq 0 || $1 == -* ]]; then
  echo 'usage: scripts/windows-screenshot.sh OUT.png [options of ptt-screenshot]' >&2
  exit 1
fi
out=$1
shift

options=
for option in "$@"; do
  options+=" '${option//\'/\'\'}'"
done

output=$("$(dirname "${BASH_SOURCE[0]}")/windows-test.sh" "
\$png = Join-Path \$env:TEMP 'ptt-gpui-agent.png'
cargo run --locked --quiet -p bbs-app --features screenshot --bin ptt-screenshot --$options \$png
if (\$LASTEXITCODE) { exit \$LASTEXITCODE }
'PNG ' + [Convert]::ToBase64String([IO.File]::ReadAllBytes(\$png))
Remove-Item \$png") || {
  status=$?
  echo "$output" >&2
  exit "$status"
}
sed -n 's/^PNG //p' <<< "$output" | tr -d '\r' | base64 -d > "$out"
echo "Saved $out"
