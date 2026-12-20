# Glowbar on Linux

`linux/` holds a Linux version of Glowbar, written in Rust. It talks to the same lighting
controller with the same reports as the Mac app ([PROTOCOL.md](PROTOCOL.md)), over the
kernel's hidraw interface, so it works the same under X11 and Wayland and on any desktop.

It has a window, the command-line tool, a tray icon, a background service that sends your
settings again when the monitor reconnects, and the light bar as a light in Home Assistant.
There are packages for apt, dnf and pacman, and an AppImage.
[ADR 0007](adr/0007-linux-tool-in-rust.md) and
[ADR 0008](adr/0008-linux-window-drawn-on-the-cpu.md) have the design.

## Requirements

- A Linux kernel with hidraw (every mainstream distribution has it), on x86-64 or 64-bit
  ARM. The packages run on anything with glibc 2.28 or later: Debian 10, Ubuntu 18.10,
  RHEL 8, and everything since.
- No libraries beyond the C library: the window brings its own fonts and draws without a
  graphics driver. It loads the Wayland or X11 client libraries when it opens, which every
  desktop has, and which the packages name so a minimal system gets them too.
- For the tray icon, a panel that shows StatusNotifierItem icons: KDE Plasma and Cinnamon do,
  and GNOME does with the AppIndicator extension.
- The monitor's USB upstream cable (USB-C or USB-B) connected to the computer, as on the Mac.

## Install

### From the package repository

