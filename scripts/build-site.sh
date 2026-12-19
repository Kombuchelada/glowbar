#!/usr/bin/env bash
# Assembles the project site (https://kombuchelada.github.io/glowbar/) into a static directory:
# everything under site/, subdirectories included, plus the images it uses from docs/images/
# and assets/, copied into images/.
#   scripts/build-site.sh [out-dir]   default: build/site, which is cleared first
# Any other out-dir must be empty or not exist yet. The Pages workflow runs this and deploys
# the result. To preview it locally:
#   python3 -m http.server --bind 127.0.0.1 8000 --directory build/site
# Bash rather than zsh like the other scripts, because the Pages workflow runs it on Ubuntu.
set -euo pipefail

root="$(cd "$(dirname "$0")/.." && pwd)"
out="${1:-$root/build/site}"

if [[ $# -eq 0 ]]; then
  rm -rf "$out"
elif [[ -e "$out" && -n "$(ls -A "$out")" ]]; then
  echo "$out isn't empty; pass a new or empty directory" >&2
  exit 2
fi

mkdir -p "$out/images"
cp -R "$root/site/." "$out/"
for image in icon.png panel-light.png panel-dark.png linux-window-light.png linux-window-dark.png social-preview.png; do
  cp "$root/docs/images/$image" "$out/images/"
done
# The SVG is the header image and the favicon; icon.png covers browsers without SVG favicons.
cp "$root/assets/icon.svg" "$out/images/"

echo "Site written to $out"
