#!/bin/zsh
# Renders assets/social-preview.html to docs/images/social-preview.png (1280x640), the image
# the site uses for og:image and the repo's social preview, with headless Google Chrome.
#   scripts/render-social-preview.sh [out.png]   default: docs/images/social-preview.png
# Set CHROME to use a Chrome binary other than the one in /Applications. pngquant, if it's
# installed, shrinks the result.
set -euo pipefail

root="${0:A:h:h}"
out="${1:-$root/docs/images/social-preview.png}"
out="${out:A}"
chrome="${CHROME:-/Applications/Google Chrome.app/Contents/MacOS/Google Chrome}"

if [[ ! -x "$chrome" ]]; then
  echo "Chrome not found at $chrome; set CHROME" >&2
  exit 2
fi

profile="$(mktemp -d)"
trap 'rm -rf "$profile"' EXIT

"$chrome" --headless=new --disable-gpu --hide-scrollbars --force-device-scale-factor=1 \
  --user-data-dir="$profile" --no-first-run --allow-file-access-from-files \
  --window-size=1280,840 --screenshot="$out" "file://$root/assets/social-preview.html" \
  2>/dev/null
# Chrome's page area is shorter than the window it's asked for, by an amount that changes
# between versions, so a 640-high window cuts the bottom of the picture off. The window is
# taller than the picture instead, and the picture is its top 640 rows. sips crops from the
# middle when the offset is 0, so a one-pixel border goes on first and the crop starts at 1.
sips --padToHeightWidth 842 1282 "$out" >/dev/null
sips --cropToHeightWidth 640 1280 --cropOffset 1 1 "$out" >/dev/null

if command -v pngquant >/dev/null; then
  pngquant --force --skip-if-larger --quality 80-100 --output "$out" -- "$out" || true
fi

size="$(sips -g pixelWidth -g pixelHeight "$out" | awk '/pixel/ { printf "%s ", $2 }')"
if [[ "$size" != "1280 640 " ]]; then
  echo "Expected 1280x640, got ${size% }" >&2
  exit 1
fi
echo "Wrote $out ($(( $(stat -f %z "$out") / 1024 )) KB)"
