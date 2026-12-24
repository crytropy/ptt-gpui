#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "${BASH_SOURCE[0]}")/.."

windows_target=x86_64-pc-windows-msvc

step() { printf '\n== %s\n' "$1"; }
fail() {
  echo "::error::$1"
  exit 1
}

new_lines_of_code() {
  local code=('*.rs' '*.ps1' '*.py' '*.sh')
  {
    git diff --no-ext-diff --no-color --src-prefix=a/ --dst-prefix=b/ -U0 -M --merge-base origin/main -- "${code[@]}" || exit 1
    git ls-files -z --others --exclude-standard -- "${code[@]}" | while IFS= read -r -d '' file; do
      git diff --no-ext-diff --no-color --src-prefix=a/ --dst-prefix=b/ -U0 --no-index -- /dev/null "$file" || true
    done
  } | awk '
    /^diff --git / { in_header = 1 }
    in_header && /^\+\+\+ / { file = substr($0, 7); sub(/\t$/, "", file) }
    /^@@ / { in_header = 0; split($3, at, ","); line = substr(at[1], 2) + 0; next }
    !in_header && /^\+/ { print file ":" line ":" substr($0, 2); line++ }
  '
}

only_comments() {
  grep -E \
    -e '^[^:]+\.(rs|ps1):[0-9]+:([[:space:]]*|.*[][;{}(),][[:space:]]+)(//|/\*)' \
    -e '^[^:]+\.(ps1|py|sh):[0-9]+:([[:space:]]*|.*[[:space:]])#([[:space:]]|$)' \
    -e '^[^:]+\.(ps1|py|sh):[0-9]+:[[:space:]]*#[^!]' \
    -e '^[^:]+\.ps1:[0-9]+:.*<#'
}

windows_features() {
  cargo tree --locked --target "$windows_target" --prefix none -f '{p} [{f}]' "$@" | grep '^gpui'
}

step 'Format'
cargo fmt --all --check

step 'New code has no comments'
new_lines=$(new_lines_of_code)
if only_comments <<< "$new_lines"; then
  fail 'Let names and tests explain the code; a reason goes in docs/adr/ (CODING_STANDARDS.md)'
fi

step 'PowerShell scripts parse'
command -v pwsh > /dev/null || fail 'pwsh is missing; on macOS: brew install powershell'
git ls-files -z --cached --others --exclude-standard -- '*.ps1' | while IFS= read -r -d '' file; do
  SCRIPT="$file" pwsh -NoProfile -Command '
    $problems = $null
    $path = Join-Path $PWD $env:SCRIPT
    [void][System.Management.Automation.Language.Parser]::ParseFile($path, [ref]$null, [ref]$problems)
    $problems | ForEach-Object { "$($env:SCRIPT):$($_.Extent.StartLineNumber): $($_.Message)" }
    exit [int]($problems.Count -gt 0)
  ' || fail "$file does not parse"
done

step 'Dependencies come only from crates.io'
if grep -n 'source = "git+' Cargo.lock; then
  fail 'Cargo.lock has git dependencies; record the reason in docs/validation-report/05-dev-and-ai-experience.md (V-07)'
fi

step 'Core crates do not depend on GPUI'
for crate in bbs-net bbs-codec bbs-screen; do
  dependencies=$(cargo tree --locked -p "$crate" -e normal,build,dev --prefix none)
  if grep -iE '^gpui' <<< "$dependencies"; then
    fail "$crate depends on GPUI"
  fi
done

step 'Crates log through tracing'
dependencies=$(cargo tree --locked --workspace --all-features --depth 1 -e normal,build,dev --prefix none)
if grep -E '^log v' <<< "$dependencies"; then
  fail 'Use tracing instead of the log crate (docs/spec.md)'
fi

step 'bbs-app ships without GPUI test-support'
features=$(windows_features -p bbs-app --features screenshot)
if ! grep -q test-support <<< "$features"; then
  fail 'This check no longer sees test-support where it is on'
fi
features=$(windows_features --workspace -e normal,build,dev)
if grep test-support <<< "$features"; then
  fail 'test-support belongs to the screenshot feature only'
fi

bbs_net_features() {
  cargo tree --locked --target "$windows_target" --prefix none -f '{p} [{f}]' -p bbs-app -e "$1" | grep '^bbs-net '
}

step 'bbs-app ships without unencrypted connections'
features=$(bbs_net_features normal,build,dev)
if ! grep -q test-support <<< "$features"; then
  fail 'This check no longer sees test-support where it is on'
fi
features=$(bbs_net_features normal,build)
if grep test-support <<< "$features"; then
  fail 'bbs-net test-support allows ws:// sites, so it belongs to tests only'
fi

clippy_everything() {
  cargo clippy --locked --workspace --all-targets "$@" -- -D warnings
  cargo clippy --locked -p bbs-net --all-targets --features cli "$@" -- -D warnings
  cargo clippy --locked -p bbs-net --lib --bins --features replay "$@" -- -D warnings
  cargo clippy --locked -p bbs-app --all-targets --features screenshot "$@" -- -D warnings
  cargo clippy --locked -p bbs-app --lib --bins --features performance "$@" -- -D warnings
}

step 'Clippy'
clippy_everything

if [[ $(rustc -vV) != *"host: $windows_target"* ]]; then
  step 'Clippy on the Windows code'
  RC_x86_64_pc_windows_msvc="$PWD/scripts/empty-resource-compiler.sh" \
    CC_x86_64_pc_windows_msvc="$PWD/scripts/empty-c-compiler.sh" \
    AR_x86_64_pc_windows_msvc="$PWD/scripts/empty-c-compiler.sh" \
    clippy_everything --target "$windows_target"
fi

step 'Test'
cargo test --locked --workspace
cargo test-screenshots

step 'All checks passed'
