# Releasing

Pushing a `v<version>` tag runs the [Release workflow](../.github/workflows/release.yml). It:

1. Fails right away, naming each one, if any [secret](#secrets) is missing
   (`scripts/check-release-secrets.sh`).
2. Checks that the tag is `v` + `CFBundleShortVersionString` from `Resources/Info.plist`, and
   that `CHANGELOG.md` has a section for that version. The Linux build fails if
   `linux/Cargo.toml` has a different version.
3. Imports the Developer ID Application and Developer ID Installer certificates into a
   temporary keychain, which the last step deletes even when an earlier one fails.
4. Runs `scripts/build-app.sh --notarize --pkg`: a universal build, signed with the hardened
   runtime, with the app and the installer package both notarized (with an App Store Connect
   API key) and stapled.
5. Creates the GitHub release, titled "Glowbar <version>", with the zip and the pkg attached.
   The notes are the version's `CHANGELOG.md` section, install steps and both files' SHA-256s
   (`scripts/release-notes.sh`).
6. Downloads the zip back from the release, checks its SHA-256, and opens a pull request on
   [Kombuchelada/homebrew-tap](https://github.com/Kombuchelada/homebrew-tap) that sets
   `version` and `sha256` in `Casks/glowbar.rb`. Rebuilds aren't byte-identical, so the cask's
   checksum always comes from the uploaded file.
7. Meanwhile, on x86-64 and 64-bit ARM runners, builds the Linux packages
   (`scripts/linux-packages.sh`: a .deb, an .rpm, an Arch package and an AppImage with its
   `.zsync` file) and installs each one in clean containers (`scripts/linux-packages-check.sh`).
8. Once the release exists, attaches the Linux packages to it and starts the Publish workflow
   of [Kombuchelada/packages](https://github.com/Kombuchelada/packages), which rebuilds the
   apt, dnf and pacman repositories from the releases, checks them, signs them and publishes
   them at <https://kombuchelada.github.io/packages/>. The signing key is that repository's
   secret, not this one's ([ADR 0009](adr/0009-linux-packages-and-repositories.md)).

## Cutting a release

1. In `Resources/Info.plist`, set `CFBundleShortVersionString` to the new version and increase
   `CFBundleVersion` by one. Set the same version in `linux/Cargo.toml`, and in `linux/` run
   `cargo update --workspace --offline` so `Cargo.lock` has it too. The Linux window shows
   the version, so on Linux run `scripts/linux-window-pictures.sh` to draw its pictures in
   `docs/images` again, and then on the Mac run `scripts/render-social-preview.sh`, whose
   picture has the dark one in it.
2. In `CHANGELOG.md`, rename `## [Unreleased]` to `## [<version>] - <date>` (date in
   `YYYY-MM-DD`), start a new empty `## [Unreleased]` above it, and update the compare links at
   the bottom. Write each entry on one line: GitHub shows every newline in release notes as a
   line break.
3. Optionally, do a dry run: **Actions > Release > Run workflow** (or
   `gh workflow run release.yml --ref <branch>`). It builds and packages with an ad-hoc
   signature and needs no secrets. The run summary shows the release notes it would publish.
   It also builds and checks the Linux packages for both architectures, and keeps them as
   the run's artifacts. Nothing is published.
4. Merge to `main`, then tag that commit and push the tag:

   ```sh
   git tag v1.2.0
   git push origin v1.2.0
   ```

5. When the workflow finishes, review and merge the pull request it opened on the tap, and
   check that the [packages repository's run](https://github.com/Kombuchelada/packages/actions/workflows/publish.yml)
   it started has finished: its front page then lists the new version.

If the workflow fails before the "Publish the GitHub release" step, nothing has been published:
fix the problem, then move the tag (`git push --delete origin v1.2.0`, `git tag -f v1.2.0`,
`git push origin v1.2.0`). If only the Homebrew job failed, use **Re-run failed jobs**: the
release is already up and isn't touched again. The re-run rebuilds the tap's `glowbar-<version>`
branch from its `main` and reuses the pull request if one is open.

The Linux jobs don't hold up the Mac release, and a failure in them leaves it published. Use
**Re-run failed jobs** for them too: attaching the packages replaces any that are already
there. If only the last step failed (the token has expired, say), the packages are on the
release and `gh workflow run publish.yml --repo Kombuchelada/packages` publishes them.

## Secrets

Set these as repository secrets (**Settings > Secrets and variables > Actions**).
`scripts/setup-release-secrets.sh` walks you through each one and stores it with
`gh secret set`; rerun it to renew one and press Return to skip the others.

| Secret | What it is |
| --- | --- |
| `DEVELOPER_ID_APPLICATION_P12` | The Developer ID Application certificate and its private key, as a base64-encoded .p12 |
| `DEVELOPER_ID_APPLICATION_PASSWORD` | That .p12's export password |
| `DEVELOPER_ID_INSTALLER_P12` | The Developer ID Installer certificate and its private key, as a base64-encoded .p12 |
| `DEVELOPER_ID_INSTALLER_PASSWORD` | That .p12's export password |
| `NOTARY_KEY_P8` | The contents of an App Store Connect API key file, `AuthKey_<key ID>.p8` |
| `NOTARY_KEY_ID` | That key's Key ID |
| `NOTARY_ISSUER` | The Issuer ID of the App Store Connect team |
| `HOMEBREW_TAP_TOKEN` | A fine-grained GitHub token that can push branches and open pull requests on the tap |
| `PACKAGES_REPO_TOKEN` | A fine-grained GitHub token that can start workflows on Kombuchelada/packages |

The workflow uses its own `GITHUB_TOKEN` to create the release; that needs no setup.

### Developer ID certificates

Both certificates come from
[Certificates, Identifiers & Profiles](https://developer.apple.com/account/resources/certificates/list).
If they're already in your login keychain, as they are when you've built releases locally:

1. In Keychain Access, open the login keychain's **My Certificates**.
2. Find "Developer ID Application: <your name> (<team ID>)" and expand it to check that its
   private key is there. Right-click the certificate, choose **Export**, and save it as a
   `.p12` with a new password.
3. Store it: `base64 -i DeveloperIDApplication.p12 | gh secret set DEVELOPER_ID_APPLICATION_P12`,
   then `gh secret set DEVELOPER_ID_APPLICATION_PASSWORD` and type the password.
4. Repeat for "Developer ID Installer: …" with the `DEVELOPER_ID_INSTALLER_*` secrets.
5. Delete the `.p12` files.

Developer ID certificates last five years. When you renew one, export and store it again.

### App Store Connect API key

1. In [App Store Connect](https://appstoreconnect.apple.com/access/integrations/api), open
   **Users and Access > Integrations > App Store Connect API > Team Keys**. (The first time,
   the Account Holder has to request API access.)
2. Generate a key with the **Developer** role. Download `AuthKey_<key ID>.p8`; Apple lets you
   download it only once.
3. Store it: `gh secret set NOTARY_KEY_P8 < AuthKey_<key ID>.p8`, then `NOTARY_KEY_ID` (shown in
   the key's row) and `NOTARY_ISSUER` (the Issuer ID above the list of keys).

The key doesn't expire, but you can revoke it there at any time. `build-app.sh` and
`make-pkg.sh` take the same key locally, through `NOTARY_KEY` (the path to the `.p8` file),
`NOTARY_KEY_ID` and `NOTARY_ISSUER`, as an alternative to `NOTARY_PROFILE`.

### Homebrew tap token

1. Create a [fine-grained personal access token](https://github.com/settings/personal-access-tokens/new).
2. **Repository access**: Only select repositories, `Kombuchelada/homebrew-tap`.
3. **Permissions**: Contents (read and write) and Pull requests (read and write).
4. Store it: `gh secret set HOMEBREW_TAP_TOKEN` and paste the token.

When the token expires, the Homebrew job fails; create a new one, store it, and re-run that
job.

### Packages repository token

1. Create a [fine-grained personal access token](https://github.com/settings/personal-access-tokens/new).
2. **Repository access**: Only select repositories, `Kombuchelada/packages`.
3. **Permissions**: Actions (read and write).
4. Store it: `gh secret set PACKAGES_REPO_TOKEN` and paste the token.

It can start that repository's workflows and nothing else. The key that signs the packages
isn't here: it's the `SIGNING_KEY` secret of Kombuchelada/packages, whose README says how to
set it again from the backup.

## Building a release locally

The scripts work the same way on a Mac with the certificates in the login keychain, which is
how releases were made before the workflow:

```sh
SIGN_IDENTITY="Developer ID Application: Your Name (TEAMID)" \
INSTALLER_IDENTITY="Developer ID Installer: Your Name (TEAMID)" \
NOTARY_PROFILE=<profile> ./scripts/build-app.sh --notarize --pkg
```

`NOTARY_PROFILE` names credentials saved with `xcrun notarytool store-credentials`. The output
is `build/Glowbar-<version>.zip` and `build/Glowbar-<version>.pkg`, with the values for the cask.

On a Linux machine with Docker, `./scripts/linux-packages.sh` builds that machine's packages
into `build/linux-packages`, and `./scripts/linux-packages-check.sh` installs each one in
clean containers. In a checkout of Kombuchelada/packages,
`./scripts/check.sh <glowbar>/build/linux-packages` then serves them from test repositories
and installs from those.
