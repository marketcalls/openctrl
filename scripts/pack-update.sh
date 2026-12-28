#!/usr/bin/env bash
# Packs a folder into the file for updates from inside the app. Plain files and folders only, because the update refuses
# everything else, and nothing about the computer that built it.
# Usage: pack-update.sh folder/openctrl.app dist/openctrl-update-0.1.0-macos-arm64.tar.gz
set -euo pipefail
folder=${1:?usage: pack-update.sh folder file}
file=${2:?usage: pack-update.sh folder file}
if [ -n "$(find "$folder" ! -type f ! -type d)" ]; then
  echo "error: $folder has something in it that is neither a file nor a folder"
  exit 1
fi
if tar --version | grep -q GNU; then
  options=(--owner=0 --group=0 --numeric-owner)
else
  options=(--no-xattrs --uid 0 --gid 0 --uname "" --gname "")
fi
COPYFILE_DISABLE=1 tar --format ustar "${options[@]}" -czf "$file" -C "$(dirname "$folder")" "$(basename "$folder")"
