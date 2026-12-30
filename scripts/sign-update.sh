#!/usr/bin/env bash
# Writes the signed list that tells installed apps about a new version. The signature comes first, 64 bytes, and then the list.
# Usage: UPDATE_KEY=$(openssl base64 -A -in private-key.pem) sign-update.sh 0.1.0 folder-with-the-files
set -euo pipefail
version=${1:?usage: sign-update.sh 0.1.0 folder}
folder=${2:?usage: sign-update.sh 0.1.0 folder}
: "${UPDATE_KEY:?the private key is missing}"
notes=$(git rev-parse --show-toplevel)/docs/releases/$version.md
[ -s "$notes" ] || { echo "error: $notes is missing: people see it before they update"; exit 1; }
openssl=$(bash "$(git rev-parse --show-toplevel)/scripts/tool.sh" openssl)
# In one line, because a service that keeps secrets may lose the line breaks.
key=$(printf '%s' "$UPDATE_KEY" | "$openssl" base64 -d -A 2> /dev/null || true)
[[ $key == *"PRIVATE KEY"* ]] || { echo "error: UPDATE_KEY is not a key in base64"; exit 1; }
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT

files='{}'
for file in "$folder"/openctrl-update-"$version"-*.tar.gz; do
  [ -f "$file" ] || { echo "error: no update files in $folder"; exit 1; }
  name=$(basename "$file")
  system=${name#"openctrl-update-$version-"}
  # On a line of its own, because only then a failure stops everything.
  sha256=$("$openssl" dgst -sha256 -r "$file" | cut -d' ' -f1)
  files=$(jq --arg system "${system%.tar.gz}" --arg name "$name" --arg sha256 "$sha256" \
    --argjson size "$(wc -c < "$file")" '.[$system] = {$name, $size, $sha256}' <<< "$files")
done
jq -n --arg version "$version" --rawfile notes "$notes" --argjson files "$files" '{$version, $notes, $files}' > "$work/list"

# The key never becomes a file that stays, and never a part of a command that others can see.
"$openssl" pkeyutl -sign -rawin -in "$work/list" -out "$work/signature" -inkey <(printf '%s\n' "$key")
[ "$(wc -c < "$work/signature")" -eq 64 ] || { echo "error: this is not a key for updates"; exit 1; }
cat "$work/signature" "$work/list" > "$folder/openctrl-latest"
echo "Signed $folder/openctrl-latest"
