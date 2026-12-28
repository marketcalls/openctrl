#!/usr/bin/env bash
# Checks a finished release the way an installed app would, before anybody can load it: the signature with the public key in the
# app, and the size and the hash of every file for updates. Usage: check-signed.sh 0.1.0 folder-with-the-files [only for tests:
# another file with the public key]
set -euo pipefail
version=${1:?usage: check-signed.sh 0.1.0 folder}
folder=$(cd "${2:?usage: check-signed.sh 0.1.0 folder}" && pwd)
cd "$(git rev-parse --show-toplevel)"
fail() { echo "error: $1"; exit 1; }

key=$(bash scripts/public-key.sh ${3:+"$3"})
list=$folder/openctrl-latest
[ -f "$list" ] || fail "$list is missing, so the release is not signed"
[ "$(wc -c < "$list")" -le 65536 ] || fail "the list is longer than the app reads. Are the notes too long?"

# The same code as in the app.
checked=$(cargo run --quiet --locked --package openctrl-update --example check-signed -- "$folder" "$key" "$version") \
  || fail "an installed app would refuse this release"
echo "$checked"
for system in macos-arm64 windows-x64; do
  grep -q "^$system: .* is what was signed" <<< "$checked" || fail "there is nothing for $system in the signed list"
done
for file in "$folder"/openctrl-update-*; do
  name=$(basename "$file")
  grep -qF ": $name is what was signed" <<< "$checked" || fail "$name is not in the signed list"
done
echo "Installed apps will accept version $version."
