#!/usr/bin/env bash
# Signs the app for the Mac in CI, has Apple check it, and packs it again. Without a certificate it stops, unless the owner
# agreed to publish this version unsigned. Usage: sign-macos.sh 0.1.0 folder-with-the-programs
#
#   APPLE_CERTIFICATE            the certificate with its key, as a .p12 file in base64
#   APPLE_CERTIFICATE_PASSWORD   the password of that file
#   APPLE_NOTARY_KEY             the .p8 file for Apple's check in base64
#   APPLE_NOTARY_KEY_ID          and what App Store Connect shows for it
#   APPLE_NOTARY_ISSUER
set -euo pipefail
cd "$(git rev-parse --show-toplevel)"
version=${1:?usage: sign-macos.sh 0.1.0 folder}
programs=${2:?usage: sign-macos.sh 0.1.0 folder}

given=0
missing=()
for name in APPLE_CERTIFICATE APPLE_CERTIFICATE_PASSWORD APPLE_NOTARY_KEY APPLE_NOTARY_KEY_ID APPLE_NOTARY_ISSUER; do
  if [ -n "${!name:-}" ]; then given=$((given + 1)); else missing+=("$name"); fi
done
if [ "$given" = 0 ]; then
  bash scripts/unsigned-ok.sh "$version" macos
  exit 0
elif [ "$given" -lt 5 ]; then
  # Rather a mistake than a decision, so a yes to an unsigned app does not count here.
  printf 'error: %s is missing\n' "${missing[@]}"
  exit 1
fi
[ "${CI:-}" = true ] || { echo "error: this changes the list of keychains, so it only runs in CI"; exit 1; }

work=$(mktemp -d)
keychain=$work/release.keychain-db
trap 'security delete-keychain "$keychain" 2> /dev/null || true; rm -rf "$work"' EXIT
password=$(openssl rand -hex 24)
umask 077
printf '%s' "$APPLE_CERTIFICATE" | tr -d ' \r\n' | openssl base64 -d -A -out "$work/certificate.p12"
printf '%s' "$APPLE_NOTARY_KEY" | openssl base64 -d -A > "$work/notary.p8" 2> /dev/null || true
grep -q "PRIVATE KEY" "$work/notary.p8" || { echo "error: APPLE_NOTARY_KEY is not a key in base64"; exit 1; }
security create-keychain -p "$password" "$keychain"
security set-keychain-settings -t 7200 -u "$keychain"
security unlock-keychain -p "$password" "$keychain"
security import "$work/certificate.p12" -k "$keychain" -f pkcs12 -P "$APPLE_CERTIFICATE_PASSWORD" -T /usr/bin/codesign
# Otherwise a window would ask for the password.
security set-key-partition-list -S apple-tool:,apple: -s -k "$password" "$keychain" > /dev/null
security list-keychains -d user -s "$keychain" login.keychain-db
name=$(security find-identity -v -p codesigning "$keychain" | sed -nE 's/.*"(Developer ID Application: .*)".*/\1/p' | head -1)
[ -n "$name" ] || { echo "error: this is not a valid Developer ID Application certificate"; exit 1; }
umask 022

SIGN_AS=$name NOTARY_KEY=$work/notary.p8 NOTARY_KEY_ID=$APPLE_NOTARY_KEY_ID NOTARY_ISSUER=$APPLE_NOTARY_ISSUER \
  bash scripts/package-macos.sh "$version" "$programs"
