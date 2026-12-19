#!/bin/bash
# Makes the Linux applications-menu icons from the Mac app's icon, assets/icon.png, so both
# show the same one: linux/icons/hicolor/<size>x<size>/apps/glowbar.png in the sizes desktops
# ask for. Run it after scripts/render-icon.sh has changed assets/icon.png, and commit the
# results.
#
#   ./scripts/linux-icons.sh
#
# The Mac icon leaves a margin around its tile, as macOS icons do. Linux icons fill their
# square, so the margin is cut off first. They're PNGs, not the SVG: its glow is a blur
# filter, which not every desktop's SVG renderer draws. Needs ImageMagick's convert.
set -euo pipefail

root="$(cd "$(dirname "$0")/.." && pwd)"
source="$root/assets/icon.png"
[[ "$(identify -format '%wx%h' "$source")" == 1024x1024 ]] || { echo "$source isn't 1024x1024" >&2; exit 1; }

for size in 16 24 32 48 64 128 256; do
  out="$root/linux/icons/hicolor/${size}x${size}/apps/glowbar.png"
  mkdir -p "$(dirname "$out")"
  # The tile is the middle 824 pixels. No dates in the file, so the same icon gives the same bytes.
  convert "$source" -crop 840x840+92+92 +repage -filter Lanczos -resize "${size}x${size}" \
    -strip -define png:exclude-chunks=date,time "$out"
  echo "${out#"$root"/}"
done
