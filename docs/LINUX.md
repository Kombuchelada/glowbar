# Glowbar on Linux

`linux/` holds a Linux version of the `glowbar` command-line tool, written in Rust. It talks
to the same lighting controller with the same reports as the Mac app
([PROTOCOL.md](PROTOCOL.md)), over the kernel's hidraw interface, so it works the same under
X11 and Wayland and on any desktop.

It's a preview. The command-line tool is here; a background service that sends your settings
again when the monitor reconnects, a tray icon and Home Assistant support are not yet.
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
```

Speed is 1–6 and brightness is 1–10. The effect names and options are the same as the Mac
CLI's.

`glowbar list` only reads `/sys`, so it works before the udev rule is installed. If `info` or
`set` says it has no permission to open `/dev/hidrawN`, the rule isn't in effect yet.

The light bar forgets its effect whenever the monitor cuts power to its USB section, which it
does while the display sleeps. Until the background service exists, run `glowbar set` again
after that.

## Development

```sh
cd linux
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test
```

The tests stay off USB: they check report bytes against
[protocol-vectors.txt](protocol-vectors.txt) and drive the session through a fake transport.
