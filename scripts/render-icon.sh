#!/bin/zsh
# Renders assets/icon.svg, with its transparent corners, to the PNGs built from it:
#   assets/icon.png       1024x1024, the source of the app's AppIcon.icns (build-app.sh)
#   docs/images/icon.png  256x256, for the README and the site
# Run it after editing icon.svg and commit all three. Uses headless Google Chrome, because
# Quick Look (qlmanage) draws SVGs onto an opaque white background. Set CHROME to use a Chrome
# binary other than the one in /Applications. pngquant, if it's installed, shrinks the results.
#   scripts/render-icon.sh
set -euo pipefail

root="${0:A:h:h}"
chrome="${CHROME:-/Applications/Google Chrome.app/Contents/MacOS/Google Chrome}"

if [[ ! -x "$chrome" ]]; then
  echo "Chrome not found at $chrome; set CHROME" >&2
  exit 2
fi

work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT

cat > "$work/icon.html" <<EOF
<!doctype html>
<style>html, body { margin: 0; background: transparent } img { display: block; width: 1024px; height: 1024px }</style>
<img src="file://$root/assets/icon.svg">
EOF

"$chrome" --headless=new --disable-gpu --hide-scrollbars --force-device-scale-factor=1 \
  --default-background-color=00000000 --user-data-dir="$work/profile" --no-first-run \
  --allow-file-access-from-files --window-size=1024,1024 --screenshot="$root/assets/icon.png" \
  "file://$work/icon.html" 2>/dev/null

sips -z 256 256 "$root/assets/icon.png" --out "$root/docs/images/icon.png" >/dev/null

for png in "$root/assets/icon.png" "$root/docs/images/icon.png"; do
  if command -v pngquant >/dev/null; then
    pngquant --force --skip-if-larger --quality 90-100 --output "$png" -- "$png" || true
  fi
  # The corners must stay transparent, or the icon sits on a square in the Dock and on GitHub.
  alpha="$(sips -g hasAlpha "$png" | awk '/hasAlpha/ { print $2 }')"
  if [[ "$alpha" != "yes" ]]; then
    echo "$png has no transparency" >&2
    exit 1
  fi
  echo "Wrote $png ($(( $(stat -f %z "$png") / 1024 )) KB)"
done
