#!/bin/bash
# Installs each package scripts/linux-packages.sh built in a clean container of a
# distribution that uses it, the way that distribution's users would, and checks what
# ends up on the system: the version, the files, that the binary runs there, that every
# library it can load came with it, and that removing the package takes it away again.
#
#   ./scripts/linux-packages-check.sh [packages-dir]   (default: build/linux-packages)
#
# It stays off USB by construction: a container has a /dev of its own with no hidraw nodes,
# and the only glowbar command run is `glowbar effects`, which opens nothing. Needs docker.
set -euo pipefail

root="$(cd "$(dirname "$0")/.." && pwd)"
packages="$(realpath "${1:-$root/build/linux-packages}")"
version="$(sed -n 's/^version = "\(.*\)"$/\1/p' "$root/linux/Cargo.toml" | head -n 1)"
machine="$(uname -m)"

work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT

cat > "$work/inside.sh" <<'INSIDE'
set -euo pipefail
kind="$1" version="$2"
ok() { echo "ok    $1"; }
fail() { echo "FAIL: $1" >&2; exit 1; }
if compgen -G '/dev/hidraw*' > /dev/null; then
  fail "device nodes are visible in the container; not running glowbar"
fi

if [ "$kind" = appimage ]; then
  cp /packages/Glowbar-"$version"-"$(uname -m)".AppImage /tmp/Glowbar.AppImage
  cd /tmp
  # A container has no FUSE, so the AppImage unpacks itself to run.
  # Read whole before it's searched: see the note at the next `glowbar effects`.
  effects="$(./Glowbar.AppImage --appimage-extract-and-run effects)"
  grep -q '^staticColor' <<< "$effects" || fail "the AppImage didn't run glowbar effects"
  ok "the AppImage runs with nothing else installed"
  information="$(./Glowbar.AppImage --appimage-updateinformation)"
  [ "$information" = "gh-releases-zsync|Kombuchelada|glowbar|latest|Glowbar-*-$(uname -m).AppImage.zsync" ] \
    || fail "the AppImage's update information is \"$information\""
  ok "the AppImage says where its updates are"
  # docs/LINUX.md's way to get the udev rule out of it.
  ./Glowbar.AppImage --appimage-extract usr/lib/udev/rules.d/70-glowbar.rules > /dev/null
  grep -q 'TAG+="uaccess"' squashfs-root/usr/lib/udev/rules.d/70-glowbar.rules \
    || fail "the udev rule didn't come out of the AppImage"
  ok "the udev rule can be taken out of the AppImage"
  exit 0
fi

case "$kind" in
  deb)
    export DEBIAN_FRONTEND=noninteractive
    apt-get update -qq
    apt-get install -y -qq /packages/glowbar_"$version"-*.deb > /dev/null
    installed="$(dpkg-query -W -f '${Version}' glowbar)"
    license=/usr/share/doc/glowbar/copyright
    remove() { apt-get remove -y -qq glowbar > /dev/null; }
    ;;
  rpm)
    dnf install -y -q /packages/glowbar-"$version"-*.rpm > /dev/null 2>&1
    installed="$(rpm -q --qf '%{VERSION}-%{RELEASE}' glowbar)"
    license=/usr/share/licenses/glowbar/LICENSE
    remove() { dnf remove -y -q glowbar > /dev/null 2>&1; }
    ;;
  arch)
    package="$(echo /packages/glowbar-"$version"-*.pkg.tar.zst)"
    pacman -Sy --noconfirm > /dev/null
    pacman -U --noconfirm "$package" > /dev/null
    # pacman installs no optional dependencies. Installing them by name also shows that
    # each one is the name of a package.
    bsdtar -xOf "$package" .PKGINFO | sed -n 's/^optdepend = \([^:]*\):.*/\1/p' \
      | xargs pacman -S --noconfirm --needed > /dev/null
    ok "every optional dependency is a package"
    installed="$(pacman -Q glowbar | cut -d' ' -f2)"
    license=/usr/share/licenses/glowbar/LICENSE
    remove() { pacman -R --noconfirm glowbar > /dev/null; }
    ;;
esac

[ "$installed" = "$version-1" ] || fail "installed version is $installed, not $version-1"
ok "installed glowbar $installed"

files=(
  /usr/bin/glowbar
  /usr/share/applications/glowbar.desktop
  /usr/share/icons/hicolor/16x16/apps/glowbar.png
  /usr/share/icons/hicolor/48x48/apps/glowbar.png
  /usr/share/icons/hicolor/256x256/apps/glowbar.png
  /usr/lib/udev/rules.d/70-glowbar.rules
  /usr/lib/systemd/user/glowbar.service
  /usr/share/glowbar/autostart/glowbar.desktop
  "$license"
)
for file in "${files[@]}"; do
  [ -f "$file" ] || fail "$file is missing"
  [ "$(stat -c '%U:%G' "$file")" = root:root ] || fail "$file doesn't belong to root"
  mode="$(stat -c '%a' "$file")"
  if [ "$file" = /usr/bin/glowbar ]; then expected=755; else expected=644; fi
  [ "$mode" = "$expected" ] || fail "$file has mode $mode, not $expected"
done
ok "its ${#files[@]} files are in place"

# Fedora's /usr/sbin is a link to /usr/bin and comes first on root's PATH.
[ "$(readlink -f "$(command -v glowbar)")" = /usr/bin/glowbar ] || fail "glowbar isn't on the PATH, where the desktop entries expect it"
# Each list is read whole before it's searched: a search that stops at the first match
# closes the pipe on whatever is still writing to it, and that counts as a failure.
effects="$(glowbar effects)"
grep -q '^staticColor' <<< "$effects" || fail "glowbar effects didn't list the effects"
ok "the binary runs here"

# The window loads these when it opens. The package manager has to have brought them.
libraries="$(grep -aoE 'lib[A-Za-z0-9_+-]+\.so\.[0-9]+' /usr/bin/glowbar | sort -u)"
# The C library is always among them: without it, the search above has stopped finding names.
grep -qx 'libc\.so\.6' <<< "$libraries" || fail "couldn't read the library names out of the binary"
installed="$(ldconfig -p)"
missing=""
for library in $libraries; do
  grep -qF "$library " <<< "$installed" || missing="$missing $library"
done
[ -z "$missing" ] || fail "libraries the binary can load aren't installed:$missing"
ok "every library the binary can load is installed"

remove
for file in "${files[@]}"; do
  [ ! -e "$file" ] || fail "$file is still there after removing the package"
done
ok "removing the package removes its files"
INSIDE

# <kind> <image>
check() {
  echo "== $1 on $2"
  docker run --rm -v "$packages:/packages:ro" -v "$work/inside.sh:/inside.sh:ro" "$2" \
    bash /inside.sh "$1" "$version"
}

check deb debian:12
check deb ubuntu:24.04
check rpm almalinux:8
check rpm fedora:latest
if [[ "$machine" == x86_64 ]]; then
  check arch archlinux:latest
else
  echo "== arch: skipped, Arch's container image is x86_64 only"
fi
check appimage debian:12
echo "All package checks passed."
