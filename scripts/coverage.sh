#!/bin/zsh
# Runs the tests with code coverage and prints the line coverage of Sources/, per file and
# in total. CI runs this same script and, when GITHUB_STEP_SUMMARY is set, it also writes
# the report to the job summary.
#
#   ./scripts/coverage.sh
#
# The app and CLI binaries are part of the report, so code the tests never reach counts as
# missed instead of being left out.
set -euo pipefail

root="${0:A:h:h}"
cd "$root"

swift test --enable-code-coverage

codecov="$(swift test --show-codecov-path)"
profile="${codecov:h}/default.profdata"
bin="${codecov:h:h}"
tests=("$bin"/*.xctest/Contents/MacOS/*(.))
objects=("${tests[1]}")
for product in $(swift package describe --type json \
    | jq -r '.products[] | select(.type | has("executable")) | .name'); do
  objects+=(-object "$bin/$product")
done

report="$(xcrun llvm-cov report "${objects[@]}" -instr-profile "$profile" \
  -show-region-summary=false -show-branch-summary=false "$root/Sources")"
total="$(awk '$1 == "TOTAL" { print $NF }' <<<"$report")"

print -r -- "$report"
print -r -- "Line coverage: $total"

if [[ -n "${GITHUB_STEP_SUMMARY:-}" ]]; then
  {
    print -r -- "### Line coverage: $total"
    print
    print -r -- '```text'
    print -r -- "$report"
    print -r -- '```'
  } >>"$GITHUB_STEP_SUMMARY"
fi
