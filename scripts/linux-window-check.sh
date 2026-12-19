#!/bin/bash
# Runs `glowbar app` where it cannot reach a monitor and uses the real window the way a
# screen reader would, through the desktop's accessibility bus: what it shows, that clicking
# saves the setting, that it follows the settings file, that opening it starts the
# background service, that closing it leaves the service running, and that Quit Glowbar and
# the tray's Quit leave nothing running.
#
#   ./scripts/linux-window-check.sh [--wayland] [--screenshot <file.png>] [path to the glowbar binary]
#
# With no path it builds and runs the optimized binary, the kind that ships. The unoptimized
# one draws too slowly for two changes to come as close together as they do in the real one.
#
# The window is an X11 client of a virtual X display. With --wayland it is a Wayland client
# of a compositor running on that display: muffin, Cinnamon's, which like GNOME's leaves the
# title bar for the window to draw.
#
# It stays off USB by construction: everything runs inside bubblewrap with an empty /dev, so
# no hidraw node exists to open, on a private D-Bus session, with its settings in a temporary
# directory. The desktop services that session starts get a temporary home directory too, and
# can't reach the real session's sockets. Needs bwrap, dbus-run-session, busctl, Xvfb, the AT-SPI registry (at-spi2-core)
# and python3 with gi's Atspi and python-xlib; --wayland also needs muffin, and --screenshot
# ImageMagick's import.
set -euo pipefail

server=x11 screenshot=""
while [[ "${1:-}" == --* ]]; do
  case "$1" in
    --wayland) server=wayland; shift ;;
    --screenshot) screenshot="$(realpath "$2")"; shift 2 ;;
    *) echo "Unknown option $1" >&2; exit 2 ;;
  esac
