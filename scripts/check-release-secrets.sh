#!/bin/zsh
# Fails, naming each one, if any secret the release workflow needs is missing from the
# environment. The workflow runs it first, with every secret mapped to a variable of the
# same name; docs/RELEASING.md says how to create each one.
#
#   ./scripts/check-release-secrets.sh
set -euo pipefail

required=(
  DEVELOPER_ID_APPLICATION_P12
  DEVELOPER_ID_APPLICATION_PASSWORD
  DEVELOPER_ID_INSTALLER_P12
  DEVELOPER_ID_INSTALLER_PASSWORD
  NOTARY_KEY_P8
  NOTARY_KEY_ID
  NOTARY_ISSUER
  HOMEBREW_TAP_TOKEN
  PACKAGES_REPO_TOKEN
)

missing=()
for name in "${required[@]}"; do
  [[ -n "${(P)name:-}" ]] || missing+=("$name")
done

if (( ${#missing} )); then
  echo "Missing release secrets (see docs/RELEASING.md):" >&2
  printf '  %s\n' "${missing[@]}" >&2
  # GitHub Actions shows this as an error annotation on the run.
  [[ -n "${GITHUB_ACTIONS:-}" ]] && echo "::error title=Missing release secrets::${(j:, :)missing}"
  exit 1
fi
echo "All ${#required} release secrets are set."
