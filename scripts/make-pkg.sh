#!/bin/zsh
# Wraps a built (ideally notarized) Glowbar.app in a signed installer package.
#
#   INSTALLER_IDENTITY="Developer ID Installer: …" [NOTARY_PROFILE=<profile>] \
#       ./scripts/make-pkg.sh <path to Glowbar.app> [output.pkg]
#
# The package installs the app into /Applications and opens it for the user at the screen
# (Resources/pkg/postinstall). It requires macOS 14 or later. With NOTARY_PROFILE set, or an
# App Store Connect API key in NOTARY_KEY (path to the .p8 file), NOTARY_KEY_ID and
# NOTARY_ISSUER, the package is notarized and stapled. INSTALLER_IDENTITY="-" leaves the
# package unsigned, for testing the packaging only. The output defaults to
# build/Glowbar-<version>.pkg.
set -euo pipefail

root="${0:A:h:h}"
app_src="${1:?usage: ./scripts/make-pkg.sh <Glowbar.app> [output.pkg]}"
identity="${INSTALLER_IDENTITY:?set INSTALLER_IDENTITY to a \"Developer ID Installer: …\" certificate}"
version="$(/usr/libexec/PlistBuddy -c 'Print CFBundleShortVersionString' "$app_src/Contents/Info.plist")"
out="${2:-$root/build/Glowbar-$version.pkg}"

# notarytool credentials: a keychain profile, or an App Store Connect API key.
notary=()
if [[ -n "${NOTARY_PROFILE:-}" ]]; then
  notary=(--keychain-profile "$NOTARY_PROFILE")
elif [[ -n "${NOTARY_KEY:-}${NOTARY_KEY_ID:-}${NOTARY_ISSUER:-}" ]]; then
  if [[ -z "${NOTARY_KEY:-}" || -z "${NOTARY_KEY_ID:-}" || -z "${NOTARY_ISSUER:-}" ]]; then
    echo "An API key needs all of NOTARY_KEY, NOTARY_KEY_ID and NOTARY_ISSUER" >&2
    exit 2
  fi
  notary=(--key "$NOTARY_KEY" --key-id "$NOTARY_KEY_ID" --issuer "$NOTARY_ISSUER")
fi
if [[ "$identity" == "-" && ${#notary} -gt 0 ]]; then
  echo "An unsigned package can't be notarized: set INSTALLER_IDENTITY to a Developer ID Installer certificate" >&2
  exit 2
fi

work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT
mkdir -p "$work/root" "$work/scripts" "$work/packages"
ditto "$app_src" "$work/root/Glowbar.app"
cp "$root/Resources/pkg/postinstall" "$work/scripts/postinstall"

# Installer "relocates" bundles by default: if a copy with the same bundle ID exists
# anywhere else (say, the build folder), it updates that copy instead of /Applications.
# Newer pkgbuild versions leave the key out of the analysis, so set it rather than edit it.
pkgbuild --analyze --root "$work/root" "$work/component.plist" >/dev/null
plutil -replace 0.BundleIsRelocatable -bool NO "$work/component.plist"

pkgbuild --root "$work/root" --component-plist "$work/component.plist" \
  --install-location /Applications --scripts "$work/scripts" \
  --identifier io.github.kombuchelada.glowbar.pkg --version "$version" \
  "$work/packages/Glowbar.pkg" >/dev/null

# Start from the distribution productbuild would generate, then add a title and the
# macOS minimum.
productbuild --synthesize --package "$work/packages/Glowbar.pkg" "$work/distribution.xml" >/dev/null
python3 - "$work/distribution.xml" <<'PY'
import re, sys
path = sys.argv[1]
xml = open(path).read()
extra = """    <title>Glowbar</title>
    <options customize="never" require-scripts="false" hostArchitectures="x86_64,arm64"/>
    <domains enable_localSystem="true" enable_anywhere="false" enable_currentUserHome="false"/>
    <allowed-os-versions>
        <os-version min="14.0"/>
    </allowed-os-versions>"""
xml = re.sub(r'\s*<options [^>]*/>', '', xml)
xml, count = re.subn(r'<installer-gui-script minSpecVersion="\d+">',
                     lambda m: '<installer-gui-script minSpecVersion="2">\n' + extra, xml, count=1)
assert count == 1, xml
open(path, 'w').write(xml)
PY

mkdir -p "${out:h}"
rm -f "$out"
signing=(--sign "$identity" --timestamp)
[[ "$identity" == "-" ]] && signing=()
productbuild --distribution "$work/distribution.xml" --package-path "$work/packages" \
  "${signing[@]}" "$out" >/dev/null

if (( ${#notary} )); then
  echo "Submitting $out to Apple for notarization…"
  xcrun notarytool submit "$out" "${notary[@]}" --wait
  xcrun stapler staple "$out"
  spctl --assess --type install --verbose=2 "$out"
fi
if [[ "$identity" == "-" ]]; then
  echo "   Status: unsigned"
else
  pkgutil --check-signature "$out" | sed -n '2p'
fi
echo "Wrote $out"
echo "      sha256 $(shasum -a 256 "$out" | cut -d' ' -f1)"
