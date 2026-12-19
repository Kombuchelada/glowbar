<p align="center">
  <img src="docs/images/icon.png" width="128" height="128" alt="Glowbar app icon">
</p>

<h1 align="center">Glowbar</h1>

<p align="center">
  <a href="https://github.com/Kombuchelada/glowbar/actions/workflows/ci.yml"><img src="https://github.com/Kombuchelada/glowbar/actions/workflows/ci.yml/badge.svg?branch=main" alt="CI status"></a>
  <a href="https://github.com/Kombuchelada/glowbar/releases/latest"><img src="https://img.shields.io/github/v/release/Kombuchelada/glowbar" alt="Latest release"></a>
  <a href="LICENSE"><img src="https://img.shields.io/github/license/Kombuchelada/glowbar" alt="License: MIT"></a>
  <img src="https://img.shields.io/badge/macOS-14%2B-blue" alt="macOS 14 or later">
  <a href="https://github.com/jaywcjlove/awesome-mac#menu-bar-tools"><img src="https://awesome.re/mentioned-badge.svg" alt="Mentioned in Awesome Mac"></a>
</p>

<p align="center">
  <b>Control the RGB lighting on GIGABYTE AORUS monitors from macOS.</b><br>
  A native menu bar app for the monitor's LED light bar: a Mac alternative to the lighting page of GIGABYTE Control Center, which only runs on Windows.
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

- macOS 14 Sonoma or later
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

A Linux version builds from `linux/` with a Rust toolchain: the `glowbar` command-line tool,
a window with the same controls as the Mac panel, a tray icon for KDE Plasma and Cinnamon, a
background service that sends your settings again whenever the monitor reconnects, and the
same Home Assistant light as the Mac app. See [docs/LINUX.md](docs/LINUX.md).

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

Speed is 1–6 and brightness is 1–10.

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

## How it works

The monitor's light bar is driven by an ITE USB HID controller (VID `0x048D`, PID `0x8295`)
that takes 64-byte HID feature reports. Each change is an effect report followed by an
"apply" report, which Glowbar sends with IOKit. [docs/PROTOCOL.md](docs/PROTOCOL.md)
describes the commands and every effect's parameters.

The protocol encoder is a small, dependency-free Swift library (`GlowbarKit`) with tests
that pin every report's bytes. The Linux tool has its own encoder in Rust, and both are
tested against the same list of reports ([docs/protocol-vectors.txt](docs/protocol-vectors.txt)).

Why Glowbar sends your settings again on every reconnect, even when nothing changed:
[The monitor that turned its lights back on every 30 seconds](https://kombuchelada.github.io/glowbar/posts/standby-usb-power-cycle/).

## FAQ

**Does GIGABYTE Control Center work on macOS?**
No. GCC, RGB Fusion and OSD Sidekick are Windows-only. Glowbar covers monitor lighting on Mac.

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
