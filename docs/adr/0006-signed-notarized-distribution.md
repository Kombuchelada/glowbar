# Signed, notarized releases through Homebrew, a .pkg and a zip

Releases are signed with a Developer ID and notarized by Apple. They ship three ways: a
Homebrew cask in the project's own tap, an installer package, and a plain zip.

## Context

People who want Glowbar want a menu bar app that opens, not a build. macOS blocks unsigned
downloads, and before 1.1.4 the README walked people through "Open Anyway" and `xattr`. The
CLI should be on the PATH, and the app and CLI should never drift apart in version.

## Decision

- **One bundle.** The `glowbar` CLI ships inside Glowbar.app, so one download gives both at
  the same version.
- **Universal binaries without Xcode.** `scripts/build-app.sh` builds each architecture with
  `--triple` and merges the slices with `lipo`
  ([#7](https://github.com/Kombuchelada/glowbar/pull/7)).
- **Ad-hoc signing by default,** so building from source needs no certificate. With
  `SIGN_IDENTITY` set, the CLI and then the app are signed with the hardened runtime and a
  secure timestamp. `--notarize` notarizes and staples them.
- **Three ways in:**
  - **Homebrew:** `brew install --cask kombuchelada/tap/glowbar`, from
    [Kombuchelada/homebrew-tap](https://github.com/Kombuchelada/homebrew-tap). It installs the
    app and links the CLI.
  - **Installer package** ([#8](https://github.com/Kombuchelada/glowbar/pull/8)): installs
    into `/Applications` for all users, links the CLI into `/usr/local/bin` (only creating or
    replacing a link that points at a Glowbar CLI), and opens Glowbar for the user at the
    screen. It's signed with a Developer ID Installer certificate and notarized too.
  - **Zip,** for people who'd rather drag the app into Applications themselves.

## Alternatives rejected

- **Unsigned or ad-hoc releases.** Every new user had to get past Gatekeeper by hand.
- **The official homebrew/cask repository.** Not yet possible: a self-submitted cask must meet
  its notability bar. The project's tap works today.
- **`swift build --arch arm64 --arch x86_64`.** It needs Xcode's build system, so building
  with just the Command Line Tools failed.
- **A relocatable package.** With `BundleIsRelocatable` on, Installer can update some other
  copy that has the same bundle ID instead of installing into `/Applications`.

## Consequences

- Releases open like any other download, with no warnings.
- Releasing needs the maintainer's Developer ID certificates and notarization credentials, so
  releases are the maintainer's job. [#10](https://github.com/Kombuchelada/glowbar/issues/10)
  is moving them into a tag-triggered workflow that uses those as repository secrets.
- Rebuilds aren't byte-identical, so the cask's `sha256` has to come from the zip actually
  uploaded to the release, not from a local rebuild.
- The hardened runtime doesn't restrict HID access for an app outside the sandbox. Still, no
  test can prove that without a monitor, so [#7](https://github.com/Kombuchelada/glowbar/pull/7)
  asked the maintainer to try the signed build on the real monitor before merging.
