<p align="center">
  <img src="docs/images/icon.png" width="128" height="128" alt="Glowbar app icon">
</p>

<h1 align="center">Glowbar</h1>

<p align="center">
  <a href="https://github.com/Kombuchelada/glowbar/actions/workflows/ci.yml"><img src="https://github.com/Kombuchelada/glowbar/actions/workflows/ci.yml/badge.svg?branch=main" alt="CI status"></a>
  <a href="https://github.com/Kombuchelada/glowbar/releases/latest"><img src="https://img.shields.io/github/v/release/Kombuchelada/glowbar" alt="Latest release"></a>
  <a href="LICENSE"><img src="https://img.shields.io/github/license/Kombuchelada/glowbar" alt="License: MIT"></a>
  <a href="#macos"><img src="https://img.shields.io/badge/macOS-14%2B-blue" alt="macOS 14 or later"></a>
  <a href="#linux"><img src="https://img.shields.io/badge/Linux-X11%20and%20Wayland-blue" alt="Linux: X11 and Wayland"></a>
  <a href="https://github.com/jaywcjlove/awesome-mac#menu-bar-tools"><img src="https://awesome.re/mentioned-badge.svg" alt="Mentioned in Awesome Mac"></a>
</p>

<p align="center">
  <b>Control the RGB lighting on GIGABYTE AORUS monitors from macOS and Linux.</b><br>
  A native app for the monitor's LED light bar: a menu bar app on the Mac, and a window with a tray icon on Linux.<br>
  An alternative to the lighting page of GIGABYTE Control Center, which only runs on Windows.
</p>

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/images/panel-dark.png">
    <img src="docs/images/panel-light.png" width="300" alt="Glowbar's menu bar panel on macOS, showing 16 lighting effects, color swatches, a hue strip, and speed and brightness sliders">
  </picture>
  &nbsp;&nbsp;&nbsp;
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/images/linux-window-dark.png">
    <img src="docs/images/linux-window-light.png" width="306" alt="The Glowbar window on Linux: a Monitor connected line, a grid of 16 effect tiles each with an icon and Static filled in, a line saying what the effect does, nine round color swatches with their names under them and a ring around Red, a strip of hues, a hex field, speed and brightness sliders, and a Quit Glowbar button">
  </picture>
</p>

<p align="center"><sub>The menu bar panel on macOS, and the window on Linux.</sub></p>

