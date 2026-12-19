#!/bin/bash
# Packs a built glowbar binary as a .deb, an .rpm, an Arch package and an AppImage. The
# Dockerfile next to it runs this in its `pack` stage, from the repository root:
#
#   linux/packaging/pack.sh <binary> <version> <out-dir>
#
# Needs nfpm, zsyncmake, and appimagetool with the AppImage runtime at $APPIMAGE_RUNTIME.
set -euo pipefail

binary="$1" version="$2" out="$3"
mkdir -p "$out"
out="$(cd "$out" && pwd)"

# Debian's name for the architecture, which is nfpm's too, and the kernel's, which AppImages use.
case "$(uname -m)" in
  x86_64) package_arch=amd64 ;;
  aarch64) package_arch=arm64 ;;
  *) echo "No packages are built for $(uname -m)" >&2; exit 1 ;;
esac
machine="$(uname -m)"

# nfpm.yaml names the files prepared here.
stage=build/linux-stage
rm -rf "$stage"
mkdir -p "$stage"
trap 'rm -rf "$stage"' EXIT
install -m 755 "$binary" "$stage/glowbar"

# The desktop entries and the unit in linux/ run the binary from ~/.cargo/bin, where
# `cargo install` puts it. A package has it on the PATH.
installed() { # <source file> <the line's key> <its value in a package>
  sed -e '/^# Where `cargo install/d' -e '/^# .*Install it with the commands in docs\/LINUX.md/d' \
    -e "s|^$2=.*|$2=$3|" "$1"
}
installed linux/applications/glowbar.desktop Exec "glowbar app" > "$stage/glowbar.desktop"
installed linux/autostart/glowbar.desktop Exec "glowbar tray" > "$stage/glowbar-autostart.desktop"
installed linux/systemd/glowbar.service ExecStart "/usr/bin/glowbar daemon" > "$stage/glowbar.service"
if grep -l cargo "$stage"/*.desktop "$stage"/*.service; then
  echo "These still mention cargo, so they wouldn't run the packaged binary" >&2
  exit 1
fi
grep -qx "Exec=glowbar app" "$stage/glowbar.desktop"
grep -qx "Exec=glowbar tray" "$stage/glowbar-autostart.desktop"
grep -qx "ExecStart=/usr/bin/glowbar daemon" "$stage/glowbar.service"
desktop-file-validate "$stage/glowbar.desktop" "$stage/glowbar-autostart.desktop"

# The icons, with the modes a package wants whatever the checkout's were.
icons=(linux/icons/hicolor/*/apps/glowbar.png)
for icon in "${icons[@]}"; do
  install -D -m 644 "$icon" "$stage/icons/${icon#linux/icons/}"
done

for packager in deb rpm archlinux; do
  PACKAGE_ARCH="$package_arch" PACKAGE_VERSION="$version" \
    nfpm package --config linux/packaging/nfpm.yaml --packager "$packager" --target "$out/"
done

# The AppImage: the same binary, entry and icon in the layout appimagetool expects.
appdir="$PWD/$stage/Glowbar.AppDir"
install -D -m 755 "$stage/glowbar" "$appdir/usr/bin/glowbar"
install -D -m 644 "$stage/glowbar.desktop" "$appdir/usr/share/applications/glowbar.desktop"
mkdir -p "$appdir/usr/share"
cp -r "$stage/icons" "$appdir/usr/share/icons"
# An AppImage can't install the udev rule. It carries it, for docs/LINUX.md's command.
install -D -m 644 linux/udev/70-glowbar.rules "$appdir/usr/lib/udev/rules.d/70-glowbar.rules"
install -m 755 linux/packaging/AppRun "$appdir/AppRun"
cp "$stage/glowbar.desktop" "$stage/icons/hicolor/256x256/apps/glowbar.png" "$appdir/"
ln -s glowbar.png "$appdir/.DirIcon"

# The update information lets AppImage updaters find the newest release on GitHub and
# download only what changed, using the .zsync file made here.
appimage="Glowbar-$version-$machine.AppImage"
(
  cd "$out"
  ARCH="$machine" appimagetool --no-appstream --runtime-file "$APPIMAGE_RUNTIME" \
    --updateinformation "gh-releases-zsync|Kombuchelada|glowbar|latest|Glowbar-*-$machine.AppImage.zsync" \
    "$appdir" "$appimage"
)
[[ -x "$out/$appimage" && -s "$out/$appimage.zsync" ]]

ls -l "$out"
