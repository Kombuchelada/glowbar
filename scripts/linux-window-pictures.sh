#!/usr/bin/env bash
# Makes the pictures of the Linux window that the README, docs/LINUX.md and the site show:
# linux-window-light.png and linux-window-dark.png, at twice normal scale.
#   scripts/linux-window-pictures.sh [out-dir]   default: docs/images
# The panel is drawn by the window's own code (linux/examples/panel-picture.rs) with no
# display, no service and no monitor: connected, nothing wrong, on Static in red like the
# Mac panel's pictures. Needs a Rust toolchain and ImageMagick's `convert`.
set -euo pipefail

root="$(cd "$(dirname "$0")/.." && pwd)"
out="${1:-$root/docs/images}"
work="$(mktemp -d)"

mkdir -p "$out"
for theme in light dark; do
  cargo run --quiet --locked --manifest-path "$root/linux/Cargo.toml" --example panel-picture -- "$theme" 2 "$work/$theme.ppm"
  convert "$work/$theme.ppm" -strip "$out/linux-window-$theme.png"
  echo "wrote $out/linux-window-$theme.png"
done