GIGABYTE Control Center (GCC), RGB Fusion and OSD Sidekick run only on Windows, so on a Mac or
a Linux PC there's no way to change or turn off the monitor LED lights on an AORUS FO32U2P or
a similar AORUS FO-series OLED monitor. Glowbar is an RGB Fusion and Control Center
alternative for macOS and Linux that handles the lighting: it talks to the monitor's lighting
controller directly over USB. More at [kombuchelada.github.io/glowbar](https://kombuchelada.github.io/glowbar/).

- **On macOS**: `brew install --cask kombuchelada/tap/glowbar`, or the installer from
  [Releases](../../releases/latest). [All the ways to install it](#macos).
- **On Linux**: `apt`, `dnf` or `pacman` from a signed repository, or an AppImage.
  [The few lines that set it up](#linux).

## Features

- **All 16 lighting effects built into the monitor**: Static, Pulse, Flash, Double Flash,
  Color Cycle, Scanner, Expand, Wave, Star Slide, Meteor, Shaking, Recover, Double Meteor,
  Color Stack, Color Rain and Off
- **Color, speed and brightness** controls that turn on only for effects that use them
- **Stays out of the way**: a menu bar panel on the Mac, with no Dock icon or window; a tray
  icon on Linux, with a window that closes to it. Either can start at login
- **Changes apply instantly**, your last settings are remembered, and they are sent again
  whenever the monitor reconnects (the light bar forgets them when the monitor cuts its power)
- **Command-line tool** (`glowbar`) for scripts, Shortcuts, cron and automation, with the
  same commands on macOS and Linux
- **Home Assistant** support over MQTT: the light bar shows up as a light, and it shows as
  unavailable while the monitor is unplugged or the computer is asleep
- **Native on both**: Swift and SwiftUI on the Mac, universal (Apple silicon and Intel),
  about 1 MB; Rust on Linux, for x86-64 and 64-bit ARM, under X11 and Wayland, drawing its
  own window so it isn't tied to one desktop
- No drivers or kernel extensions, and no network access unless you turn on Home Assistant

## macOS and Linux

The Mac app and the Linux version are two programs that send the monitor the same lighting
commands, each built for its own system.

| | macOS | Linux |
| --- | --- | --- |
| **The controls** | A panel under an icon in the menu bar | A window, and a tray icon with a menu for the effect, color, speed and brightness |
| **In the background** | The menu bar app | The tray icon, or a systemd user service with no icon |
| **At login** | Open at Login, in the panel | An autostart entry for the tray icon, or `systemctl --user enable glowbar` |
| **Command line** | `glowbar` | `glowbar`, with the same commands |
| **Home Assistant** | Set up in the panel | Set up in a settings file |
| **Runs on** | macOS 14 Sonoma or later, Apple silicon and Intel | x86-64 and 64-bit ARM with glibc 2.28 or later, under X11 or Wayland |
| **Install with** | Homebrew, an installer or a zip | apt, dnf or pacman, or an AppImage |
| **Built with** | Swift and SwiftUI, over IOKit | Rust, over the kernel's hidraw interface |

On Linux, closing the window leaves Glowbar running in the tray, and its Quit Glowbar button
stops it altogether. The tray icon shows on KDE Plasma and Cinnamon, and on GNOME with the
AppIndicator extension. Glowbar draws the window itself, without a desktop's toolkit or a
graphics driver, so it isn't tied to one desktop (GNOME, KDE Plasma, Cinnamon, COSMIC) or to
X11 or Wayland. So far it has been tested on Linux Mint with Cinnamon.
[docs/LINUX.md](docs/LINUX.md) is the full guide to the Linux version.

## Supported monitors

| Monitor | Status |
| --- | --- |
| AORUS FO32U2P | ✅ Tested: all 16 effects work |
| AORUS FO32U2 | **Untested.** Its user manual, shared with the FO32U2P, lists the same light bar settings |
| AORUS FO27Q3 | **Untested.** Its user manual, shared with the FO32U2P, lists the same light bar settings |
| Other AORUS FO-series monitors | Probably. Glowbar checks the monitor's firmware and only sends commands if it uses the FO-series command set |
| AORUS monitors with older lighting firmware | ❌ Not yet. They use a different command set; Glowbar detects this and sends nothing |

If you have another AORUS monitor, run `glowbar info` on either system (it only reads from
the monitor) and [open a compatibility report](../../issues/new?template=monitor-report.yml).

## Requirements

- macOS 14 Sonoma or later, or Linux on x86-64 or 64-bit ARM with glibc 2.28 or later:
  Debian 10, Ubuntu 18.10, RHEL 8, and everything since.
  [docs/LINUX.md](docs/LINUX.md#requirements) has the rest for Linux.
- **The monitor's USB upstream cable (USB-C or USB-B) connected to the computer.** The
  lighting controller is a USB device inside the monitor, so a video cable alone isn't
  enough. If you use the monitor's built-in KVM, the active USB upstream port has to be the
  one going to that computer.

## Install

### macOS

With Homebrew:

```sh
brew install --cask kombuchelada/tap/glowbar
```

This installs Glowbar.app and puts the `glowbar` CLI on your PATH.

Or download `Glowbar-<version>.pkg` from [Releases](../../releases) and open it. The installer
puts Glowbar in Applications, links the `glowbar` CLI into `/usr/local/bin`, and starts the app.

Prefer not to use an installer? Download `Glowbar-<version>.zip` instead, unzip it, and move
**Glowbar.app** to Applications.

Releases, including the installer, are signed with a Developer ID and notarized by Apple, so
they open like any other download.

To uninstall, quit Glowbar and move it to the Trash. If you used the installer, also run:

```sh
sudo rm /usr/local/bin/glowbar
sudo pkgutil --forget io.github.kombuchelada.glowbar.pkg
```

### Linux

Add the [package repository](https://kombuchelada.github.io/packages/) once, and Glowbar
installs and updates with the rest of your system.

Debian, Ubuntu and Linux Mint:

```sh
sudo install -d -m 0755 /etc/apt/keyrings
sudo curl -fsSL -o /etc/apt/keyrings/kombuchelada.asc https://kombuchelada.github.io/packages/key.asc
echo "deb [signed-by=/etc/apt/keyrings/kombuchelada.asc] https://kombuchelada.github.io/packages/apt stable main" | sudo tee /etc/apt/sources.list.d/kombuchelada.list
sudo apt update
sudo apt install glowbar
```

Fedora, RHEL, AlmaLinux and Rocky Linux:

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

Then open Glowbar from the applications menu. A package puts it there and lets your user open
the monitor's lighting controller, which Linux otherwise gives to root only. To uninstall,
remove the package: `sudo apt remove glowbar`, `sudo dnf remove glowbar` or
`sudo pacman -R glowbar`.

Each [release](https://github.com/Kombuchelada/glowbar/releases) also has an AppImage that
runs on any distribution, and the single .deb, .rpm and Arch packages, for x86-64 and 64-bit
ARM. [docs/LINUX.md](docs/LINUX.md#install) covers those, and starting at login.

### Build from source

On macOS, with Xcode 16 or later, or just the Xcode Command Line Tools:

```sh
git clone https://github.com/Kombuchelada/glowbar.git
cd glowbar
./scripts/build-app.sh --install   # builds build/Glowbar.app and copies it to ~/Applications
```

On Linux, with a Rust toolchain, 1.95 or later:

```sh
git clone https://github.com/Kombuchelada/glowbar.git
cd glowbar
cargo install --path linux         # puts glowbar in ~/.cargo/bin
```

Built this way on Linux, the udev rule and the applications menu entry are yours to put in
place: [docs/LINUX.md](docs/LINUX.md#build-from-source) has the commands.

## Usage

On the Mac, click the light-strip icon in the menu bar. On Linux, open Glowbar from the
applications menu, or click its tray icon. Pick an effect, then adjust color, speed and
brightness; the monitor updates as you go. The arrow at the top right sends the current
settings again (useful after the monitor was power-cycled or switched KVM inputs).

### Command line

`glowbar` takes the same commands on macOS and Linux. On the Mac, Homebrew and the installer
put it on your PATH; from the zip it's at
`/Applications/Glowbar.app/Contents/Resources/glowbar`. On Linux a package installs it as
`/usr/bin/glowbar`.

```sh
glowbar list                                   # find the lighting controller (no USB traffic)
glowbar info                                   # firmware version and FO-series check (read-only)
glowbar effects                                # list effect names
glowbar set staticColor --color FF4200 --brightness 10
glowbar set rainbowWave --speed 4
glowbar set off
```

Speed is 1–6 and brightness is 1–10. On Linux, `glowbar app` opens the window, `glowbar tray`
starts the tray icon and `glowbar daemon` runs the background service without one:
[docs/LINUX.md](docs/LINUX.md#usage) has them all.

### Home Assistant

Glowbar can add the light bar to [Home Assistant](https://www.home-assistant.io) through MQTT
discovery, so you can control it from dashboards and automations.

1. In Home Assistant, set up the [MQTT integration](https://www.home-assistant.io/integrations/mqtt/)
   if you haven't already (the Mosquitto broker add-on is the easiest way).
2. Tell Glowbar where the broker is:
   - **On the Mac**, click the **house** button in Glowbar's panel, turn on **Connect to Home
     Assistant**, enter the broker's host, port and login, and click **Apply**.
   - **On Linux**, put the broker's host and login in `~/.config/glowbar/home-assistant.conf`:
     [docs/LINUX.md](docs/LINUX.md#home-assistant) shows how.

A **Glowbar on <your computer>** device appears with a light (on/off, effect, color,
brightness) and a Speed control. It's made for laptops: when the computer sleeps, leaves the
network, or is unplugged from the monitor, the light shows as *unavailable* in Home Assistant
instead of failing, and Glowbar reconnects quietly in the background. Changes made while the
monitor is unplugged are applied when you plug it back in. See
[docs/HOME_ASSISTANT.md](docs/HOME_ASSISTANT.md) for topics and details.

## How it works

The monitor's light bar is driven by an ITE USB HID controller (VID `0x048D`, PID `0x8295`)
that takes 64-byte HID feature reports. Each change is an effect report followed by an
"apply" report, which Glowbar sends with IOKit on the Mac and through the kernel's hidraw
interface on Linux. [docs/PROTOCOL.md](docs/PROTOCOL.md)
describes the commands and every effect's parameters.

The protocol encoder is a small, dependency-free Swift library (`GlowbarKit`) with tests
that pin every report's bytes. The Linux version has its own encoder in Rust, and both are
tested against the same list of reports ([docs/protocol-vectors.txt](docs/protocol-vectors.txt)).

Why Glowbar sends your settings again on every reconnect, even when nothing changed:
[The monitor that turned its lights back on every 30 seconds](https://kombuchelada.github.io/glowbar/posts/standby-usb-power-cycle/).

## FAQ

**Does GIGABYTE Control Center work on macOS or Linux?**
No. GCC, RGB Fusion and OSD Sidekick are Windows-only. Glowbar covers the monitor's lighting
on macOS and Linux.

**How do I turn off the LED lights on my monitor from a Mac or from Linux?**
Pick **Off** in Glowbar's panel on the Mac or in its window on Linux, or run `glowbar set
off`. Glowbar remembers it and sends it again whenever the monitor reconnects, so the light
bar stays off.

**Which Linux distributions does Glowbar support?**
There are [apt, dnf and pacman repositories](#linux) for Debian, Ubuntu and Linux Mint, for
Fedora, RHEL, AlmaLinux and Rocky Linux, and for Arch Linux, and an AppImage for everything
else, all for x86-64 and 64-bit ARM. The packages need glibc 2.28 or later: Debian 10, Ubuntu
18.10, RHEL 8, and everything since.

**Does it work on Wayland, GNOME and KDE Plasma?**
It's made to. Glowbar draws its own window and reaches the monitor through the kernel's
hidraw interface, so it doesn't depend on X11 or Wayland or on one desktop's toolkit. The
tray icon shows on KDE Plasma and Cinnamon, and on GNOME with the AppIndicator extension. So
far it has been tested on Linux Mint with Cinnamon, on X11 and as a Wayland window.

**Does OpenRGB support the AORUS FO32U2P's light bar?**
Not as of December 2026. The protocol is
[written down for anyone who wants to add it](https://github.com/Kombuchelada/aorus-monitor-lighting-protocol).
Until then, Glowbar controls the light bar on Linux.

**Can it change brightness, input, or other OSD settings?**
No, only the LED lighting. Picture settings go through a different interface (DDC/CI).

**Does it need admin rights, a driver or Input Monitoring permission?**
No driver on either system. macOS lets apps open vendor-specific USB HID devices like this
one without Input Monitoring or any other permission. On Linux the package adds a udev rule
that lets whoever is logged in open the lighting controller, so installing it is the only
step that needs sudo.

**Is this safe for my monitor?**
It sends only standard lighting commands, and it refuses to send anything if the firmware
isn't the FO-series type it expects. Still, this is an unofficial tool, so use it at your own risk.

**Why do some effects ignore my color?**
Scanner, Expand, Wave, Color Cycle, Recover, Color Stack and Color Rain use colors built into
the monitor's firmware.

## How it's built

Glowbar is built by directing AI coding agents. Each change starts as a spec in a GitHub
issue, with acceptance criteria and testing decisions. Agents implement it in isolated git
worktrees, review each other's work, and open a PR that CI has to pass. The maintainer makes
the product decisions, checks the results on a real monitor, and signs and ships the
releases. [docs/HOW_IT_WAS_BUILT.md](docs/HOW_IT_WAS_BUILT.md) walks through the workflow
with real issues and PRs, and [docs/adr](docs/adr/README.md) records the design decisions.

## Development

The Mac app and CLI are a Swift package. The Linux version is a Rust crate in `linux/`, and
[docs/LINUX.md](docs/LINUX.md#development) lists its checks.

```sh
swift build
swift test
./scripts/coverage.sh   # runs the tests with coverage and prints line coverage per file
```

`scripts/coverage.sh` uses `llvm-cov` from the Xcode toolchain and counts every file in
`Sources/`, including the app and the CLI. CI runs the same script and shows its report in
the job summary.

CI also checks formatting, the workflows and the app bundle. To run the same checks locally
(`brew install actionlint` first):

```sh
./scripts/lint.sh             # swift format lint --strict; --fix reformats in place
actionlint                    # GitHub Actions workflows
./scripts/build-app.sh && ./scripts/check-app.sh --adhoc build/Glowbar.app
```

`scripts/lint.sh` should use the same `swift format` as CI (Xcode 27.2, `swift format
--version` 6.4.4). Another version may format some lines differently.

| Path | What it is |
| --- | --- |
| `Sources/GlowbarKit` | Protocol encoder (`LightingProtocol.swift`), IOKit HID transport (`MonitorLighting.swift`), saved settings with restore, retry and debounce (`LightingSession.swift`), and the Home Assistant MQTT bridge (`HomeAssistantBridge.swift`, `HomeAssistant.swift`, `MQTTClient.swift`, `MQTTConnection.swift`, `MQTTPacket.swift`) |
| `Sources/GlowbarApp` | SwiftUI menu bar app, plus the keychain and sleep/wake glue for the bridge |
| `Sources/glowbar` | CLI |
| `linux/` | The Linux version, a Rust crate: its encoder, hidraw transport, service, tray icon, window and Home Assistant bridge, with its own tests. [docs/LINUX.md](docs/LINUX.md#development) lists its checks |
| `Tests/GlowbarKitTests` | Byte-level tests for every report, MQTT packets and Home Assistant messages; the lighting session, MQTT client and bridge run against fake controllers, connections and a test clock (`Support/`) |

### Releases

Releases are published by the [Release workflow](.github/workflows/release.yml) when a
`v<version>` tag is pushed. It builds the app, signs it with Developer ID Application and
Developer ID Installer certificates, notarizes the zip and the installer package, creates the
GitHub release with its notes from [CHANGELOG.md](CHANGELOG.md), and opens a pull request that
updates the Homebrew cask. It also builds the Linux packages and the AppImage for x86-64 and
64-bit ARM, attaches them to the release, and has the apt, dnf and pacman repositories
publish them. Running it by hand from the Actions tab is a dry run that only builds
and packages. [docs/RELEASING.md](docs/RELEASING.md) has the steps for cutting a release, the
secrets the workflow needs and how to build a release locally.

The installer package (`scripts/make-pkg.sh`) always installs into `/Applications`, for all
users, then links the CLI into `/usr/local/bin` (never replacing an unrelated file there) and
opens Glowbar for the user at the screen (`Resources/pkg/postinstall`).

Contributions are welcome, especially compatibility reports and support for more AORUS monitors.

## Disclaimer

Glowbar is an independent project. It isn't affiliated with, endorsed by or supported by
GIGABYTE Technology Co., Ltd. GIGABYTE, AORUS and GIGABYTE Control Center are trademarks of
their owners and are used here only to describe compatibility.

## Support

- **Questions and ideas:** ask in [Discussions](https://github.com/Kombuchelada/kombuchelada.github.io/discussions), one forum for all my projects.
- **Bugs:** [open an issue](https://github.com/Kombuchelada/glowbar/issues/new/choose).
- **No GitHub account:** [other ways to reach me](https://kombuchelada.github.io/#help).

If Glowbar is useful to you, you can [support my work on Ko-fi](https://ko-fi.com/captain_dan).

## License

[MIT](LICENSE)
