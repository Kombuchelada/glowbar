# Glowbar on Linux

`linux/` holds a Linux version of the `glowbar` command-line tool, written in Rust. It talks
to the same lighting controller with the same reports as the Mac app
([PROTOCOL.md](PROTOCOL.md)), over the kernel's hidraw interface, so it works the same under
X11 and Wayland and on any desktop.

It's a preview. The command-line tool and a background service that sends your settings again
when the monitor reconnects are here; a tray icon and Home Assistant support are not yet.
[ADR 0007](adr/0007-linux-tool-in-rust.md) has the design.

## Requirements

- A Linux kernel with hidraw (every mainstream distribution has it).
- A Rust toolchain, 1.85 or later, to build it.
- The monitor's USB upstream cable (USB-C or USB-B) connected to the computer, as on the Mac.

## Build and install

```sh
git clone https://github.com/Kombuchelada/glowbar.git
cd glowbar
cargo install --path linux    # puts glowbar in ~/.cargo/bin
```

### Let your user open the controller

Linux gives a new HID device node to root only. This udev rule gives the lighting controller
to whoever is logged in at the computer:

```sh
sudo install -m 644 linux/udev/70-glowbar.rules /etc/udev/rules.d/
sudo udevadm control --reload
sudo udevadm trigger --subsystem-match=hidraw
```

To undo it, delete `/etc/udev/rules.d/70-glowbar.rules` and run the last two commands again.

## Usage

```sh
glowbar list                                   # find the lighting controller (no USB traffic)
glowbar info                                   # firmware version and FO-series check (read-only)
glowbar effects                                # list effect names
glowbar set staticColor --color FF4200 --brightness 10
glowbar set rainbowWave --speed 4
glowbar set off
glowbar restore                                # send the saved settings again
```

Speed is 1–6 and brightness is 1–10. The effect names and options are the same as the Mac
CLI's.

`glowbar set` saves what it applies in `~/.config/glowbar/settings.conf` (under
`$XDG_CONFIG_HOME` if you set it). It saves them even when the monitor isn't connected.

`glowbar list` only reads `/sys`, so it works before the udev rule is installed. If `info` or
`set` says it has no permission to open `/dev/hidrawN`, the rule isn't in effect yet.

## Keep your settings when the monitor reconnects

The light bar forgets its effect whenever the monitor cuts power to its USB section: when it's
unplugged or switched to another computer, and over and over while the display sleeps. It
comes back showing its factory effect. `glowbar daemon` stays running and sends the saved
settings every time the controller appears. To run it whenever you're logged in:

```sh
mkdir -p ~/.config/systemd/user
cp linux/systemd/glowbar.service ~/.config/systemd/user/
systemctl --user daemon-reload
systemctl --user enable --now glowbar
```

The unit expects the binary where `cargo install` put it, `~/.cargo/bin/glowbar`. It only
sends something when the controller appears, and nothing at all until `glowbar set` has saved
settings.

`journalctl --user -u glowbar` shows a line for every time it sent the settings. That log is
the way to tell that it works: pulling the USB cable doesn't make the light bar forget its
effect (the monitor still powers it), so the bar looks the same before and after.

The settings go out as soon as udev has handed the device to you. When the monitor's whole
USB hub comes back at once, that can be two or three seconds after the controller appears.

To stop and remove it:

```sh
systemctl --user disable --now glowbar
rm ~/.config/systemd/user/glowbar.service
```

## Development

```sh
cd linux
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test
```

The tests stay off USB: they check report bytes against
[protocol-vectors.txt](protocol-vectors.txt), drive the session through a fake transport, and
point the device-node watcher at a scratch directory.
