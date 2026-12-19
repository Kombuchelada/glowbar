<p align="center">
  <img src="docs/images/icon.png" width="128" height="128" alt="Glowbar app icon">
</p>

<h1 align="center">Glowbar</h1>

<p align="center">
  <a href="https://github.com/Kombuchelada/glowbar/actions/workflows/ci.yml"><img src="https://github.com/Kombuchelada/glowbar/actions/workflows/ci.yml/badge.svg?branch=main" alt="CI status"></a>
  <a href="https://github.com/Kombuchelada/glowbar/releases/latest"><img src="https://img.shields.io/github/v/release/Kombuchelada/glowbar" alt="Latest release"></a>
  <a href="LICENSE"><img src="https://img.shields.io/github/license/Kombuchelada/glowbar" alt="License: MIT"></a>
  <img src="https://img.shields.io/badge/macOS-14%2B-blue" alt="macOS 14 or later">
  <a href="docs/LINUX.md"><img src="https://img.shields.io/badge/Linux-preview-blue" alt="Linux: preview"></a>
  <a href="https://github.com/jaywcjlove/awesome-mac#menu-bar-tools"><img src="https://awesome.re/mentioned-badge.svg" alt="Mentioned in Awesome Mac"></a>
</p>

<p align="center">
  <b>Control the RGB lighting on GIGABYTE AORUS monitors from macOS.</b><br>
  A native menu bar app for the monitor's LED light bar: a Mac alternative to the lighting page of GIGABYTE Control Center, which only runs on Windows.<br>
  Also on Linux, as a <a href="#linux-preview">preview</a>.
</p>

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/images/panel-dark.png">
    <img src="docs/images/panel-light.png" width="320" alt="Glowbar menu bar panel showing 16 lighting effects, color swatches, a hue strip, and speed and brightness sliders">
  </picture>
</p>

