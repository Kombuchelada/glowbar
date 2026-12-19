# Glowbar on Linux

`linux/` holds a Linux version of Glowbar, written in Rust. It talks to the same lighting
controller with the same reports as the Mac app ([PROTOCOL.md](PROTOCOL.md)), over the
kernel's hidraw interface, so it works the same under X11 and Wayland and on any desktop.

It's a preview: a window, the command-line tool, a tray icon, a background service that
sends your settings again when the monitor reconnects, and the light bar as a light in Home
Assistant. [ADR 0007](adr/0007-linux-tool-in-rust.md) and
[ADR 0008](adr/0008-linux-window-drawn-on-the-cpu.md) have the design.

## Requirements

- A Linux kernel with hidraw (every mainstream distribution has it).
- A Rust toolchain, 1.95 or later, to build it. No libraries have to be installed for it:
  the window brings its own fonts and draws without a graphics driver.
- For the tray icon, a panel that shows StatusNotifierItem icons: KDE Plasma and Cinnamon do,
  and GNOME does with the AppIndicator extension.
- The monitor's USB upstream cable (USB-C or USB-B) connected to the computer, as on the Mac.

## Build and install

```sh
git clone https://github.com/Kombuchelada/glowbar.git
cd glowbar
cargo install --path linux    # puts glowbar in ~/.cargo/bin
```