Add the repository once, and Glowbar installs and updates with the rest of your system.
The repositories are at [kombuchelada.github.io/packages](https://kombuchelada.github.io/packages/),
which also has the signing key's fingerprint.

Debian, Ubuntu, Linux Mint:

```sh
sudo install -d -m 0755 /etc/apt/keyrings
sudo curl -fsSL -o /etc/apt/keyrings/kombuchelada.asc https://kombuchelada.github.io/packages/key.asc
echo "deb [signed-by=/etc/apt/keyrings/kombuchelada.asc] https://kombuchelada.github.io/packages/apt stable main" | sudo tee /etc/apt/sources.list.d/kombuchelada.list
sudo apt update
sudo apt install glowbar
```

Fedora, RHEL, AlmaLinux, Rocky Linux:

```sh
sudo curl -fsSL -o /etc/yum.repos.d/kombuchelada.repo https://kombuchelada.github.io/packages/rpm/kombuchelada.repo
sudo dnf install glowbar
```

Arch Linux:

```sh
curl -fsSL https://kombuchelada.github.io/packages/key.asc | sudo pacman-key --add -
sudo pacman-key --lsign-key A268521A4870053F4D8B494E7D226F0F9384A49D
printf '\n[kombuchelada]\nServer = https://kombuchelada.github.io/packages/arch/$arch\n' | sudo tee -a /etc/pacman.conf
sudo pacman -Sy glowbar
```

Then open Glowbar from the applications menu, or run `glowbar app`.

### A single package, or the AppImage

Each [release](https://github.com/Kombuchelada/glowbar/releases) has the same packages
attached, for `amd64`/`x86_64` and `arm64`/`aarch64`. Installed this way they don't update
by themselves:

```sh
sudo apt install ./glowbar_<version>-1_amd64.deb            # Debian, Ubuntu, Linux Mint
sudo dnf install ./glowbar-<version>-1.x86_64.rpm           # Fedora, RHEL and the like
sudo pacman -U glowbar-<version>-1-x86_64.pkg.tar.zst       # Arch Linux
```

The AppImage runs on any distribution without installing anything:

```sh
chmod +x Glowbar-<version>-x86_64.AppImage
./Glowbar-<version>-x86_64.AppImage                # opens the window
./Glowbar-<version>-x86_64.AppImage set off        # with arguments, it's the glowbar command
```

An AppImage can't install the udev rule that lets you open the controller, so do that once
yourself. The rule is inside it:

```sh
./Glowbar-<version>-x86_64.AppImage --appimage-extract usr/lib/udev/rules.d/70-glowbar.rules
sudo install -m 644 squashfs-root/usr/lib/udev/rules.d/70-glowbar.rules /etc/udev/rules.d/
sudo udevadm control --reload
sudo udevadm trigger --subsystem-match=hidraw
```

The `.zsync` file next to it is for AppImage updaters such as AppImageUpdate, which find the
newest release and download only what changed.

### What a package installs

| File | What it's for |
| --- | --- |
| `/usr/bin/glowbar` | The program: the window, the tray icon, the service and the command line |
| `/usr/share/applications/glowbar.desktop` and the icon | Glowbar in the applications menu |
| `/usr/lib/udev/rules.d/70-glowbar.rules` | Lets whoever is logged in at the computer open the lighting controller. The package has udev apply it right away |
| `/usr/lib/systemd/user/glowbar.service` | The [background service](#keep-your-settings-when-the-monitor-reconnects) without a tray icon. Not enabled until you enable it |
| `/usr/share/glowbar/autostart/glowbar.desktop` | The [tray icon at login](#tray-icon), once you copy it to `~/.config/autostart` |

Nothing starts by itself after installing: open Glowbar once and it keeps running in the tray
until you log out. After an update, the Glowbar that's running is still the old one until you
quit it and open it again, or log in again.

Removing the package removes all of it. Your settings stay in `~/.config/glowbar`.

### Build from source

With a Rust toolchain, 1.95 or later:

```sh
git clone https://github.com/Kombuchelada/glowbar.git
cd glowbar
cargo install --path linux    # puts glowbar in ~/.cargo/bin
```

`cargo install --path linux --no-default-features` leaves the window, the tray icon and Home
Assistant out, and with them every dependency but `libc`. Add `--features window`,
`--features tray` or `--features home-assistant` to keep one of them, or two with a comma
between.

Linux gives a new HID device node to root only. This udev rule, which the packages install
for you, gives the lighting controller to whoever is logged in at the computer:

```sh
sudo install -m 644 linux/udev/70-glowbar.rules /etc/udev/rules.d/
sudo udevadm control --reload
sudo udevadm trigger --subsystem-match=hidraw
```

To undo it, delete `/etc/udev/rules.d/70-glowbar.rules` and run the last two commands again.

The desktop entries and the systemd unit in `linux/` expect the binary where `cargo install`
put it, `~/.cargo/bin/glowbar`. Copy them into place yourself:

```sh
mkdir -p ~/.local/share/applications ~/.local/share/icons
cp linux/applications/glowbar.desktop ~/.local/share/applications/      # the applications menu
cp -r linux/icons/hicolor ~/.local/share/icons/                         # and its icon
```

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
`set` says it has no permission to open `/dev/hidrawN`, the rule isn't in effect yet:
replugging the monitor's USB cable applies it.

## The Glowbar window

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="images/linux-window-dark.png">
    <img src="images/linux-window-light.png" width="376" alt="The Glowbar window: a Monitor connected line, a grid of 16 effect tiles each with an icon and Static filled in, a line saying what the effect does, nine round color swatches with their names under them and a ring around Red, a strip of hues, a hex field, speed and brightness sliders, and a Quit Glowbar button">
  </picture>
</p>

`glowbar app` opens a window with the Mac panel's controls, laid out the way that panel
is: a tile for each effect and a line saying what the chosen one does, the nine named
colors, a strip of hues to drag along, a color picker and a hex field for any other color,
and speed and brightness sliders. The ones the current effect doesn't use are dimmed. A
change is saved and sent as you make it.

- **Closing the window leaves Glowbar running** in the background, as the tray icon, so
  your settings are still sent again when the monitor reconnects. Ctrl+W closes it too.
- **Quit Glowbar** (or Ctrl+Q) closes the window and stops the background part as well.
- Opening the window starts the background part if it isn't running, so the window is all
  you need to start.
- Opening it again while it's open closes that window and brings up a fresh one.
- The first line says whether the monitor is connected. If the settings can't reach the
  light bar, the line under it says why. The arrow beside it sends the settings again.
- Nothing is told apart by hue alone: the chosen effect is the one filled tile, the chosen
  color has a ring around it and every color its name under it, and the dot beside the
  first line is filled when a monitor is connected and hollow when not.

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
cp /usr/share/glowbar/autostart/glowbar.desktop ~/.config/autostart/
```

Built from source, the entry to copy is `linux/autostart/glowbar.desktop`. To try it now, run
`glowbar tray`.

## Keep your settings when the monitor reconnects

The light bar forgets its effect whenever the monitor cuts power to its USB section: when it's
unplugged or switched to another computer, and over and over while the display sleeps. It
comes back showing its factory effect. `glowbar daemon` stays running and sends the saved
settings every time the controller appears, and whenever the settings file changes. The tray
icon does the same, so this is for a computer where you don't want the icon. To run it
whenever you're logged in:

```sh
systemctl --user enable --now glowbar
```

Built from source, put the unit in place first: `mkdir -p ~/.config/systemd/user`,
`cp linux/systemd/glowbar.service ~/.config/systemd/user/` and
`systemctl --user daemon-reload`. It only sends something when the controller appears, and
nothing at all until `glowbar set` has saved settings.

`journalctl --user -u glowbar` shows a line for every time it sent the settings. That log is
the way to tell that it works: pulling the USB cable doesn't make the light bar forget its
effect (the monitor still powers it), so the bar looks the same before and after.

The settings go out as soon as udev has handed the device to you. When the monitor's whole
USB hub comes back at once, that can be two or three seconds after the controller appears.

To stop it, `systemctl --user disable --now glowbar`. A unit you copied in yourself is at
`~/.config/systemd/user/glowbar.service`.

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
../scripts/linux-window-check.sh                                  # the window on X11, in a sandbox; builds the optimized binary
../scripts/linux-window-check.sh --wayland                        # and on Wayland
../scripts/linux-packages.sh                                      # the packages, built in Docker
../scripts/linux-packages-check.sh                                # each one installed in a clean container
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
shows, that a click saves the setting and so does a second change straight after it, that
it follows the settings file, that opening it starts the service and closing it leaves the
service running, that it says so when the service never shows up, and that Quit Glowbar and
the tray's Quit leave nothing running. It builds and runs the optimized binary, because the
unoptimized one draws too slowly for two changes to come as close together as they really do. `--screenshot <file.png>` keeps a picture of it.

`scripts/linux-packages.sh` builds the .deb, the .rpm, the Arch package and the AppImage in
Docker (`linux/packaging/`), against the oldest C library the packages support, and
`scripts/linux-packages-check.sh` installs each one in a clean container of Debian, Ubuntu,
AlmaLinux 8, Fedora and Arch: the files and their modes, that the binary runs there, that
every library it can load came with the package, and that removing it leaves nothing behind.
[ADR 0009](adr/0009-linux-packages-and-repositories.md) has the reasons, and
[RELEASING.md](RELEASING.md) how a release publishes them.

The applications-menu icon is the Mac app's. `scripts/linux-icons.sh` makes
`linux/icons/hicolor` from `assets/icon.png` again after that changes.

`scripts/linux-window-pictures.sh` makes the pictures of the window in `docs/images` again
after its looks change. It draws the panel with the window's own code and no display. The
picture shown when a link to Glowbar is shared has the dark one in it, so run
`scripts/render-social-preview.sh` on a Mac afterwards.

The window's typeface is [Inter](https://rsms.me/inter/) (SIL Open Font License) and its
icons are from [Lucide](https://lucide.dev) (ISC License), both built into the program.
`scripts/linux-fonts.sh` makes `linux/fonts` from pinned releases of the two, cut down to
the letters and the icons the window shows, with each one's licence beside it and in the
font's own name table. To add an icon, add its Lucide name to the end of that script's
list, run it, and give the new code point a name in `linux/src/look.rs`.
