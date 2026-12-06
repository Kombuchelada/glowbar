# AGENTS.md

Glowbar is a macOS menu bar app and CLI that controls the LED light bar on AORUS FO-series
monitors over USB HID. It's a Swift package for macOS 14+ with no dependencies.

## Checks

Run these before every push. CI (`.github/workflows/ci.yml`) is the full list of checks: when
it gains a job, run that too.

```sh
swift build
swift test
```

To check packaging, `./scripts/build-app.sh` builds a universal, ad-hoc signed
`build/Glowbar.app`. It doesn't launch anything. Leave off `--install`, which copies a second
Glowbar into `~/Applications` beside the maintainer's own.

## The monitor is off limits

A monitor is usually plugged in while you work, and anything that reaches its lighting
controller changes the light bar.

- Leave Glowbar.app closed and `glowbar set` unrun: the app sends the saved settings the
  moment it finds the controller. `glowbar effects`, `glowbar list` and `glowbar info` only
  read.
- Tests and harnesses drive a fake controller. Nothing they start creates a
  `LightingControllerBrowser` or opens an `IOHIDDevice`. Check report bytes through
  `ReportBuilder`.
- Checking a change on the hardware is the maintainer's job. Say in the PR exactly what needs
  checking.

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
- The version lives in `Resources/Info.plist` (`CFBundleShortVersionString` and
  `CFBundleVersion`). Releases need the maintainer's signing certificates: the steps are in
  the README's Releases section.
