#!/usr/bin/env bash
# Stops if one of these programs would let another program answer its questions. Such a build only serves to measure openctrl,
# and nobody may ever get it. Usage: for-people.sh program...
set -euo pipefail
[ $# -gt 0 ] || { echo "usage: for-people.sh program..."; exit 1; }
for program in "$@"; do
  [ -s "$program" ] || { echo "error: $program is not there"; exit 1; }
  # The sentence that such a build says at its start.
  if LC_ALL=C grep -aqF "a program answers its questions" "$program"; then
    echo "error: $program lets a program answer its questions, so it is not for people"
    exit 1
  fi
done
