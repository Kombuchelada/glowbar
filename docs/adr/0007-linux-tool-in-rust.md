# The Linux tool is its own Rust implementation, held to the Swift one by shared report vectors

Glowbar for Linux is a Rust crate in `linux/`, with its own report encoder and its own USB
transport. One file of expected reports, checked by both test suites, keeps its bytes the
same as the Mac app's.

## Context

The Swift package is built on Apple's frameworks: IOKit for USB, SwiftUI and AppKit for the
panel, Network for MQTT ([0001](0001-no-dependencies.md)). None of them exist on Linux. What
carries over is the interface ([PROTOCOL.md](../PROTOCOL.md)) and the encoder, about 350
lines of pure code ([0002](0002-pure-encoder-thin-transport.md)).

On Linux the controller shows up as a hidraw device node, owned by root. The desktop side
(tray icons, D-Bus, background services) differs from the Mac's in every part, and differs
again between desktops and between X11 and Wayland.

## Decision

- **A Rust crate in this repository,** `linux/`, building one `glowbar` binary: the
  command-line tool, `glowbar daemon`, the background service, and `glowbar tray`, the same
  service with a tray icon. Either one also publishes the light bar to Home Assistant.
  `glowbar app`, the window, came later: [0008](0008-linux-window-drawn-on-the-cpu.md).
- **The same layers as [0002](0002-pure-encoder-thin-transport.md):** `protocol.rs` is the
  pure encoder, `controller.rs` runs a session over a `FeatureReports` trait (the firmware
  check of [0003](0003-firmware-check-first.md) lives here), and `hidraw.rs` is the transport.
  Tests give the session a fake transport.
- **The Swift encoder is the reference,** because it's the one checked on a real monitor.
  `scripts/protocol-vectors.sh` writes `docs/protocol-vectors.txt` from it: every effect at
  every speed, the brightness table and the control reports. `ProtocolVectorsTests.swift`
  and `linux/tests/protocol_vectors.rs` both check every line.
- **hidraw directly:** the transport finds the controller in `/sys/class/hidraw` (vendor ID,
  product ID, and the usage page and report ID in the report descriptor) and sends reports
  with the two feature-report ioctls. A udev rule with the `uaccess` tag gives the device
  node to the logged-in user.
- **The service restores on every connect,** as
  [0004](0004-restore-on-every-connect.md) decided for the Mac: `restore.rs` holds the same
  rule (send on every appearance, up to 4 retries 250 ms apart) as pure code with the time
  passed in. `watch.rs` learns of appearances from inotify on `/dev`.
- **A node the user can't open yet is tried for 10 seconds.** A new node belongs to root
  until udev hands it over, and on a real machine that took 2.5 seconds after the monitor's
  hub reconnected. Opening a node sends nothing to the controller, so these tries don't count
  against the 4 retries, and a change to the node's permissions brings one at once.
- **The settings file is what the pieces share.** `glowbar set` saves the settings to
  `~/.config/glowbar/settings.conf` and sends them itself. The service sends the file's
  settings each time the controller appears and each time the file changes, so nothing has
  to talk to the service: saving is asking.
- **The tray icon is a StatusNotifierItem with a menu,** the tray interface that KDE Plasma
  and Cinnamon both show, under X11 and Wayland. There's no popover panel like the Mac's:
  Wayland doesn't let an application put a window next to its tray icon. A menu choice only
  saves the settings (`menu.rs` says what the menu holds and what a choice changes), and the
  service in the same process sends them, so a slow controller can't freeze the menu.
- **One service at a time,** held by a lock file in `$XDG_RUNTIME_DIR`: the tray icon or
  `glowbar daemon`, not both. The file holds the service's process ID and its latest
  problem, for the window to find.
