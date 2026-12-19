# AGENTS.md

Glowbar is a macOS menu bar app and CLI that controls the LED light bar on AORUS FO-series
monitors over USB HID. It's a Swift package for macOS 14+ with no dependencies. `linux/` is a
Rust crate with the Linux version of the CLI, its background service, tray icon
([ADR 0007](docs/adr/0007-linux-tool-in-rust.md)) and window
([ADR 0008](docs/adr/0008-linux-window-drawn-on-the-cpu.md)).

## Checks

Run these before every push. CI (`.github/workflows/ci.yml`) is the full list of checks: when
it gains a job, run that too.

```sh
swift build
swift test
./scripts/lint.sh             # swift format lint --strict; --fix reformats in place
actionlint                    # GitHub Actions workflows (brew install actionlint)
./scripts/build-app.sh && ./scripts/check-app.sh --adhoc build/Glowbar.app
```

`build-app.sh` without `--install` only builds; it never launches the app.

The Swift checks need macOS. The crate in `linux/` builds only on Linux:

```sh
cd linux
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo clippy --all-targets --no-default-features -- -D warnings
cargo clippy --all-targets --no-default-features --features tray -- -D warnings
cargo clippy --all-targets --no-default-features --features home-assistant -- -D warnings
cargo clippy --all-targets --no-default-features --features window -- -D warnings
cargo test
../scripts/linux-packages.sh && ../scripts/linux-packages-check.sh   # needs docker
../scripts/linux-tray-check.sh             # after a change to the tray; needs bwrap, not run by CI
../scripts/linux-home-assistant-check.sh   # after a change to Home Assistant; needs bwrap and docker, not run by CI
../scripts/linux-window-check.sh           # after a change to the window or the tray; builds the release binary; needs bwrap, Xvfb and AT-SPI, not run by CI
../scripts/linux-window-check.sh --wayland # the same with the window on Wayland; needs muffin too
```

## Two encoders, one set of reports

`Sources/GlowbarKit/LightingProtocol.swift` is the reference encoder and
`linux/src/protocol.rs` is its port. Change a report in the Swift encoder first, run
`./scripts/protocol-vectors.sh` to rewrite `docs/protocol-vectors.txt`, then make the Rust
encoder match. Both test suites check every line of that file.

## The monitor belongs to the maintainer

A monitor is usually plugged in while you work, and anything that reaches its lighting
controller can change the light bar.

- Only the maintainer runs Glowbar.app or the `glowbar` CLI against the monitor. The app sends
  the saved settings the moment it finds the controller, and every CLI command except
  `glowbar effects` opens the controller. On Linux, `glowbar list` only reads `/sys`,
  `glowbar home-assistant` only talks to the MQTT broker, and `info`, `set`, `restore`,
  `daemon` and `tray` open the controller. `glowbar app` doesn't open it, but starts
  `glowbar tray` when no service is running, and what it saves a running service sends. To
  run the tray, the daemon or the window, use `scripts/linux-tray-check.sh`,
  `scripts/linux-home-assistant-check.sh` or `scripts/linux-window-check.sh`, which give
  them an empty `/dev` and settings of their own. Installing a package on a machine with
  the monitor is the maintainer's too: `scripts/linux-packages-check.sh` installs them in
  containers, which have no device nodes, and runs only `glowbar effects`.
- Tests and harnesses stay off USB: check report bytes through `ReportBuilder`, and give
  anything that needs a controller a fake one. Nothing a test starts creates a
  `LightingControllerBrowser`, opens an `IOHIDDevice`, or opens a `/dev/hidraw*` node.
- Hardware checks are the maintainer's job. Say in the PR exactly what needs checking on the
  monitor.

## CI's older Swift

The CI runner's Swift is older than a current local toolchain, and it times out type-checking
long `[UInt8]` literals joined with `+`, especially inside `#expect`. Build expected byte
arrays from small typed pieces, like `foHeader` in `ReportBuilderTests.swift`.

## Docs and naming

- `docs/PROTOCOL.md` is the interface spec. Protocol docs, comments and commit messages
  describe the interface: what each report means and how to send it.
- GIGABYTE and AORUS appear only to describe compatibility. Product, module, CLI and bundle
  names stay Glowbar.
- `docs/adr/` records the design decisions. Read the relevant one before changing what it
  covers, and add one for a new decision that's hard to undo.

## Commits and PRs

- Branch from `main`. Changes reach `main` through PRs, and the maintainer merges them.
- Commit subjects are imperative and about the product ("Restore the saved lighting whenever
  the controller reconnects"). The body says what changed and why. End with a
  `Co-Authored-By:` trailer for the agent.
- A PR body says what changed, how it was tested (with evidence), and what couldn't be tested
  without the monitor. It ends with `🤖 Generated with [Claude Code](https://claude.com/claude-code)`.
- A user-visible change adds a line under `## [Unreleased]` in `CHANGELOG.md`; each release's
  notes come from its section there.
- Releasing: follow `docs/RELEASING.md` (version bump, changelog section, then a `v<version>`
  tag). The tag publishes a signed, notarized release and the Linux packages
  ([ADR 0009](docs/adr/0009-linux-packages-and-repositories.md)), so push one only when the
  maintainer asks.
