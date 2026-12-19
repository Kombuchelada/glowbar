#!/bin/sh
# Runs after the package is installed, upgraded or removed. It has udev read its rules again
# and apply them to the devices already plugged in, so a monitor that's connected can be
# used (or, after removal, no longer can) without replugging it.
#
# In a container or a chroot there's no udev running, and nothing to do. Nothing here can
# fail the installation, and there's no `exit`: pacman runs this inside a function.
if command -v udevadm > /dev/null 2>&1 && [ -d /run/udev ]; then
    udevadm control --reload || true
    udevadm trigger --subsystem-match=hidraw || true
fi