- **Home Assistant sees the same device as from a Mac.** `home_assistant.rs` is a port of
  `HomeAssistant.swift`: the same topics, discovery payloads, state and command handling,
  and the two availability topics of [0005](0005-laptop-first-availability.md). The service
  holds the broker connection on a thread of its own (`bridge.rs`). A command from Home
  Assistant is only saved to the settings file, like a tray menu choice; the service loop
  sends it. The effect to return to when the light is turned back on is a line in the
  settings file, so it's right whoever turned the light off.
- **The broker is named in a file,** `~/.config/glowbar/home-assistant.conf`, with the
  password in it and the file readable by its owner only. The window has the lighting
  settings and no place for this, and a keyring isn't there for a service that starts
  without a desktop. The service
  watches the file, and `glowbar home-assistant` tries the connection once and reports.
- **The device ID is a file in the same directory,** made up on first use. Home Assistant
  knows the light by it, and a home directory outlives a reinstalled system where
  `/etc/machine-id` doesn't.
- **Crates are allowed, each one named here.** `libc`, for the ioctls, inotify and the lock.
  `ksni`, for the tray icon; it brings `zbus` and an async runtime, about 90 crates in all,
  so it sits behind the `tray` feature. `rumqttc`, the MQTT client, and `serde_json`, for
  the payloads; with `tokio` and `rustls` they are about 45 crates, behind the
  `home-assistant` feature. The window's crates are in
  [0008](0008-linux-window-drawn-on-the-cpu.md), behind the `window` feature. All three
  features are on by default, and a build without them depends on `libc` alone. [0001](0001-no-dependencies.md) still governs the Swift package.

## Alternatives rejected

- **Building the Swift package on Linux.** Only the encoder would compile. The transport, the
  MQTT client and the whole panel would need Linux versions anyway, in a language with little
  support for the Linux desktop.
- **One Rust core linked into the Mac app too.** It would put a second toolchain and a
  foreign-function boundary into a small signed, notarized app
  ([0006](0006-signed-notarized-distribution.md)) to share 350 lines that tests can hold
  equal instead.
- **The hidapi C library.** It wraps the same two ioctls and adds a C dependency to build and
  package.
- **libudev, or a udev rule that runs `glowbar restore`.** The library is one more thing to
  link for what inotify on `/dev` already tells; a command run by udev runs as root, outside
  the user's session and away from their settings.
- **A separate repository.** The interface spec and the vectors would then live apart from
  one of the two implementations they bind.

- **Porting the Mac app's own MQTT client.** It's about 500 lines and has no TLS, which on
  the Mac comes free with Network.framework. On Linux TLS means a TLS library either way,
  and `rumqttc` brings one together with the keep-alive and reconnection that would
  otherwise be ported and maintained twice.
- **Telling Home Assistant before the computer sleeps,** as the Mac app does. It needs a
  logind sleep inhibitor over D-Bus, which a build without the tray doesn't have. The
  broker's will covers it, later: see the consequences.

## Consequences

- A change to a report is made three times, in order: the Swift encoder, the vectors file
  (by the script), the Rust encoder. Until all three agree, one of the test suites fails.
- A check on a real monitor is needed on each platform; the vectors prove the bytes are the
  same, not that hidraw delivers them.
- The settings reach the controller only after udev has handed over its node, so the
  factory effect can show for longer than on the Mac. Only a service running as root could
  open the node sooner.
- CI builds, lints and tests the crate on Linux alongside the Swift jobs.
- With the service running, `glowbar set` reaches the controller twice: once from the
  command and once from the service seeing the file change. The second send repeats the
  first.
- When the computer sleeps or drops off the network, Home Assistant shows the light as
  unavailable only once the broker has heard nothing for one and a half keep-alive periods,
  45 seconds. On the Mac that happens as the lid closes.
- The connection to the broker is checked against a real broker by
  `scripts/linux-home-assistant-check.sh`, which needs Docker and isn't run by CI. CI's
  tests cover the messages and the files, not the connection.
- The crate has its own version and isn't part of the Mac release
  ([RELEASING.md](../RELEASING.md)) yet.