done
root="$(cd "$(dirname "$0")/.." && pwd)"
if [ $# -eq 0 ]; then
  (cd "$root/linux" && cargo build --release --quiet)
  set -- "$root/linux/target/release/glowbar"
fi
binary="$(realpath "$1")"
work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT
mkdir -p "$work/config" "$work/run" "$work/home"
chmod 700 "$work/run"

# The window as assistive technology sees it. Every command names the process whose window
# it means, since one that has just closed can linger in the registry.
cat > "$work/ui.py" <<'UI'
import sys, time
import gi
gi.require_version("Atspi", "2.0")
from gi.repository import Atspi

def nodes(node):
    yield node
    for index in range(node.get_child_count()):
        child = node.get_child_at_index(index)
        if child is not None:
            yield from nodes(child)

def window(process):
    desktop = Atspi.get_desktop(0)
    for index in range(desktop.get_child_count()):
        application = desktop.get_child_at_index(index)
        try:
            if application is not None and application.get_process_id() == process and application.get_child_count():
                return list(nodes(application))
        except Exception:
            pass
    return []

def find(process, role, name):
    return [node for node in window(process) if node.get_role_name() == role and node.get_name() == name]

def main():
    process, command, arguments = int(sys.argv[1]), sys.argv[2], sys.argv[3:]
    Atspi.init()
    deadline = time.time() + 8
    while True:
        Atspi.get_desktop(0).clear_cache_single() if hasattr(Atspi.Accessible, "clear_cache_single") else None
        tree = window(process)
        if command == "wait":
            done = bool(tree)
        elif command == "list":
            for node in tree:
                print(node.get_role_name(), node.get_name(), sep="\t")
            return 0
        elif command == "has":
            done = bool(find(process, *arguments))
        elif command == "has-not":
            done = bool(tree) and not find(process, *arguments)
        elif command == "pressed":
            states = [node.get_state_set() for node in find(process, "toggle button", arguments[0])]
            done = bool(states) and (states[0].contains(Atspi.StateType.PRESSED) or states[0].contains(Atspi.StateType.CHECKED))
        elif command == "disabled":
            found = find(process, *arguments)
            done = bool(found) and not found[0].get_state_set().contains(Atspi.StateType.ENABLED)
        elif command == "click":
            found = find(process, *arguments)
            if found:
                return 0 if found[0].do_action(0) else 1
            done = False
        elif command == "set":
            found = find(process, "slider", arguments[0])
            if found:
                return 0 if found[0].set_current_value(float(arguments[1])) else 1
            done = False
        elif command == "set-straight-after":
            # Sets a slider, and sets it again a moment after the first value is in the
            # settings file: once the window has drawn that change and gone quiet, and sooner
            # after that save than it saves again.
            name, first, second, settings, line = arguments
            found = find(process, "slider", name)
            if found:
                if not found[0].set_current_value(float(first)):
                    return 1
                while line not in open(settings).read().splitlines():
                    if time.time() > deadline:
                        return 1
                    time.sleep(0.002)
                time.sleep(0.03)
                return 0 if found[0].set_current_value(float(second)) else 1
            done = False
        else:
            raise SystemExit(f"unknown command {command}")
        if done:
            return 0
        if time.time() > deadline:
            return 1
        time.sleep(0.1)

sys.exit(main())
UI

# Asks the window to close: on X11 the way a window manager's close button does, and on
# Wayland, where only the compositor can, with Ctrl and a letter typed at the compositor's
# own window.
cat > "$work/close.py" <<'CLOSE'
import sys
from Xlib import X, XK, display, protocol
from Xlib.ext import xtest

screen = display.Display()
if sys.argv[1] == "wayland":
    keys = [screen.keysym_to_keycode(XK.string_to_keysym(name)) for name in ("Control_L", sys.argv[2])]
    for key in keys:
        xtest.fake_input(screen, X.KeyPress, key)
    for key in reversed(keys):
        xtest.fake_input(screen, X.KeyRelease, key)
    screen.sync()
    sys.exit(0)

def find(window):
    for child in window.query_tree().children:
        if child.get_wm_name() == "Glowbar":
            return child
        found = find(child)
        if found is not None:
            return found

window = find(screen.screen().root)
if window is None:
    raise SystemExit("no window named Glowbar")
data = (32, [screen.intern_atom("WM_DELETE_WINDOW"), X.CurrentTime, 0, 0, 0])
window.send_event(protocol.event.ClientMessage(window=window, client_type=screen.intern_atom("WM_PROTOCOLS"), data=data))
screen.flush()
CLOSE

cat > "$work/inside.sh" <<'INSIDE'
set -euo pipefail
binary="$1" work="$2" screenshot="$3" server="$4"
# This script's own errors belong with its output; the session's services keep theirs.
exec 2>&1
if compgen -G '/dev/hidraw*' > /dev/null; then
  echo "FAIL: device nodes are visible in the sandbox; not starting glowbar"
  exit 1
fi
fail() { echo "FAIL: $1"; echo "--- glowbar's output"; cat "$work"/log*; exit 1; }
settings="$work/config/glowbar/settings.conf"
ui() { python3 -I "$work/ui.py" "$@"; }

# There is no graphics card in here either, so draw in software, and keep the card's own
# driver from being loaded only to find that out.
export LIBGL_ALWAYS_SOFTWARE=1 __GLX_VENDOR_LIBRARY_NAME=mesa
mesa=/usr/share/glvnd/egl_vendor.d/50_mesa.json
[ -e "$mesa" ] && export __EGL_VENDOR_LIBRARY_FILENAMES="$mesa"
unset WAYLAND_DISPLAY
Xvfb -displayfd 3 -screen 0 1280x900x24 -nolisten tcp 3> "$work/display" 2> "$work/xvfb" &
for _ in $(seq 50); do [ -s "$work/display" ] && break; sleep 0.1; done
[ -s "$work/display" ] || { cat "$work/xvfb"; fail "no virtual display"; }
export DISPLAY=":$(cat "$work/display")"
glowbar=("$binary")
if [ "$server" = wayland ]; then
  muffin --wayland --nested --no-x11 > "$work/compositor" 2>&1 &
  for _ in $(seq 100); do [ -S "$XDG_RUNTIME_DIR/wayland-0" ] && break; sleep 0.1; done
  [ -S "$XDG_RUNTIME_DIR/wayland-0" ] || { cat "$work/compositor"; fail "no Wayland compositor"; }
  # With no X display to fall back on, a window that opens is a Wayland one.
  glowbar=(env --unset=DISPLAY WAYLAND_DISPLAY=wayland-0 "$binary")
fi
# What a screen reader turns on. Without it the window keeps no accessibility tree.
busctl --user set-property org.a11y.Bus /org/a11y/bus org.a11y.Status IsEnabled b true

# The process holding a lock, or nothing.
holder() { flock --nonblock --shared "$XDG_RUNTIME_DIR/$1" true 2>/dev/null || head -n 1 "$XDG_RUNTIME_DIR/$1"; }
gone() { for _ in $(seq 50); do kill -0 "$1" 2>/dev/null || return 0; sleep 0.1; done; return 1; }
saved() { for _ in $(seq 50); do grep -qx "$1" "$settings" 2>/dev/null && return 0; sleep 0.1; done; return 1; }
open_window() { "${glowbar[@]}" app 2>> "$work/log.window" & window=$!; opened=$SECONDS; ui "$window" wait || fail "no window appeared"; }

[ -z "$(holder glowbar.lock)" ] || fail "a service is running before the window opened"
open_window
echo "ok    glowbar app opened a window on $server"

service=""
for _ in $(seq 50); do service="$(holder glowbar.lock)"; [ -n "$service" ] && break; sleep 0.1; done
[ -n "$service" ] || fail "opening the window did not start the background service"
[ "$service" != "$window" ] || fail "the window is the service: closing it would stop the service"
echo "ok    it started the background service ($(tr '\0' ' ' < "/proc/$service/cmdline" | sed "s|^$binary ||; s| $||"))"

# /sys still lists a monitor that is plugged into this machine, though its node is not in
# the sandbox's /dev. `glowbar list` reads only /sys.
if "$binary" list > /dev/null 2>&1; then status="Monitor connected"; else status="No monitor connected"; fi
ui "$window" has label "$status" || fail "the window does not say \"$status\""
ui "$window" pressed Static && ui "$window" pressed Orange || fail "the window does not show the default settings"
ui "$window" disabled slider Speed || fail "Speed is not switched off for Static"
echo "ok    it says \"$status\" and shows the default settings, Speed switched off for Static"

ui "$window" click "toggle button" Meteor
saved 'effect = meteor' || fail "clicking Meteor did not save it"
ui "$window" pressed Meteor || fail "Meteor is not shown as chosen"
ui "$window" click "toggle button" Blue
saved 'color = 0050FF' || fail "clicking Blue did not save it"
ui "$window" set Speed 5
saved 'speed = 5' || fail "moving the Speed slider did not save it"
grep -qx 'effect = meteor' "$settings" || fail "a later change undid the effect"
echo "ok    clicking Meteor and Blue and moving Speed to 5 saved each"

# The window saves at most ten times a second, so the second of two changes that close
# together waits its turn. Nothing else happens in the window to remind it.
ui "$window" set-straight-after Speed 2 4 "$settings" 'speed = 2' || fail "Speed could not be set twice in a row"
saved 'speed = 4' || fail "a change made straight after another was not saved"
echo "ok    a change made straight after another is saved too, with nothing else happening in the window"

if [ "$status" = "Monitor connected" ]; then
  problem=""
  for _ in $(seq 100); do problem="$(tail -n +2 "$XDG_RUNTIME_DIR/glowbar.lock")"; [ -n "$problem" ] && break; sleep 0.1; done
  [ -n "$problem" ] || fail "the service did not say why the change could not be sent"
  ui "$window" has label "$problem" || fail "the window does not show the service's problem: $problem"
  echo "ok    the window shows why the service could not send it: $problem"
else
  echo "skip  no monitor plugged in, so the service has nothing to try to send to"
fi

# What `glowbar set`, the tray menu and Home Assistant do: save the file.
printf 'effect = pulse\ncolor = FF0000\nspeed = 2\nbrightness = 10\n' > "$settings.new"
mv "$settings.new" "$settings"
ui "$window" pressed Pulse && ui "$window" pressed Red || fail "the window did not follow a change to the settings file"
ui "$window" disabled slider Brightness || fail "Brightness is not switched off for Pulse"
echo "ok    the window follows the settings file when something else saves it"

# A few seconds after it opens the window looks once more for the service it started, which
# is not doing nothing. Then: clock ticks of processor time it has used, 100 to a second.
while [ $((SECONDS - opened)) -lt 5 ]; do sleep 0.2; done
ticks() { awk '{print $14 + $15}' "/proc/$1/stat"; }
before="$(ticks "$window")"
sleep 1
used=$(( $(ticks "$window") - before ))
[ "$used" -le 2 ] || fail "the window used $used hundredths of a second of processor time in a second of doing nothing"
echo "ok    left alone, the window draws nothing and uses no processor time"

if [ -n "$screenshot" ]; then
  # On Wayland the picture is of the compositor's window, with Glowbar's in it.
  import -window "$(xwininfo -root -tree | awk '/"Glowbar"|"muffin"/ {print $1; exit}')" "$screenshot"
  echo "ok    screenshot in $screenshot"
fi

first=$window
open_window
gone "$first" || fail "a second glowbar app left the first window open"
[ "$(holder glowbar.lock)" = "$service" ] || fail "opening the window again disturbed the service"
echo "ok    opening it again replaces the window and leaves the service alone"

python3 -I "$work/close.py" "$server" w
gone "$window" || fail "the window did not close"
[ "$(holder glowbar.lock)" = "$service" ] || fail "closing the window stopped the service"
echo "ok    closing the window leaves the service running"

if [[ "$(tr '\0' ' ' < "/proc/$service/cmdline")" == *" tray "* ]]; then
  bus=(busctl --user)
  name="$("${bus[@]}" list --no-legend | awk '$1 ~ /^org\.kde\.StatusNotifierItem-/ {print $1; exit}')"
  [ -n "$name" ] || fail "no tray item on the bus"
  item() { "${bus[@]}" --json=short call "$name" /MenuBar com.canonical.dbusmenu GetLayout iias -- 0 -1 0 | python3 -I -c '
import json, sys
for child in json.load(sys.stdin)["data"][1][2]:
    ident, props, _ = child["data"]
    if props.get("label", {}).get("data") == sys.argv[1]: print(ident)' "$1"; }
  window_of_tray() { for _ in $(seq 50); do window="$(holder glowbar-window.lock)"; [ -n "$window" ] && break; sleep 0.1; done; [ -n "$window" ] && ui "$window" wait; }

  "${bus[@]}" call "$name" /MenuBar com.canonical.dbusmenu Event isvu "$(item "Open Glowbar")" clicked s "" 0 > /dev/null
  window_of_tray || fail "the tray menu's Open Glowbar opened no window"
  first=$window
  "${bus[@]}" call "$name" /StatusNotifierItem org.kde.StatusNotifierItem Activate ii 0 0 > /dev/null
  gone "$first" || fail "clicking the tray icon did not bring up a new window"
  window_of_tray || fail "clicking the tray icon opened no window"
  echo "ok    the tray menu's Open Glowbar and a click on the tray icon each open the window"

  "${bus[@]}" call "$name" /MenuBar com.canonical.dbusmenu Event isvu "$(item "Quit")" clicked s "" 0 > /dev/null 2>&1 || true
  gone "$service" && gone "$window" || fail "the tray's Quit left something running"
  echo "ok    the tray's Quit stops the service and closes the window"
  open_window
  for _ in $(seq 50); do service="$(holder glowbar.lock)"; [ -n "$service" ] && break; sleep 0.1; done
  [ -n "$service" ] || fail "opening the window after Quit did not start the service again"
else
  echo "skip  no tray icon in this build"
  open_window
fi

ui "$window" click "toggle button" Off
ui "$window" click "push button" "Quit Glowbar"
gone "$window" || fail "Quit Glowbar did not close the window"
gone "$service" || fail "Quit Glowbar left the service running"
grep -qx 'effect = off' "$settings" || fail "a change made just before Quit Glowbar was not saved"
echo "ok    Quit Glowbar closes the window and stops the service, the last change saved"

if [ "$server" = wayland ]; then
  open_window
  for _ in $(seq 50); do service="$(holder glowbar.lock)"; [ -n "$service" ] && break; sleep 0.1; done
  [ -n "$service" ] || fail "opening the window after Quit Glowbar did not start the service again"
  python3 -I "$work/close.py" "$server" q
  gone "$window" && gone "$service" || fail "Ctrl+Q left something running"
  echo "ok    Ctrl+W closed the window above, and Ctrl+Q quits like the button"
fi

# A service that never shows up, a folder being where its lock goes. The window gives it a
# few seconds and then has to say so by itself, nothing happening in it to make it look.
missing="Glowbar isn't running in the background, so changes are saved but not sent. Open this window again to start it."
rm -f "$XDG_RUNTIME_DIR/glowbar.lock"
mkdir "$XDG_RUNTIME_DIR/glowbar.lock"
open_window
ui "$window" has-not label "$missing" || fail "the window says no service is running before one has had time to start"
ui "$window" has label "$missing" || fail "the window does not say that the service it started never showed up"
python3 -I "$work/close.py" "$server" w
gone "$window" || fail "the window did not close"
echo "ok    the window says so when the service it started never shows up"
INSIDE

# What the session's services have to say about being in a sandbox goes in a file. The
# quoted script is for the shell inside to expand.
# shellcheck disable=SC2016
exec bwrap --bind / / --dev /dev --proc /proc --tmpfs "/run/user/$(id -u)" --unshare-pid --die-with-parent \
  --setenv HOME "$work/home" --setenv XDG_CONFIG_HOME "$work/config" --setenv XDG_RUNTIME_DIR "$work/run" \
  bash -c 'exec dbus-run-session -- bash "$0" "$@" 2> "$2/session"' "$work/inside.sh" "$binary" "$work" "$screenshot" "$server"
