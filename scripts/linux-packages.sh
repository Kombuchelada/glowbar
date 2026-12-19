#!/bin/bash
# Builds Glowbar's Linux packages for this machine's architecture: a .deb, an .rpm, an Arch
# package and an AppImage with its .zsync file, all holding the same binary.
#
#   ./scripts/linux-packages.sh [out-dir]   (default: build/linux-packages)
#
# The build runs in Docker (linux/packaging/Dockerfile), against an old C library so the
# binary runs on old and new distributions alike. Nothing is installed and nothing touches
# a monitor. Needs docker with buildx.
set -euo pipefail

root="$(cd "$(dirname "$0")/.." && pwd)"
out="${1:-$root/build/linux-packages}"

# One version for the Mac app and the Linux packages, so one tag releases both.
version="$(sed -n 's/^version = "\(.*\)"$/\1/p' "$root/linux/Cargo.toml" | head -n 1)"
mac_version="$(grep -A1 '<key>CFBundleShortVersionString</key>' "$root/Resources/Info.plist" | sed -n 's|.*<string>\(.*\)</string>.*|\1|p')"
if [[ -z "$version" || "$version" != "$mac_version" ]]; then
  echo "linux/Cargo.toml has version \"$version\" and Resources/Info.plist has \"$mac_version\": they must be the same" >&2
  exit 1
fi

# The toolchain CI lints and tests with.
toolchain="$(sed -n 's/^  RUST_TOOLCHAIN: *//p' "$root/.github/workflows/ci.yml")"
[[ -n "$toolchain" ]] || { echo "No RUST_TOOLCHAIN in .github/workflows/ci.yml" >&2; exit 1; }

mkdir -p "$out"
# Packages from an earlier version would otherwise sit next to this one's.
find "$out" -maxdepth 1 -type f \( -name '*.deb' -o -name '*.rpm' -o -name '*.pkg.tar.zst' -o -name '*.AppImage' -o -name '*.zsync' \) -delete

docker buildx build "$root" --file "$root/linux/packaging/Dockerfile" \
  --build-arg "RUST_TOOLCHAIN=$toolchain" --build-arg "VERSION=$version" \
  --output "type=local,dest=$out"

echo
echo "Glowbar $version packages in $out:"
ls -1 "$out"
