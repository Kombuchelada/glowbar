#!/bin/bash
# Runs `glowbar tray` where it cannot reach a monitor and checks what it publishes on D-Bus:
# the tray item, its icon and its menu, and that choosing a menu option saves the setting.
#
#   ./scripts/linux-tray-check.sh [path to the glowbar binary]
#
# It stays off USB by construction: the tray runs inside bubblewrap with an empty /dev, so
# no hidraw node exists for it to open, on a private D-Bus session, with its settings in a
# temporary directory. Needs bwrap, dbus-run-session and busctl.
set -euo pipefail

root="$(cd "$(dirname "$0")/.." && pwd)"
binary="$(realpath "${1:-$root/linux/target/debug/glowbar}")"
work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT
mkdir -p "$work/config" "$work/run"
chmod 700 "$work/run"

cat > "$work/inside.sh" <<'INSIDE'
set -euo pipefail
binary="$1" work="$2"
if compgen -G '/dev/hidraw*' > /dev/null; then
  echo "FAIL: device nodes are visible in the sandbox; not starting glowbar" >&2
  exit 1
fi
bus=(busctl --address="$DBUS_SESSION_BUS_ADDRESS")
fail() { echo "FAIL: $1" >&2; echo "--- glowbar's output" >&2; cat "$work/log" >&2; exit 1; }

"$binary" tray 2> "$work/log" &
tray=$!
trap 'kill $tray 2>/dev/null || true' EXIT

name=""
for _ in $(seq 50); do
  name="$("${bus[@]}" list --no-legend | awk '$1 ~ /^org\.kde\.StatusNotifierItem-/ {print $1; exit}')"
  [ -n "$name" ] && break
  sleep 0.1
done
[ -n "$name" ] || fail "no StatusNotifierItem appeared on the bus"
echo "ok    tray item on the bus: $name"

property() { "${bus[@]}" get-property "$name" /StatusNotifierItem org.kde.StatusNotifierItem "$1"; }
[ "$(property Id)" = 's "glowbar"' ] || fail "Id is $(property Id)"
sizes="$("${bus[@]}" --json=short get-property "$name" /StatusNotifierItem org.kde.StatusNotifierItem IconPixmap \
  | python3 -I -c 'import json,sys; print(" ".join(f"{w}x{h}" if len(d)==w*h*4 else f"{w}x{h}:BAD" for w,h,d in json.load(sys.stdin)["data"]))')"
case "$sizes" in *BAD*|"") fail "icon pixmaps are the wrong size: $sizes" ;; esac
echo "ok    icon sizes: $sizes"

layout() { "${bus[@]}" --json=short call "$name" /MenuBar com.canonical.dbusmenu GetLayout iias -- 0 -1 0; }
# Prints "id<TAB>depth<TAB>label<TAB>enabled<TAB>toggle-state" for every menu item.
items() {
  layout | python3 -I -c '
import json, sys
def walk(node, depth):
    ident, props, children = node
    get = lambda key, default: props.get(key, {}).get("data", default)
    if depth: print(ident, depth, get("label", "(separator)"), get("enabled", True), get("toggle-state", ""), sep="\t")
    for child in children: walk(child["data"], depth + 1)
walk(json.load(sys.stdin)["data"][1], 0)'
}
menu="$(items)"
echo "$menu" | awk -F'\t' '$2 == 1 {print "      " $3}'
# /sys still lists a monitor that is plugged into this machine, though its node is not in
# the sandbox's /dev. `glowbar list` reads only /sys.
if "$binary" list > /dev/null 2>&1; then status="Monitor connected"; else status="No monitor connected"; fi
# A left click opens the window in a build that has one, and the menu in one that doesn't.
# scripts/linux-window-check.sh clicks Open Glowbar; there is no display to open it on here.
if echo "$menu" | awk -F'\t' '$2 == 1 && $3 == "Open Glowbar" {found = 1} END {exit !found}'; then is_menu=false; else is_menu=true; fi
[ "$(property ItemIsMenu)" = "b $is_menu" ] || fail "ItemIsMenu is $(property ItemIsMenu), so a left click would open the wrong thing"
for label in "$status" "Effect: Static" "Color: Orange" "Speed: 3" "Brightness: 100%" "Send Again" "Quit"; do
  echo "$menu" | awk -F'\t' -v label="$label" '$2 == 1 && $3 == label {found = 1} END {exit !found}' || fail "no top-level menu item \"$label\""
done
echo "ok    menu shows the default settings under the status line \"$status\""
if $is_menu; then echo "ok    a left click opens the menu: this build has no window"; else echo "ok    a left click opens the window, which the menu's Open Glowbar does too"; fi

off="$(echo "$menu" | awk -F'\t' '$2 == 2 && $3 == "Off" {print $1}')"
[ -n "$off" ] || fail "no Off option in the Effect submenu"
"${bus[@]}" call "$name" /MenuBar com.canonical.dbusmenu Event isvu "$off" clicked s "" 0 > /dev/null
for _ in $(seq 30); do
  grep -qx 'effect = off' "$work/config/glowbar/settings.conf" 2>/dev/null && break
  sleep 0.1
done
grep -qx 'effect = off' "$work/config/glowbar/settings.conf" || fail "choosing Off did not save it"
echo "ok    choosing Effect > Off saved it"

if [ "$status" = "Monitor connected" ]; then
  for _ in $(seq 30); do
    grep -q 'Could not restore the lighting' "$work/log" && break
    sleep 0.1
  done
  grep -q 'Could not restore the lighting' "$work/log" || fail "the service did not try to send the saved change"
  echo "ok    the service noticed the change and tried to send it (no device node here, so it could not)"
else
  echo "skip  no monitor plugged in, so the service has nothing to try to send to"
fi

menu="$(items)"
echo "$menu" | awk -F'\t' '$2 == 1 && $3 == "Effect: Off" {found = 1} END {exit !found}' || fail "the menu does not show Effect: Off after choosing it"
echo "$menu" | awk -F'\t' '$2 == 1 && $3 ~ /^Brightness/ && $4 == "False" {found = 1} END {exit !found}' || fail "Brightness is not greyed out for Off"
echo "ok    the menu now shows Effect: Off, with the settings Off does not use greyed out"

if "$binary" daemon 2> "$work/second"; then fail "a second service started"; fi
grep -q 'already running' "$work/second" || fail "a second service did not say why it stopped: $(cat "$work/second")"
echo "ok    a second service refuses to start"
INSIDE

exec bwrap --bind / / --dev /dev --die-with-parent \
  --setenv XDG_CONFIG_HOME "$work/config" --setenv XDG_RUNTIME_DIR "$work/run" \
  dbus-run-session -- bash "$work/inside.sh" "$binary" "$work"
