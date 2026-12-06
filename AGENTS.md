# AGENTS.md

Glowbar is a macOS menu bar app and CLI that controls the LED light bar on AORUS FO-series
monitors over USB HID. It's a Swift package for macOS 14+ with no dependencies.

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

## The monitor belongs to the maintainer

A monitor is usually plugged in while you work, and anything that reaches its lighting
controller can change the light bar.

- Only the maintainer runs Glowbar.app or the `glowbar` CLI against the monitor. The app sends
  the saved settings the moment it finds the controller, and every CLI command except
  `glowbar effects` opens the controller.
- Tests and harnesses stay off USB: check report bytes through `ReportBuilder`, and give
  anything that needs a controller a fake one. Nothing a test starts creates a
  `LightingControllerBrowser` or opens an `IOHIDDevice`.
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
  tag). The tag publishes a signed, notarized release, so push one only when the maintainer
  asks.
