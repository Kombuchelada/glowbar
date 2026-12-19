#!/bin/zsh
# Walks the maintainer through creating the release workflow's secrets and stores them with
# `gh secret set`. docs/RELEASING.md describes each secret. Every step can be skipped (press
# Return) to keep the secret already set, so it also works for renewing a single one.
#
#   ./scripts/setup-release-secrets.sh [owner/repo]   (default: Kombuchelada/glowbar)
#
# Needs the GitHub CLI, signed in with access to the repository's secrets (`gh auth login`).
set -euo pipefail

repo="${1:-Kombuchelada/glowbar}"
gh auth status >/dev/null || { echo "Sign in to the GitHub CLI first: gh auth login" >&2; exit 1; }

# set_secret <name>, with the value on stdin, so it never appears in the process list.
set_secret() {
  gh secret set "$1" --repo "$repo"
  echo "  Set $1."
}

# ask <prompt>: prints the line typed. Prompts go to stderr, as answers are captured.
ask() {
  local value=""
  print -rn -- "$1: " >&2
  read -r value || true
  print -r -- "$value"
}

# ask_file <prompt>: prints the path typed (with ~ expanded), or nothing to skip.
ask_file() {
  local file
  while true; do
    file="$(ask "$1 (Return to skip)")"
    [[ -z "$file" ]] && return 0
    file="${file/#\~/$HOME}"
    [[ -f "$file" ]] && { print -r -- "$file"; return 0; }
    echo "  No file at $file" >&2
  done
}

# ask_secret <prompt>: reads a value without echoing it.
ask_secret() {
  local value=""
  print -rn -- "$1: " >&2
  if [[ -t 0 ]]; then read -rs value || true; else read -r value || true; fi
  echo >&2
  print -r -- "$value"
}

# Prints the certificate's subject from a .p12, or nothing if openssl can't read it.
p12_subject() {
  P12_PASSWORD="$2" openssl pkcs12 -in "$1" -nokeys -passin env:P12_PASSWORD 2>/dev/null \
    | openssl x509 -noout -subject 2>/dev/null || true
}

certificate() {
  local kind=$1 secret=$2 p12 password subject
  cat <<EOF

== Developer ID $kind certificate -> $secret, ${secret%_P12}_PASSWORD
In Keychain Access, open the login keychain's My Certificates, find
"Developer ID $kind: <your name> (<team ID>)", expand it to check its private key is
there, right-click the certificate and choose Export. Save it as a .p12 with a new password.
EOF
  p12="$(ask_file "Path to the exported .p12")"
  [[ -z "$p12" ]] && { echo "  Skipped."; return; }
  password="$(ask_secret "The .p12's export password")"
  subject="$(p12_subject "$p12" "$password")"
  if [[ -n "$subject" && "$subject" != *"Developer ID $kind"* ]]; then
    echo "  Warning: this .p12 holds \"$subject\", not a Developer ID $kind certificate." >&2
  fi
  base64 -i "$p12" | set_secret "$secret"
  print -rn -- "$password" | set_secret "${secret%_P12}_PASSWORD"
  echo "  You can delete $p12 now."
}

echo "Setting the release secrets of $repo."
certificate Application DEVELOPER_ID_APPLICATION_P12
certificate Installer DEVELOPER_ID_INSTALLER_P12

cat <<'EOF'

== App Store Connect API key -> NOTARY_KEY_P8, NOTARY_KEY_ID, NOTARY_ISSUER
In App Store Connect, open Users and Access > Integrations > App Store Connect API >
Team Keys. Generate a key with the Developer role and download AuthKey_<key ID>.p8 (it
can be downloaded only once). The Issuer ID is shown above the list of keys.
EOF
key="$(ask_file "Path to AuthKey_<key ID>.p8")"
if [[ -n "$key" ]]; then
  key_id="${${key:t:r}#AuthKey_}"
  typed="$(ask "Key ID [$key_id]")"
  key_id="${typed:-$key_id}"
  issuer="$(ask "Issuer ID")"
  if [[ -z "$key_id" || -z "$issuer" ]]; then
    echo "  The key needs its Key ID and Issuer ID; skipped." >&2
  else
    set_secret NOTARY_KEY_P8 < "$key"
    print -rn -- "$key_id" | set_secret NOTARY_KEY_ID
    print -rn -- "$issuer" | set_secret NOTARY_ISSUER
    echo "  Keep $key somewhere safe; Apple won't let you download it again."
  fi
else
  echo "  Skipped."
fi

cat <<'EOF'

== Homebrew tap token -> HOMEBREW_TAP_TOKEN
Create a fine-grained personal access token at
https://github.com/settings/personal-access-tokens/new with:
  Repository access: Only select repositories > Kombuchelada/homebrew-tap
  Permissions: Contents (read and write) and Pull requests (read and write)
Pick an expiration you'll remember to renew; rerun this script to replace it.
EOF
token="$(ask_secret "Token (Return to skip)")"
if [[ -n "$token" ]]; then
  print -rn -- "$token" | set_secret HOMEBREW_TAP_TOKEN
else
  echo "  Skipped."
fi

cat <<'EOF'

== Linux package repositories token -> PACKAGES_REPO_TOKEN
Create a fine-grained personal access token at
https://github.com/settings/personal-access-tokens/new with:
  Repository access: Only select repositories > Kombuchelada/packages
  Permissions: Actions (read and write)
Pick an expiration you'll remember to renew; rerun this script to replace it.
EOF
token="$(ask_secret "Token (Return to skip)")"
if [[ -n "$token" ]]; then
  print -rn -- "$token" | set_secret PACKAGES_REPO_TOKEN
else
  echo "  Skipped."
fi

echo
echo "Secrets now set on $repo:"
gh secret list --repo "$repo"
