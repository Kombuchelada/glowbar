#!/bin/zsh
# Checks a Glowbar.app built by scripts/build-app.sh without running it:
# the app and CLI binaries are universal (arm64 + x86_64), the CLI is at
# Contents/Resources/glowbar, and both signatures pass `codesign --verify --strict`.
#
#   ./scripts/check-app.sh [--adhoc] [path to Glowbar.app]
#
#   --adhoc   also require an ad-hoc signature (a build with no SIGN_IDENTITY)
#
# The app defaults to build/Glowbar.app.
set -euo pipefail

root="${0:A:h:h}"
adhoc=false
if [[ "${1:-}" == --adhoc ]]; then
  adhoc=true
  shift
fi
app="${1:-$root/build/Glowbar.app}"
if [[ ! -d "$app" ]]; then
  echo "No app bundle at $app; build one with scripts/build-app.sh" >&2
  exit 2
fi
app_bin="$app/Contents/MacOS/Glowbar"
cli_bin="$app/Contents/Resources/glowbar"

failed=false
# check <description> <command…>: runs the command and reports ok or FAIL with its output.
check() {
  local what=$1 out
  shift
  if out="$("$@" 2>&1)"; then
    echo "ok    $what"
  else
    echo "FAIL  $what"
    [[ -n "$out" ]] && print -r -- "$out" | sed 's/^/      /'
    failed=true
  fi
}

# lipo takes one architecture per -verify_arch.
is_universal() {
  local arch
  for arch in arm64 x86_64; do
    lipo "$1" -verify_arch "$arch" || {
      echo "architectures: $(lipo -archs "$1")"
      return 1
    }
  done
}
# Reads the whole output: grep -q would quit early and fail the pipe under pipefail.
is_adhoc() { codesign --display --verbose=2 "$1" 2>&1 | grep -x 'Signature=adhoc' >/dev/null; }

check "CLI present at Contents/Resources/glowbar" test -f "$cli_bin" -a -x "$cli_bin"
check "app binary is universal (arm64 + x86_64)" is_universal "$app_bin"
check "CLI is universal (arm64 + x86_64)" is_universal "$cli_bin"
check "app signature verifies (--strict)" codesign --verify --strict "$app"
check "CLI signature verifies (--strict)" codesign --verify --strict "$cli_bin"
if $adhoc; then
  check "app signature is ad-hoc" is_adhoc "$app"
  check "CLI signature is ad-hoc" is_adhoc "$cli_bin"
fi

if $failed; then
  echo "$app failed its checks" >&2
  exit 1
fi
echo "$app passed its checks"