`cargo install --path linux --no-default-features` leaves the window, the tray icon and Home
Assistant out, and with them every dependency but `libc`. Add `--features window`,
`--features tray` or `--features home-assistant` to keep one of them, or two with a comma
between.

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
glowbar home-assistant                         # check the connection to Home Assistant's broker
glowbar app                                    # open the window
```

Speed is 1–6 and brightness is 1–10. The effect names and options are the same as the Mac
CLI's.

`glowbar set` saves what it applies in `~/.config/glowbar/settings.conf` (under
`$XDG_CONFIG_HOME` if you set it). It saves them even when the monitor isn't connected.

`glowbar list` only reads `/sys`, so it works before the udev rule is installed. If `info` or
`set` says it has no permission to open `/dev/hidrawN`, the rule isn't in effect yet.

## The Glowbar window

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="images/linux-window-dark.png">
    <img src="images/linux-window-light.png" width="456" alt="The Glowbar window: a Monitor connected line, a grid of 16 effect buttons, nine color buttons labelled by name, a hex field, speed and brightness sliders, and Send Again and Quit Glowbar buttons">
  </picture>
</p>

`glowbar app` opens a window with the Mac panel's controls: the effects, the nine named
colors, a color picker and a hex field for any other color, and speed and brightness
sliders. The ones the current effect doesn't use are greyed out. A change is saved and sent
as you make it.

- **Closing the window leaves Glowbar running** in the background, as the tray icon, so
  your settings are still sent again when the monitor reconnects. Ctrl+W closes it too.
- **Quit Glowbar** (or Ctrl+Q) closes the window and stops the background part as well.
- Opening the window starts the background part if it isn't running, so the window is all
  you need to start.
- Opening it again while it's open closes that window and brings up a fresh one.
- The first line says whether the monitor is connected. If the settings can't reach the
  light bar, the line under it says why.

To have Glowbar in the applications menu:

```sh
mkdir -p ~/.local/share/applications ~/.local/share/icons/hicolor/scalable/apps
cp linux/applications/glowbar.desktop ~/.local/share/applications/
cp linux/icons/glowbar.svg ~/.local/share/icons/hicolor/scalable/apps/
```

The entry expects the binary at `~/.cargo/bin/glowbar`.

The window is drawn by Glowbar itself, not by a desktop's toolkit, so it doesn't depend on
which desktop you run (GNOME, Cinnamon, KDE Plasma, COSMIC), on X11 or Wayland, or on
graphics acceleration. So far it has been tried under Cinnamon on X11 and as a Wayland
window under Cinnamon's compositor. It uses about 20 MB of memory while it's open and none
when it's closed: it's a separate program from the tray icon, which uses about 9 MB. Screen
readers get its controls by name.

## Tray icon

`glowbar tray` puts an icon in the panel's tray: a bar that is filled while the light bar is
lit, and hollow when it's off or the monitor isn't connected. A left click opens the Glowbar
window. Its menu (a right click) has Open Glowbar, the effect, and the color, speed and
brightness for effects that use them. The colors are the Mac panel's swatches by name; for
any other color, use the window or `glowbar set --color`. Quit in the menu stops Glowbar and
closes the window.

The tray icon is also the background service described below, so run one or the other. To
start it at login:

```sh
mkdir -p ~/.config/autostart
cp linux/autostart/glowbar.desktop ~/.config/autostart/
```

The entry expects the binary at `~/.cargo/bin/glowbar`. To try it now, run `glowbar tray`.

## Keep your settings when the monitor reconnects

The light bar forgets its effect whenever the monitor cuts power to its USB section: when it's
unplugged or switched to another computer, and over and over while the display sleeps. It
comes back showing its factory effect. `glowbar daemon` stays running and sends the saved
settings every time the controller appears, and whenever the settings file changes. The tray
icon does the same, so this is for a computer where you don't want the icon. To run it
whenever you're logged in:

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

## Home Assistant

With an MQTT broker named in `~/.config/glowbar/home-assistant.conf`, the service (`glowbar
daemon` or `glowbar tray`) shows the light bar in Home Assistant as a light with on/off,
brightness, color and the effect list, plus a Speed number. It's the same device the Mac app
publishes, so [HOME_ASSISTANT.md](HOME_ASSISTANT.md) describes the entities, and what you
need on the Home Assistant side: the MQTT integration, and a broker such as the Mosquitto
add-on.

```sh
install -m 600 /dev/null ~/.config/glowbar/home-assistant.conf    # only you can read it
```

Then put the broker in it:

```text
host = homeassistant.local
username = glowbar
password = the broker login's password
```

`host` is all it needs. The others are `port` (1883, or 8883 with TLS), `tls = yes` for a
broker whose certificate your system trusts, `username` and `password` (everything after
the `=`), and `discovery_prefix` if your Home Assistant doesn't use `homeassistant`.

`glowbar home-assistant` tries the connection once and says what went wrong if it fails. It
doesn't touch the monitor. The running service picks up a change to the file by itself, and
its log (`journalctl --user -u glowbar`) has a line for each time it connects or can't.

What it does:

- A change made in Home Assistant is saved to `settings.conf` and sent to the monitor like
  any other change. A change made with `glowbar set` or the tray shows up in Home Assistant.
- Turning the light on from Home Assistant brings back the effect it had before it was
  turned off.
- The light shows as unavailable when Glowbar isn't running or can't reach the broker, and
  when the monitor isn't plugged in or its lighting can't be reached. Commands sent while
  the monitor is away are still saved, and go out when it comes back.
- An unreachable broker is retried quietly, after 2 seconds at first and then less often, up
  to once a minute.
- The light keeps its identity in Home Assistant through the ID in
  `~/.config/glowbar/home-assistant-id`. Keep that file when you reinstall, or Home Assistant
  sees a new device.

Unlike the Mac app, it doesn't say goodbye before the computer sleeps: Home Assistant shows
the light as unavailable once the broker has missed it for 45 seconds.

## Development

```sh
cd linux
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test
cargo clippy --all-targets --no-default-features -- -D warnings   # the build with libc alone
cargo clippy --all-targets --no-default-features --features tray -- -D warnings
cargo clippy --all-targets --no-default-features --features home-assistant -- -D warnings
cargo clippy --all-targets --no-default-features --features window -- -D warnings
../scripts/linux-tray-check.sh                                    # the tray, in a sandbox
../scripts/linux-home-assistant-check.sh                          # Home Assistant, in a sandbox
../scripts/linux-window-check.sh                                  # the window on X11, in a sandbox
../scripts/linux-window-check.sh --wayland                        # and on Wayland
```

The tests stay off USB: they check report bytes against
[protocol-vectors.txt](protocol-vectors.txt), drive the session through a fake transport, and
point the watcher at scratch directories. `scripts/linux-tray-check.sh` runs the real
`glowbar tray` on a private D-Bus session inside bubblewrap with an empty `/dev`, and checks
the icon and menu it publishes and that choosing a menu option saves it.
`scripts/linux-home-assistant-check.sh` runs the real `glowbar daemon` in the same kind of
sandbox against a mosquitto broker in Docker, and checks what Home Assistant would see: the
discovery messages, availability, state, what commands do, and what happens when the broker
restarts, the password is wrong, or the certificate isn't trusted.

The window's tests click and type in its panel through the accessibility tree with no
display, and check the drawing pixel by pixel. `scripts/linux-window-check.sh` then runs the
real `glowbar app` in the sandbox on a virtual display, as an X11 window or (`--wayland`) a
Wayland one under Cinnamon's compositor, and uses it the way a screen reader would: what it
shows, that a click saves the setting, that it follows the settings file, that opening it
starts the service and closing it leaves the service running, and that Quit Glowbar and the
tray's Quit leave nothing running. `--screenshot <file.png>` keeps a picture of it.

`scripts/linux-window-pictures.sh` makes the pictures of the window in `docs/images` again
after its looks change. It draws the panel with the window's own code and no display.
