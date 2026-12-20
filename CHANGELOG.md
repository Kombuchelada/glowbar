# Changelog

All notable changes to Glowbar are documented here. The format is based on
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and Glowbar uses
[Semantic Versioning](https://semver.org/spec/v2.0.0.html).

Each release's GitHub notes are taken from its section here, so add a section for the new
version before tagging it (see [docs/RELEASING.md](docs/RELEASING.md)).

## [Unreleased]

### Changed

- Glowbar for Linux is no longer called a preview.

## [1.3.0] - 2026-12-19

### Changed

- The Glowbar window on Linux is laid out like the Mac panel: a tile with an icon for each effect and a line saying what the chosen one does, round color swatches with their names under them, a strip of hues to drag along, and sliders with a mark for each step. Send Again is now the arrow at the top right. Nothing is told apart by hue alone: the chosen effect is the one filled tile, and the chosen color has a ring around it.

### Fixed

- On Linux, a change made in the Glowbar window within a tenth of a second of the one before it, such as the second of two quick steps of a slider, is saved and sent a moment later. It could wait until something else happened in the window, such as the pointer moving.
- On Linux, the Glowbar window says that Glowbar isn't running in the background when the service it started hasn't shown up after three seconds. It could go on saying nothing until something else happened in the window.

## [1.2.0] - 2026-12-19

### Added

- A preview of Glowbar for Linux: the `glowbar` command-line tool, a tray icon with a menu for the effect, color, speed and brightness, and a background service that sends your settings again whenever the monitor reconnects, and the light bar as a light in Home Assistant over MQTT ([docs/LINUX.md](docs/LINUX.md)).
- Linux packages: a .deb, an .rpm, an Arch package and an AppImage with every release, for x86-64 and 64-bit ARM, and apt, dnf and pacman repositories at [kombuchelada.github.io/packages](https://kombuchelada.github.io/packages/) so Glowbar updates with the rest of the system. A package puts Glowbar in the applications menu and installs the udev rule that lets you open the monitor's lighting controller ([docs/LINUX.md](docs/LINUX.md#install)).
- On Linux, a Glowbar window (`glowbar app`, or Glowbar in the applications menu) with the effects, the named colors, a color picker, and speed and brightness sliders. Closing it leaves Glowbar running in the tray; its Quit Glowbar button stops Glowbar altogether. It works the same under X11 and Wayland, needs no graphics driver or desktop toolkit, and uses about 20 MB while open. A left click on the tray icon opens it.

### Fixed

- A Home Assistant command with a number that isn't one, such as a speed of `nan` or a brightness of `1e30`, no longer makes Glowbar quit. Such a speed is ignored, and a number that's only too big is treated as the highest value.

## [1.1.6] - 2026-12-06

### Changed

- New app icon: the light bar and its glow sit above the monitor, where the bar is on the real monitor.

### Fixed

- The app icon had an opaque white square behind its rounded corners in the Dock and Finder; the corners are now transparent.

## [1.1.5] - 2026-12-06

### Added

- Releases are built, signed, notarized and published by a GitHub Actions workflow when a version tag is pushed, which also opens the Homebrew cask update.

### Changed

- Restoring the lighting when the monitor reconnects, the Home Assistant bridge and the MQTT client moved into GlowbarKit, where tests cover reconnects, the settings debounce and the Home Assistant connection. Behaviour and saved settings are unchanged.

## [1.1.4] - 2026-11-20

### Changed

- Glowbar is now signed with a Developer ID and notarized by Apple. It opens like any other downloaded app, with no trip to Privacy & Security or `xattr`.

### Added

- An installer package, `Glowbar-1.1.4.pkg` (added to the release afterwards), that puts Glowbar in Applications, links the `glowbar` CLI into `/usr/local/bin` and starts the app.

## [1.1.3] - 2026-11-03

### Fixed

- The light bar no longer turns itself on while your Mac's display sleeps. The monitor cuts power to its lighting controller at every standby wake (about every 30 seconds), and the controller comes back showing the factory effect. Glowbar now sends your saved settings again every time the controller reconnects, so a bar set to Off goes dark again right away.

## [1.1.2] - 2026-10-25

### Fixed

- When the monitor is connected over USB-C, the menu now shows its name (for example "AORUS FO32U2P") instead of "ITE Device(8595)". Over USB-C the lighting controller can appear before macOS lists the display; Glowbar now updates the name once the display shows up.

## [1.1.1] - 2026-10-23

### Changed

- The menu bar panel now opens as a real macOS menu, so it has the same glass background, rounded corners and animations as the system's own menu bar menus.

### Fixed

- The hex color field no longer takes focus when the menu opens, so typing can't change the color by accident.
- The Home Assistant button closes the menu before opening its settings.

## [1.1.0] - 2026-10-22

### Added

- Home Assistant support over MQTT discovery. You get a light (on/off, effect, color, brightness) and a Speed control, kept in sync with the panel. Click the **house** button in the panel to set up the broker. See [docs/HOME_ASSISTANT.md](docs/HOME_ASSISTANT.md). It's built for laptops: when the Mac sleeps, leaves the network or is unplugged from the monitor, the light shows as *unavailable* in Home Assistant, and Glowbar reconnects quietly in the background.

### Changed

- Lighting changes made while the monitor is unplugged are now applied when it's plugged back in.

## [1.0.0] - 2026-10-22

### Added

- Menu bar app for the LED light bar on AORUS FO-series monitors, talking to the monitor's lighting controller over USB, with all 16 built-in effects and color, speed and brightness controls.
- `glowbar` command-line tool to list the controller, read its firmware version and set effects.

[Unreleased]: https://github.com/Kombuchelada/glowbar/compare/v1.3.0...HEAD
[1.3.0]: https://github.com/Kombuchelada/glowbar/compare/v1.2.0...v1.3.0
[1.2.0]: https://github.com/Kombuchelada/glowbar/compare/v1.1.6...v1.2.0
[1.1.6]: https://github.com/Kombuchelada/glowbar/compare/v1.1.5...v1.1.6
[1.1.5]: https://github.com/Kombuchelada/glowbar/compare/v1.1.4...v1.1.5
[1.1.4]: https://github.com/Kombuchelada/glowbar/compare/v1.1.3...v1.1.4
[1.1.3]: https://github.com/Kombuchelada/glowbar/compare/v1.1.2...v1.1.3
[1.1.2]: https://github.com/Kombuchelada/glowbar/compare/v1.1.1...v1.1.2
[1.1.1]: https://github.com/Kombuchelada/glowbar/compare/v1.1.0...v1.1.1
[1.1.0]: https://github.com/Kombuchelada/glowbar/compare/v1.0.0...v1.1.0
[1.0.0]: https://github.com/Kombuchelada/glowbar/releases/tag/v1.0.0
