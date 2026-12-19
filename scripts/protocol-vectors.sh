#!/bin/zsh
# Rewrites docs/protocol-vectors.txt from the Swift encoder. Run it after changing a report in
# Sources/GlowbarKit/LightingProtocol.swift, then make linux/src/protocol.rs match: both test
# suites check every line of that file.
#
#   ./scripts/protocol-vectors.sh
#
# Needs only a Swift toolchain, on macOS or Linux; it sends nothing to a monitor.
set -euo pipefail

root="${0:A:h:h}"
build="$(mktemp -d)"
trap 'rm -rf "$build"' EXIT

swiftc -parse-as-library -o "$build/protocol-vectors" \
  "$root/Sources/GlowbarKit/LightingProtocol.swift" "$root/scripts/protocol-vectors.swift"
"$build/protocol-vectors" > "$root/docs/protocol-vectors.txt"
echo "Wrote docs/protocol-vectors.txt ($(grep -vc '^#' "$root/docs/protocol-vectors.txt") reports)"