GIGABYTE doesn't make a Mac version of GIGABYTE Control Center (GCC), RGB Fusion or OSD
Sidekick, so on a Mac there's no way to change or turn off the monitor LED lights on an AORUS
FO32U2P or a similar AORUS FO-series OLED monitor. Glowbar is an RGB Fusion and Control Center
alternative for Mac that handles the lighting: it talks to the monitor's lighting controller
directly over USB. More at [kombuchelada.github.io/glowbar](https://kombuchelada.github.io/glowbar/).

There's a [Linux version](#linux-preview) too, in preview: a window, a tray icon and the same
command-line tool, as packages for apt, dnf and pacman, and an AppImage.

## Features

- **All 16 lighting effects built into the monitor**: Static, Pulse, Flash, Double Flash,
  Color Cycle, Scanner, Expand, Wave, Star Slide, Meteor, Shaking, Recover, Double Meteor,
  Color Stack, Color Rain and Off
- **Color, speed and brightness** controls that turn on only for effects that use them
- **Lives in the menu bar**: no Dock icon or window, optional Open at Login
- **Changes apply instantly**, your last settings are remembered, and they are sent again
  whenever the monitor reconnects (the light bar forgets them when the monitor cuts its power)
- **Command-line tool** (`glowbar`) for scripts, Shortcuts and automation
- **Home Assistant** support over MQTT: the light bar shows up as a light, and it goes
  unavailable on its own when you unplug your laptop or close the lid
- Native Swift and SwiftUI, universal (Apple silicon and Intel), about 1 MB, no drivers or
  kernel extensions, no network access unless you turn on Home Assistant
- **Linux too, in preview**: a window, a tray icon, the same `glowbar` commands and Home
  Assistant, [installed with apt, dnf or pacman, or as an AppImage](#linux-preview)

## Supported monitors

| Monitor | Status |
| --- | --- |
| AORUS FO32U2P | ✅ Tested: all 16 effects work |
| AORUS FO32U2 | **Untested.** Its user manual, shared with the FO32U2P, lists the same light bar settings |
| AORUS FO27Q3 | **Untested.** Its user manual, shared with the FO32U2P, lists the same light bar settings |
| Other AORUS FO-series monitors | Probably. Glowbar checks the monitor's firmware and only sends commands if it uses the FO-series command set |
| AORUS monitors with older lighting firmware | ❌ Not yet. They use a different command set; Glowbar detects this and sends nothing |

If you have another AORUS monitor, run `glowbar info` (it only reads from the monitor) and
[open a compatibility report](../../issues/new?template=monitor-report.yml).

## Requirements

- macOS 14 Sonoma or later. (For Linux, see [Linux (preview)](#linux-preview).)
- **The monitor's USB upstream cable (USB-C or USB-B) connected to the Mac.** The lighting
  controller is a USB device inside the monitor, so a video cable alone isn't enough. If you
  use the monitor's built-in KVM, the active USB upstream port has to be the one going to the Mac.

## Install

### Homebrew

```sh
brew install --cask kombuchelada/tap/glowbar
```

This installs Glowbar.app and puts the `glowbar` CLI on your PATH.

### Download

Download `Glowbar-<version>.pkg` from [Releases](../../releases) and open it. The installer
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

### Build from source

Requires Xcode 16 or later, or just the Xcode Command Line Tools.

```sh
git clone https://github.com/Kombuchelada/glowbar.git
cd glowbar
./scripts/build-app.sh --install   # builds build/Glowbar.app and copies it to ~/Applications
```

### Linux (preview)

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/images/linux-window-dark.png">
    <img src="docs/images/linux-window-light.png" width="376" alt="The Glowbar window on Linux: a Monitor connected line, a grid of 16 effect tiles each with an icon and Static filled in, a line saying what the effect does, nine round color swatches with their names under them and a ring around Red, a strip of hues, a hex field, speed and brightness sliders, and a Quit Glowbar button">
  </picture>
</p>

Glowbar also runs on Linux. It's a preview: a separate program in `linux/`, written in Rust,
that sends the monitor the same lighting commands as the Mac app.

- **A window** with the Mac panel's controls, laid out the way that panel is. Closing it leaves Glowbar running in the tray;
  its Quit Glowbar button stops it altogether.
- **A tray icon** with a menu for the effect, color, speed and brightness, on KDE Plasma and
  Cinnamon, and on GNOME with the AppIndicator extension.
- **The same `glowbar` commands** as the Mac command-line tool.
- **A background service** that sends your settings again whenever the monitor reconnects.
- **The same Home Assistant light** as the Mac app, over MQTT.

It doesn't use a desktop's toolkit or a graphics driver, so it isn't tied to one desktop
(GNOME, KDE Plasma, Cinnamon, COSMIC) or to X11 or Wayland. So far it has been tested on
Linux Mint with Cinnamon.

Install it from the [package repository](https://kombuchelada.github.io/packages/), and it
updates with the rest of your system. On Debian, Ubuntu and Linux Mint:

```sh
sudo install -d -m 0755 /etc/apt/keyrings
sudo curl -fsSL -o /etc/apt/keyrings/kombuchelada.asc https://kombuchelada.github.io/packages/key.asc
echo "deb [signed-by=/etc/apt/keyrings/kombuchelada.asc] https://kombuchelada.github.io/packages/apt stable main" | sudo tee /etc/apt/sources.list.d/kombuchelada.list
sudo apt update
sudo apt install glowbar
```

Then open Glowbar from the applications menu. [docs/LINUX.md](docs/LINUX.md#install) has the
same for Fedora and the RHEL family (dnf) and for Arch (pacman), the AppImage and the single
packages attached to each [release](https://github.com/Kombuchelada/glowbar/releases), for
x86-64 and 64-bit ARM, and building from source. It also covers starting at login and Home
Assistant.

## Usage

Click the light-strip icon in the menu bar. Pick an effect, then adjust color, speed and
brightness; the monitor updates as you go. **↻** sends the current settings again (useful
after the monitor was power-cycled or switched KVM inputs).

### Command line

The app bundle includes a small CLI. Homebrew installs put it on your PATH as `glowbar`;
otherwise it's at `/Applications/Glowbar.app/Contents/Resources/glowbar`.

```sh
cli=glowbar
$cli list                                   # find the lighting controller (no USB traffic)
$cli info                                   # firmware version and FO-series check (read-only)
$cli effects                                # list effect names
$cli set staticColor --color FF4200 --brightness 10
$cli set rainbowWave --speed 4
$cli set off
```

Speed is 1–6 and brightness is 1–10. The Linux version takes the same commands.

### Home Assistant

Glowbar can add the light bar to [Home Assistant](https://www.home-assistant.io) through MQTT
discovery, so you can control it from dashboards and automations.

1. In Home Assistant, set up the [MQTT integration](https://www.home-assistant.io/integrations/mqtt/)
   if you haven't already (the Mosquitto broker add-on is the easiest way).
2. In Glowbar's panel, click the **house** button, turn on **Connect to Home Assistant**, enter
   the broker's host, port and login, and click **Apply**.

A **Glowbar on <your Mac>** device appears with a light (on/off, effect, color, brightness) and a
Speed control. It's made for laptops: when the Mac sleeps, leaves the network, or is unplugged
from the monitor, the light shows as *unavailable* in Home Assistant instead of failing, and
Glowbar reconnects quietly in the background. Changes made while the monitor is unplugged are
applied when you plug it back in. See [docs/HOME_ASSISTANT.md](docs/HOME_ASSISTANT.md) for
topics and details.

On Linux the broker goes in a settings file instead of a panel:
[docs/LINUX.md](docs/LINUX.md#home-assistant) shows how.

## How it works

The monitor's light bar is driven by an ITE USB HID controller (VID `0x048D`, PID `0x8295`)
that takes 64-byte HID feature reports. Each change is an effect report followed by an
"apply" report, which Glowbar sends with IOKit on the Mac and through the kernel's hidraw
interface on Linux. [docs/PROTOCOL.md](docs/PROTOCOL.md)
describes the commands and every effect's parameters.

The protocol encoder is a small, dependency-free Swift library (`GlowbarKit`) with tests
that pin every report's bytes. The Linux tool has its own encoder in Rust, and both are
tested against the same list of reports ([docs/protocol-vectors.txt](docs/protocol-vectors.txt)).

Why Glowbar sends your settings again on every reconnect, even when nothing changed:
[The monitor that turned its lights back on every 30 seconds](https://kombuchelada.github.io/glowbar/posts/standby-usb-power-cycle/).

## FAQ

**Does GIGABYTE Control Center work on macOS?**
No. GCC, RGB Fusion and OSD Sidekick are Windows-only. Glowbar covers monitor lighting on Mac.

**Does Glowbar work on Linux?**
Yes, as a [preview](#linux-preview), with packages for apt, dnf and pacman and an AppImage. It
has a window, a tray icon, the `glowbar` command-line tool, a background service and Home
Assistant support, and runs under X11 and Wayland.

**Can it change brightness, input, or other OSD settings?**
No, only the LED lighting. Picture settings go through a different interface (DDC/CI).

**Does it need admin rights, a driver or Input Monitoring permission?**
No. macOS lets apps open vendor-specific USB HID devices like this one without extra permissions.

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
updates the Homebrew cask. Running it by hand from the Actions tab is a dry run that only builds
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
