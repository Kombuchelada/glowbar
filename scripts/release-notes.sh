#!/bin/zsh
# Prints the GitHub release notes for <version>: its CHANGELOG.md section, install steps and
# the SHA-256 of each asset given. Fails if CHANGELOG.md has no section for the version, so
# the release workflow stops before building anything.
#
#   ./scripts/release-notes.sh <version> [asset …]
set -euo pipefail

root="${0:A:h:h}"
version="${1:?usage: ./scripts/release-notes.sh <version> [asset …]}"
shift

# The lines after "## [<version>]" up to the next heading of that level or the link
# references at the bottom, without surrounding blank lines.
section="$(awk -v heading="## [$version]" '
  index($0, heading) == 1 { found = 1; next }
  found && (/^## / || /^\[[^]]+\]: /) { exit }
  found { print }
' "$root/CHANGELOG.md" | sed -e '/./,$!d')"
if [[ -z "$section" ]]; then
  echo "CHANGELOG.md has no \"## [$version]\" section with notes" >&2
  exit 1
fi

for asset in "$@"; do
  [[ -f "$asset" ]] || { echo "No asset at $asset" >&2; exit 1; }
done

# GitHub shows every newline in release notes as a line break, so paragraphs stay on one line.
print -r -- "$section"
print -r -- "
## Install

Download **Glowbar-$version.pkg** below, an installer that puts Glowbar in Applications, links the \`glowbar\` CLI into \`/usr/local/bin\` and starts the app. Or download the zip, unzip it and move Glowbar.app to Applications.

With Homebrew, \`brew upgrade --cask glowbar\` installs $version once the cask has been updated to it, which can be a little while after this release."

if (( $# )); then
  print -r -- "
## SHA-256"
  print
  for asset in "$@"; do
    print -r -- "- \`${asset:t}\`: \`$(shasum -a 256 "$asset" | cut -d' ' -f1)\`"
  done
fi
