# Linux packages from one binary, served from a shared, signed repository

Every release carries Glowbar for Linux as a .deb, an .rpm, an Arch package and an AppImage,
for x86-64 and 64-bit ARM. The first three are also served from apt, dnf and pacman
repositories in [Kombuchelada/packages](https://github.com/Kombuchelada/packages), signed
with one key, so an installed Glowbar updates with the rest of the system.

## Context

The Linux version ([0007](0007-linux-tool-in-rust.md)) could only be built from source, with
a Rust toolchain newer than most distributions ship, and then needed a udev rule, a desktop
entry and an icon copied into place by hand. People expect to install a package and get
updates.

Linux has no one package format. Between them apt, dnf and pacman cover Debian, Ubuntu,
Mint, Fedora, the RHEL family and Arch; an AppImage covers the rest without installing
anything. Updates come from a repository the package manager trusts through a signing key,
and whoever holds that key can install software as root on every machine that trusts it.

## Decision

- **One binary in all four.** `scripts/linux-packages.sh` builds it in Docker on AlmaLinux 8,
  whose glibc is 2.28, from 2018. Glowbar links nothing but the C library (it loads the
  Wayland and X11 libraries when the window opens), so that binary runs on every later
  distribution. The packages name those libraries as recommended, not required: the
  command-line tool and the service run without them.
- **nfpm writes the .deb, the .rpm and the Arch package** from one file,
  `linux/packaging/nfpm.yaml`. appimagetool writes the AppImage, with update information
  that points at the newest GitHub release. Both tools and the AppImage runtime are pinned
  to a release and checked against its SHA-256.
- **A package installs, and starts nothing.** It puts the binary on the PATH, Glowbar in the
  applications menu, the udev rule in `/usr/lib/udev/rules.d` (and has udev apply it), and
  the systemd user unit and the autostart entry where the user can turn them on. The
  desktop entries and the unit are the ones in `linux/`, with the path to the binary
  changed when the package is built.
- **One version, one tag.** `linux/Cargo.toml` carries the same version as
  `Resources/Info.plist`; the build fails if they differ. A `v<version>` tag releases the
  Mac app and the Linux packages together.
- **The repositories live in a repository shared by all of Kombuchelada's Linux software**,
  served from GitHub Pages at `kombuchelada.github.io/packages`. It stores no packages: its
  workflow downloads them from the three newest releases of each project, builds the three
  repositories from scratch, and publishes them. Glowbar's release workflow attaches the
  packages to the release and then starts that workflow.
- **One signing key, kept in one place.** A dedicated RSA 4096 key with no expiry signs
  every rpm, every Arch package and all three indexes. Its private half is a secret of the
  packages repository only (and in the maintainer's password manager); Glowbar's own
  workflow never sees it. The files on the release page are unsigned.
- **Nothing is published unchecked.** `scripts/linux-packages-check.sh` installs each package
  in a clean container of Debian, Ubuntu, AlmaLinux 8, Fedora and Arch. The packages
  repository's own check serves them under a throwaway key and, in the same five, adds the
  repository the way its front page says, installs from it, upgrades, and confirms that a
  version signed with another key isn't installed.

## Alternatives rejected

- **A static binary (musl).** The window loads the system's Wayland and X11 libraries at run
  time, which a static binary can't do.
- **Building on the CI runner's own distribution.** Its glibc is newer than RHEL 9's, so the
  binary wouldn't start there.
- **cargo-deb, cargo-generate-rpm and a PKGBUILD.** Three descriptions of the same package to
  keep in step, and makepkg needs an Arch system.
- **A repository per project, or in Glowbar's own Pages site.** Every project would need its
  own copy of the key and its own line in the user's sources.
- **Committing the packages to the repository's branch.** Its history would grow by every
  package ever published. Rebuilding from the releases keeps it to scripts.
- **Signing in Glowbar's release workflow.** The key would then be a secret of every project
  that publishes packages, not of one.
- **Flatpak and Snap.** Each needs a sandbox opened up for raw HID access and a store
  submission of its own. The AUR and the distributions' own archives would be good homes
  later, and need the maintainer's accounts.
- **A system-wide autostart entry.** Installing a package shouldn't decide that a tray icon
  appears at every login for every user.

## Consequences

- The address `https://kombuchelada.github.io/packages` and the key's fingerprint are in
  users' system configuration. Moving the repositories or replacing the key means every
  user has to change theirs by hand, so both are meant to stay.
- A key with no expiry never locks users out, and can only be withdrawn by publishing a new
  one. Its revocation certificate is kept with the backup.
- Releasing needs one more secret, `PACKAGES_REPO_TOKEN`, to start the packages repository's
  workflow. Without it the packages are still attached to the release, and running that
  workflow by hand publishes them.
- The repositories keep three versions of each project. An older one is still on its release
  page.
- GitHub Pages caches for ten minutes, so for that long after a publish a package manager
  can see a new index next to an old one and report a mismatch. Trying again clears it.
- A package can't restart a Glowbar that's running in someone's session. After an update the
  old one runs until it's quit or the user logs in again.
- The packaged binary is built with the toolchain CI lints and tests with
  (`RUST_TOOLCHAIN` in `ci.yml`), and what the checks install is that binary: the sandboxed
  window and tray checks pass on it too.
- The 64-bit ARM packages are built and installed in containers on GitHub's ARM runners.
  Nobody has run them next to a monitor.
- The AppImage can't install the udev rule. It carries the rule, and `docs/LINUX.md` has the
  commands to put it in place.
