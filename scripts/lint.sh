#!/bin/zsh
# Checks formatting and style with the toolchain's `swift format` and the committed .swift-format.
#   --fix   reformat the files in place instead
#
# CI runs this with Xcode 27.2 (swift-format 6.4.4); see .github/workflows/ci.yml. Another
# toolchain's formatter can disagree with it. `swift format --version` shows which one you have.
set -euo pipefail

root="${0:A:h:h}"
paths=("$root/Package.swift" "$root/Sources" "$root/Tests")

case "${1:-}" in
  "") swift format lint --strict --recursive --parallel "${paths[@]}" ;;
  --fix) swift format format --in-place --recursive --parallel "${paths[@]}" ;;
  *)
    echo "Unknown option $1" >&2
    exit 2
    ;;
esac
